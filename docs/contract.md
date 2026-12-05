# UI ↔ Rust contract

The webview talks to Rust only through the commands and events listed here. Argument names are camelCase on the JS side (Tauri converts `conv_id` ↔ `convId`).

## Rules

- **No secrets out.** No command or event returns a key or header value. Keys go in through `SecretInput` and never come back.
- **Errors:** a command that fails rejects its promise with one **string**. That string is already redacted and written for the user, so the UI shows it as-is. `chat_send` is the exception (below).
- **Rust validates everything.** The UI may check fields early for quick feedback, but Rust re-validates every settings, provider and chat change before saving it.
- **Cancel is not an error.** Commands that open a native dialog return `null` or `false` when the user cancels.

## Types

Rust is the source of truth. The shapes below are what serde produces.

```ts
type Protocol = "openai" | "responses" | "anthropic" | "gemini";
type Part =
  | { type: "text"; text: string }
  | { type: "tool_call"; id: string; name: string; input: unknown }
  | { type: "tool_result"; id: string; name: string; content: string; is_error: boolean }
  | { type: "native"; protocol: Protocol; value: unknown };   // kept for the provider, not shown
type Message = { role: "user" | "assistant"; parts: Part[]; model?: string; provider?: string; usage?: { input: number; output: number } };
type Conversation = { id: string; title: string; messages: Message[]; created: number; updated: number;
  provider: string; model: string; params: Params; instructions: { mode: "inherit"|"preset"|"custom"|"none"; preset: string; text: string } };
type ModelRef = { provider: string; model: string };
type SecretInput = { key?: string; clearKey?: boolean; headers?: Record<string, string> };  // blank = keep saved value
type Credentials = Record<string /*provider id*/, { hasKey: boolean; headers: string[]; needsReentry: boolean }>;
type Step = { id: "config"|"reach"|"auth"|"model"|"complete"|"stream"; label: string; status: "ok"|"warn"|"fail"|"skip"; detail: string; ms?: number; http?: number };
// Settings, Provider, Params: see src-tauri/src/config.rs (camelCase, every field has a default).
```

## Commands

| Command | Arguments | Returns | Notes |
|---|---|---|---|
| `bootstrap` | none | `{settings, conversations, credentials, presets, protocols, notices, os}` | Called once at start and after `lumen:changed` with `what: "all"` |
| `settings_update` | `patch` (partial settings, no `providers`) | `settings` | Deep-merged, validated, saved. Auto-save target. |
| `settings_reset` | `section?` (`general`, `appearance`, `shortcuts`, `behavior`, `prompts`, `privacy`) | `settings` | Never touches providers or keys |
| `preset_get` | `id` | `Provider` | Template for the "add provider" form |
| `provider_save` | `provider`, `secret: SecretInput` | `{provider, settings, credentials}` | Rejects with "Enter the key again" when the address changed |
| `provider_delete` | `id` | `{settings, credentials}` or `null` | Native confirmation |
| `provider_duplicate` | `id` | `{provider, settings, credentials}` | Copies the saved key, which stays bound to the same address |
| `models_fetch` | `provider`, `secret` | `{id, name, context?}[]` | Works on the unsaved form |
| `provider_test` | `provider`, `secret`, `model` | `Step[]` | Never rejects. Failures are steps. |
| `chat_send` | `convId`, `text`, `retry`, `provider`, `model` | `{conv, note, recent}` or `{error}` or `{aborted: true}` | Resolves even on failure, so the UI can keep the typed text |
| `chat_stop` | `convId` | none | |
| `chat_update` | `id`, `patch` (title, provider, model, params, instructions) | `Conversation` | |
| `chat_delete` | `id` | none | One chat. The UI confirms it in-app. |
| `data_info` | none | file paths and sizes, counts, `schemaVersion`, `notices`, `credentials` (a count) | |
| `data_export` | `format: "json"\|"markdown"`, `ids?` | saved path or `null` | Native save dialog |
| `data_import` | none | number of chats imported, or `null` | Native open dialog |
| `data_backup` | none | saved path or `null` | Backups contain no keys |
| `data_restore` | none | `{conversations, providers}` or `null` | Native open dialog plus confirmation |
| `data_clear_history` | none | `boolean` | Native confirmation. Keys stay. |
| `data_clear_cache` | none | none | Webview cache only |
| `credentials_clear` | none | `Credentials` or `null` | Native confirmation |
| `data_delete_all` | none | `boolean` | Native confirmation |
| `data_open_folder` | none | none | |
| `netlog_get` / `netlog_clear` | none | `{time, provider, method, url, status?, ms, error?}[]` / none | URLs without query strings |
| `about` | none | versions, target, data folder | |
| `window_new` / `app_quit` | none | none | |

## Events (Rust → UI)

| Event | Payload | Sent to |
|---|---|---|
| `chat:delta` | `{convId, delta: string}`: plain text to append, in order | The window that sent the message |
| `lumen:changed` | `{what: "settings"\|"conversations"\|"all", source: windowLabel}` | All windows. A window ignores events it caused itself (`source` equals its own label). |
| `app:confirm-quit` | none | `main`, when closing while a reply is still streaming |

Streaming: `chat:delta` events arrive while the `chat_send` promise is pending. The promise then resolves with the final stored conversation, which is authoritative and replaces the streamed text. Tool calls and native parts arrive only in that final value.

## Keeping the contract honest

- **Phase 0 (plain JS):** `ui/api.js` is the only file that calls `invoke`, with one function per command, named after it.
- **Phase 2 (TypeScript):** types are **generated** from Rust with `ts-rs` (`#[derive(TS)]` on `Settings`, `Provider`, `Conversation`, `Part`, `Step` and the others) into `ui/src/lib/bindings/`. Commands that return `json!` today get typed response structs at the same time. CI runs the export and fails if the generated files differ from the committed ones, so Rust and TS cannot drift.
- `tauri-specta` would also generate the command wrappers, but its Tauri 2 support was still a release candidate when this was written. Revisit when it is stable.

## Settings architecture

Each settings section is a module with one owner and one Rust type:

| Section | Rust type (`config.rs`) | Defaults | Validated by | Persisted by | UI module (phase 2) |
|---|---|---|---|---|---|
| General | `General` | `Default` impl | serde enums plus `normalize()` | `settings_update` → `settings.json` | `settings/General.svelte` |
| Appearance | `Appearance` | `Default` | `normalize()` clamps font 12–22, scale 80–150, sidebar 220–420 | same | `Appearance.svelte` |
| Shortcuts | `BTreeMap<String,String>` over `default_shortcuts()` | `default_shortcuts()` | `check_shortcuts()` (conflicts) | same | `Shortcuts.svelte` |
| AI behavior | `Behavior` / `Params` | `Default` | `Params::validate()` (ranges, effort values) | same | `Behavior.svelte` |
| Instructions | `Prompts` | 6 presets, 4 templates | serde | same | `Prompts.svelte` |
| Privacy | `Privacy` | `Default` | serde | same | `Privacy.svelte` |
| Providers and models | `Provider`, `ModelCfg` | `presets.rs` | `Provider::validate()` | `provider_*` commands (explicit Save, never auto-save) | `Providers.svelte`, `Models.svelte` |
| Data, About | none (read-only) | none | none | `data_*` commands | `Data.svelte`, `About.svelte` |

- **Migrations:** `Settings.version` (`SCHEMA_VERSION = 1`) plus `#[serde(default)]` on every struct. A missing field takes its default. A file from a newer version is backed up before it is read.
- **One write path:** the UI sends `settings_update({section: {field: value}})`. No component writes settings any other way. One `field()` helper in the UI handles "saving…", "saved" and error state for every control.
