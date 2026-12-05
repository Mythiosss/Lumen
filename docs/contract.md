# UI ↔ Rust contract

The webview talks to Rust only through the commands and events listed here. Argument names are camelCase on the JS side (Tauri converts `conv_id` ↔ `convId`).

## Rules

- **No secrets out.** No command or event returns a key or header value. Keys go in through `SecretInput` and never come back.
- **Errors:** a command that fails rejects its promise with one **string**. That string is already redacted and written for the user, so the UI shows it as-is. `chat_send` is the exception (below).
- **Rust validates everything.** The UI may check fields early for quick feedback, but Rust re-validates every settings, provider and chat change before saving it.
- **Cancel is not an error.** Commands that ask first return `null` or `false` when the user cancels. Destructive commands ask in Lumen's confirmation window (see `docs/security.md`). File choices use the system file picker.

## Types

Rust is the source of truth. `cargo test` writes TypeScript types for the settings, providers, steps and every typed response to `ui/src/lib/bindings/` (ts-rs); the Settings UI imports those. The shapes below are a summary of what serde produces.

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
| `settings_update` | `patch` (partial settings, no `providers` or `projects`; `chatFolders`, `chatSort`, `collapsedFolders` are set here, and chats in a removed folder move to Unfiled) | `SettingsView` (settings plus `shortcutsEffective`) | Deep-merged, validated, saved. Auto-save target. A shorter retention that would delete chats asks first; on cancel nothing changes and the current settings come back. |
| `settings_reset` | `section?` (`general`, `appearance`, `shortcuts`, `behavior`, `prompts`, `privacy`) | `SettingsView` | Never touches providers or keys |
| `preset_get` | `id` | `Provider` | Template for the "add provider" form |
| `provider_save` | `provider`, `secret: SecretInput` | `{provider, settings, credentials}` | Rejects with "Enter the key again" when the address changed |
| `provider_delete` | `id` | `{settings, credentials}` or `null` | Confirmation window |
| `provider_duplicate` | `id` | `{provider, settings, credentials}` | Copies the saved key, which stays bound to the same address |
| `models_fetch` | `provider`, `secret` | `{id, name, context?}[]` | Works on the unsaved form |
| `provider_test` | `provider`, `secret`, `model` | `Step[]` | Never rejects. Failures are steps. |
| `chat_send` | `convId`, `text`, `retry`, `provider`, `model`, optional `files` (attachment ids), and for a new chat `project`, `folder`, `dirs` (held folder ids) | `{conv, note, recent}` or `{error}` or `{aborted: true}` | Resolves even on failure, so the UI can keep the typed text and files. File ids must be ones Rust handed out (composer) or already in the chat (retry). |
| `chat_stop` | `convId` | none | |
| `chat_update` | `id`, `patch` (title, provider, model, params, instructions, project, folder, workspaceOff) | `Conversation` | `project` and `folder` must exist or be empty. `workspaces` is refused: folders come only from the picker. |
| `attach_pick` | none | `{file?, name, error, retry}[]` | Native file picker; copies each file into the data folder |
| `attach_retry` | `retry` | `{file?, name, error, retry}` | Re-reads a file that failed, by the token Rust gave |
| `attach_discard` | `id` | none | The composer dropped the file |
| `attach_preview` | `id` | data URL or `null` | Images up to 2 MB, for thumbnails |
| `chat_add_folder` | `convId` | `WorkspaceFolder` or `null` | Native folder picker. For a chat not sent yet the folder is held and its id passed to `chat_send` as `dirs`. |
| `chat_remove_folder` | `convId`, `folderId` | none | |
| `context_info` | `convId`, `project`, `dirs`, `refresh` | `{project, folders: {id, scope, status}[], workspaceOff, instructionFiles, lastSources}` | For the context popover |
| `folder_status` | `path`, `refresh` | `Status` | Only for a folder a project or chat already has |
| `folder_open` | `path` | none | Only for a folder a project or chat already has |
| `project_save` | `project` | `[SettingsView, id]` | Creates (empty id) or edits name, description, instructions, instruction-file setting. Folders are ignored. |
| `project_delete` | `id` | `boolean` | Confirmation window; chats stay and leave the project |
| `project_add_folder` | `id` | `SettingsView` or `null` | Native folder picker |
| `project_remove_folder` | `id`, `folderId` | `SettingsView` | |
| `chat_delete` | `id` | `boolean` | One chat. Confirmation window; `false` on cancel. |
| `data_info` | none | `DataInfo`: data folder, file sizes, counts, `schemaVersion`, `notices`, `credentials` (a count) | |
| `data_export` | `format: "json"\|"markdown"`, `ids?` | saved path or `null` | System save dialog |
| `data_import` | none | number of chats imported, or `null` | System open dialog |
| `data_backup` | none | saved path or `null` | Backups contain no keys |
| `data_restore` | none | `{conversations, providers}` or `null` | System open dialog, then the confirmation window |
| `data_clear_history` | none | `boolean` | Confirmation window. Keys stay. |
| `data_clear_cache` | none | none | Webview cache only |
| `credentials_clear` | none | `{settings, credentials}` or `null` | Confirmation window |
| `data_delete_all` | none | `boolean` | Confirmation window |
| `data_open_folder` | none | none | |
| `netlog_get` / `netlog_clear` | none | `{time, provider, method, url, status?, ms, error?}[]` / none | URLs without query strings |
| `about` | none | versions, target, data folder | |
| `window_new` | none | none | |
| `confirm_request` | none | `ConfirmRequest` | **Confirmation window only.** Any other window is refused. |
| `confirm_answer` | `id`, `accept` | none, or rejects with the action's error | **Confirmation window only.** A stale id or a second yes is refused. |

## Events (Rust → UI)

| Event | Payload | Sent to |
|---|---|---|
| `chat:delta` | `{convId, delta: string}`: plain text to append, in order | The window that sent the message |
| `files:dropped` | `{file?, name, error, retry}[]`: files dropped on the window, already imported | The window they were dropped on |
| `lumen:changed` | `{what: "settings"\|"conversations"\|"all", source: windowLabel}` | All windows. A window ignores events it caused itself (`source` equals its own label). |

Streaming: `chat:delta` events arrive while the `chat_send` promise is pending. The promise then resolves with the final stored conversation, which is authoritative and replaces the streamed text. Tool calls and native parts arrive only in that final value.

## Keeping the contract honest

- **Phase 0 (plain JS):** `ui/api.js` is the only file that calls `invoke`, with one function per command, named after it.
- **Phase 2 (done for Settings):** types are **generated** from Rust with `ts-rs` into `ui/src/lib/bindings/` when `cargo test` runs, and the Settings UI calls commands through the typed wrappers in `ui/src/lib/api.ts`. Settings, providers, steps and the settings commands' responses are typed structs in `lumen-core/src/api.rs`. The chat view (`ui/src/chat/`) is still plain JS, and `Conversation` is not exported yet. No CI check exists yet to fail when the committed bindings differ from a fresh export; run `cargo test` and check `git status ui/src/lib/bindings` before committing.
- `tauri-specta` would also generate the command wrappers, but its Tauri 2 support was still a release candidate when this was written. Revisit when it is stable.

## Settings architecture

Each settings section is a module with one owner and one Rust type:

| Section | Rust type (`config.rs`) | Defaults | Validated by | Persisted by | UI module (phase 2) |
|---|---|---|---|---|---|
| General | `General` | `Default` impl | serde enums plus `normalize()` | `settings_update` → `settings.json` | `settings/General.svelte` |
| Appearance | `Appearance` | `Default` | `normalize()` clamps font 12–22, scale 80–150 | same | `Appearance.svelte` |
| Shortcuts | `BTreeMap<String,String>` over `default_shortcuts()` | `default_shortcuts()` | `check_shortcuts()` (conflicts, and keys that would block typing) | same | `Shortcuts.svelte` |
| AI behavior | `Behavior` / `Params` | `Default` | `Params::validate()` (ranges, effort values) | same | `Behavior.svelte` |
| Instructions | `Prompts` | 6 presets, 4 templates | serde | same | `Prompts.svelte` |
| Privacy | `Privacy` | `Default` | serde | same | `Privacy.svelte` |
| Providers and models | `Provider`, `ModelCfg` | `presets.rs` | `Provider::validate()` | `provider_*` commands (explicit Save, never auto-save) | `Providers.svelte`, `Models.svelte` |
| Data, About | none (read-only) | none | none | `data_*` commands | `Data.svelte`, `About.svelte` |

- **Migrations:** `Settings.version` (`SCHEMA_VERSION = 1`) plus `#[serde(default)]` on every struct. A missing field takes its default. A file from a newer version is backed up before it is read.
- **One write path:** the UI sends `settings_update({section: {field: value}})`. No component writes settings any other way. `save()` in `ui/src/settings/store.svelte.ts` handles "saving…", "saved" and error state for every control.
