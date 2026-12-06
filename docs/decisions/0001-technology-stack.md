# ADR 0001: Technology stack and architecture

- Status: accepted (2026-12-05). Hardening details are in docs/security.md, docs/architecture/contract.md, docs/architecture/database.md and docs/development/verification.md.
- Date: 2026-12-05
- Scope: what Lumen is built with, how it is organised, and how we get there from today's code

## Where the code is today

The facts this decision rests on:

| Area | Today | Evidence |
|---|---|---|
| Shell | Tauri 2 (Rust) with a custom title bar | `src-tauri/`, builds and runs on Windows 11 |
| Backend | Rust, about 3,700 lines: config, adapters, network, engine, store, secrets | `cargo test`: 37 passed, 0 failed |
| Providers | 4 wire protocols (OpenAI Chat, OpenAI Responses, Anthropic Messages, Gemini) and 14 presets, behind one `Adapter` trait and one HTTP transport | Mock-server tests in `net.rs` |
| Credentials | OS store through `keyring` (Windows Credential Manager, macOS Keychain, Secret Service) | A round-trip test against the real Windows store |
| Storage | `settings.json` and `conversations.json`, written atomically, with corrupt-file recovery and schema versioning | Tests in `store.rs` |
| UI | Plain HTML, CSS and JS (about 750 lines) with the Geist monochrome design | `ui/`. It still calls the old command API, so it is broken against the new backend. |

Not verified: macOS and Linux. Nothing has been built or run on either.

## Decision summary

| Question | Decision |
|---|---|
| Languages | Rust for all logic. TypeScript for the UI. |
| Desktop framework | Keep **Tauri 2**. |
| Frontend framework | **Svelte 5 + TypeScript + Vite**, introduced one view at a time, starting with Settings. |
| Backend architecture | A Cargo workspace: a `lumen-core` library crate with no Tauri dependency, and a thin `lumen-app` Tauri shell. |
| Database | **SQLite through `rusqlite` (bundled)** for conversations. Settings stay in a versioned JSON file. |
| AI providers | Keep the current design: pure protocol adapters, one shared transport, and a neutral message model. |
| Platform abstraction | Tauri plugins, plus one trait of our own (`CredentialStore`). No wrapper layer over the plugins. |
| Releases | Windows NSIS, macOS DMG, Linux AppImage and DEB, built per OS in CI. Each platform is called supported only after a manual pass on real hardware. |

## 1. Languages

- **Rust:** networking, provider protocols, persistence, credentials, config resolution, validation. Everything that must be correct or fast, and everything that touches a secret.
- **TypeScript:** UI only. The UI holds no provider logic, builds no URLs, and never sees a key. It calls commands and renders the results.
- **Rejected: Rust-only.** It would need a Rust-native UI (see section 3).

## 2. Desktop framework: Tauri 2

| Option | Install size | Memory | Native look and text | Verdict |
|---|---|---|---|---|
| **Tauri 2** | Small: uses the OS webview | Low | Webview text rendering, IME and accessibility come for free | **Keep.** It is already in place and working. |
| Electron | Large: ships Chromium and Node | High | Same as Tauri | Rejected. Lumen just left it. |
| Rust-native (egui, iced, Slint) | Smallest | Lowest | Weaker for rich text, markdown, text selection, IME and screen readers, which a chat app lives on | Rejected for now. It would rewrite a working UI and lose the design. |

Known cost: three different webviews (WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux). CSS and JS must be tested on each. This is the main reason the release plan below needs per-OS manual passes.

## 3. Frontend framework: Svelte 5 + TypeScript + Vite

The chat view is small enough for plain JS. The Settings center is not. It has 11 categories, roughly 80 controls, per-field validation, auto-save status, search that jumps to a field, reset per section, and a provider editor with drafts. Keeping that consistent by hand-written DOM code is where bugs come from.

| Option | Runtime | Fit |
|---|---|---|
| Plain JS (today) | None | Fine for chat. It does not scale to forms with shared state and validation. |
| **Svelte 5** | Compiled; a small runtime | Forms and reactive state with little code. Output is plain DOM, so the existing CSS and Geist tokens apply unchanged. |
| React | Larger runtime and more boilerplate | Works, but costs more bytes and code for the same screens. |
| Vue | Mid-size runtime | Works. No advantage over Svelte here. |

- TypeScript types for every command's input and output are written once, in `ui/src/lib/api.ts`. Generating them from Rust (for example with `specta`) is deferred until the hand-written types drift.
- New dependencies: `svelte`, `vite`, `@sveltejs/vite-plugin-svelte`, `typescript`. All are dev-time only, and nothing new ships at runtime beyond Svelte's compiled output.
- Markdown keeps `marked` and `DOMPurify`, which are already vendored.
- The visual identity does not change: same tokens, same Geist fonts, same monochrome palette. `style.css` moves as-is.

## 4. Backend architecture

```
lumen-core (lib, no Tauri)            lumen-app (Tauri shell)
├── chat      neutral messages        ├── commands  #[tauri::command] wrappers only
├── config    settings, precedence    ├── platform  tray, autostart, window, dialog glue
├── adapters  one module per protocol └── main      setup, events
├── net       transport, retries, log
├── engine    request assembly
├── store     SQLite + settings file
├── secrets   CredentialStore trait + keyring impl
└── sse, presets
```

- **Why split.** Core can be tested and benchmarked without a webview. Commands stay thin, so the rule "no provider logic in the UI" extends to "no provider logic in the shell". Moving the files is the only work. The module boundaries already exist.
- **Async.** Tokio for network work. SQLite calls run on `spawn_blocking`, and a conversation write is one short transaction.
- **Errors.** Keep `Result<T, String>` at the command boundary, because the UI shows text and every string already passes through `redact`. Inside core, add a `thiserror` enum only where callers need to branch on the kind of error (auth vs network vs format). Not `anyhow`: it would hide the error kinds the connection test reports.
- **Logging.** Add `tracing` and `tracing-appender`, writing a daily file in the app's log folder that keeps 7 days. Only messages that already went through `redact` get logged. Request bodies, headers and query strings are never logged. The in-memory network log stays as the user-visible one.
- **Config precedence** stays as built: defaults < global < provider < model < conversation < request. A project layer is added when projects exist, and not before.

## 5. Database: SQLite (rusqlite, bundled)

Why move conversations off JSON: today every reply rewrites the whole `conversations.json`. That cost grows with history, and one bad write risks all of it (the atomic rename limits the risk, but the file still has to be rewritten every time).

| Option | Verdict |
|---|---|
| JSON file (today) | Keep for **settings**: small, human-readable, easy to repair. Replace for conversations. |
| **rusqlite, bundled** | **Chosen.** Synchronous and simple. Ships its own SQLite, so behaviour is the same on every OS with no system library. Full-text search (FTS5) is available for conversation search; confirm when it is added. |
| SQLx | Rejected. Its async pool and compile-time checked queries are built for servers. A single-user local file does not need them, and they slow builds. |
| sled, redb | Rejected. Key-value only, so search and ordering would have to be hand-built. |

Schema v1 (a `user_version` pragma drives migrations):

```sql
conversations(id TEXT PK, title, created INT, updated INT, provider, model, params JSON, instructions JSON)
messages(id INTEGER PK, conv_id TEXT REFERENCES conversations ON DELETE CASCADE, seq INT, role, parts JSON, model, provider, usage JSON)
```

`parts` stays JSON, because the neutral `Part` enum is already the stable format and SQL never needs to look inside it.

## 6. AI provider architecture

Keep what is built and tested:

- `Adapter` is pure. It builds URLs, headers and body, and decodes responses and stream events. It never does I/O, so every protocol is tested from fixtures.
- `Conn` is the only HTTP code: auth by kind, custom headers and query, proxy, TLS, timeouts, retries, stop, redaction, and the network log.
- Adding a protocol means adding one module and one `Protocol` variant. The engine, the store and the UI do not change.
- `Supports` tells the UI which parameters a protocol actually sends. Unsupported ones are shown as "not sent", never silently dropped.
- **Rejected:** an `async_trait` adapter that does its own HTTP. Each adapter would duplicate retries, auth and redaction, and every one of those copies is a place a key could leak.
- Only the 4 implemented protocols are offered. A "custom" provider means one of those 4 protocols with custom URL, auth and headers. Lumen does not claim to support arbitrary HTTP APIs.

## 7. Platform abstraction

Tauri's plugins already abstract the OS. Wrapping them again adds code and no portability.

| Need | Provided by | Own code |
|---|---|---|
| Credentials | `keyring` | `CredentialStore` trait: `KeyringStore` in the app, `MemoryStore` in tests |
| Startup at login | `tauri-plugin-autostart` | none |
| Tray | Tauri `tray-icon` feature | `set_tray` (exists) |
| Windows | Tauri window API | `open_window` (exists) |
| File dialogs | `tauri-plugin-dialog` | none |
| Open links and folders | `tauri-plugin-opener` | none |
| Clipboard | Web `navigator.clipboard` in the webview | none; add `tauri-plugin-clipboard-manager` only if the web API fails on a target OS |
| Notifications | not used yet | add `tauri-plugin-notification` when a feature needs it |
| App folders | Tauri path API | none |

Known platform gaps to state in the UI, not hide:

- Linux: needs a running Secret Service (GNOME Keyring or KWallet). Without one, saving a key fails with a clear message. Lumen never falls back to plain-text storage.
- Linux: tray support depends on the desktop environment and needs `libayatana-appindicator`.
- macOS: "close to tray" maps to a menu-bar icon. Autostart uses a LaunchAgent.

## 8. Dependency rationale

Every dependency must earn its place. No new ones without a reason recorded here.

| Crate or package | Why | Status |
|---|---|---|
| tauri, tauri-build | shell, IPC, windows, tray | in use |
| tauri-plugin-opener, -dialog, -autostart | OS integration | in use |
| tokio (rt, sync, time, macros) | async runtime, stop channels | in use |
| reqwest (rustls, stream) | HTTP and SSE. rustls avoids depending on each OS's TLS library. | in use |
| serde, serde_json | config, IPC, wire formats | in use |
| futures-util | stream iteration | in use |
| keyring (windows-native, apple-native, sync-secret-service) | OS credential stores | in use |
| rusqlite (bundled) | conversation storage | **to add** |
| tracing, tracing-subscriber, tracing-appender | log file | **to add** |
| thiserror | typed core errors | **to add, only where needed** |
| svelte, vite, typescript (dev) | UI build | **to add** |
| Not added | anyhow, SQLx, React, a state library, a CSS framework, an HTTP mocking crate (the raw TCP mock already works) | |

## 9. Project directory structure

```
lumen/
├── Cargo.toml                 workspace
├── crates/
│   └── lumen-core/            all logic, no Tauri
│       └── src/{chat,config,engine,net,sse,store,secrets,presets}.rs, adapters/
├── src-tauri/                 lumen-app (package still named `lumen`, so the binary stays lumen.exe): commands.rs, platform.rs, main.rs, tauri.conf.json, icons/, capabilities/
├── ui/
│   ├── index.html
│   ├── src/
│   │   ├── main.ts
│   │   ├── lib/api.ts         typed command wrappers
│   │   ├── chat/              chat view (migrated last)
│   │   └── settings/          one Svelte file per category
│   ├── style.css              unchanged tokens
│   └── public/fonts, vendor/
├── docs/decisions/            ADRs
└── .github/workflows/         build matrix
```

## 10. Cross-platform release strategy

| OS | Bundle | Signing | CI runner |
|---|---|---|---|
| Windows 10/11 x64 | NSIS installer, per-user, no admin rights needed (MSI skipped until an IT-managed deployment asks for it) | Code-signing certificate; unsigned builds trigger SmartScreen warnings | windows-latest |
| macOS 12+ (Intel and Apple Silicon) | DMG, universal binary | Apple Developer ID plus notarization. Unsigned apps are blocked by Gatekeeper by default. | macos-latest |
| Linux x64 | AppImage and DEB | none | ubuntu-22.04 (older glibc gives wider compatibility) |

A platform is called **supported** only when all of these hold for that version:

1. CI builds it and `cargo test` passes on that OS, including the real credential-store round trip.
2. A person installs the bundle on real hardware and runs the smoke checklist: save a key, restart, send, stream, stop, close to tray, autostart, uninstall.
3. The result is recorded in the release notes.

Until then, the README says "Windows: tested. macOS and Linux: builds untested." Auto-update (`tauri-plugin-updater`) is out of scope until releases are signed, because an unsigned update channel is an attack path.

## 11. Migration plan

Each phase ships on its own, and the app works at the end of every phase. A phase is done only when its check passes.

| Phase | Work | Done when |
|---|---|---|
| 0 | Rewrite `ui/api.js` and `renderer.js` against the new commands, still in plain JS, so the app works again end to end | e2e: send, stream, stop, retry, model switch, against mock OpenAI, Anthropic and Gemini servers |
| 1 | Split into the `lumen-core` and `lumen-app` crates. Move files only, no logic changes. Add the `CredentialStore` trait. | the same 37+ tests pass, and core builds without Tauri |
| 2 | Add Vite + Svelte + TypeScript. Build the Settings center in Svelte, mounted into the existing page. Chat stays plain JS. | Settings e2e: navigation, search jump, auto-save, validation, reset, provider add/test/delete |
| 3 | SQLite store. On first run, import `conversations.json` in one transaction, then rename the file to `conversations.migrated-v1.json` (never delete it). | migration test with real old files, including a corrupt file and an empty file; round-trip export matches |
| 4 | `tracing` log file with redaction | a test asserts a known secret never appears in the log file |
| 5 | Move the chat view to Svelte | the same chat e2e as phase 0 passes |
| 6 | CI matrix, then manual passes on macOS and Linux | each platform's checklist recorded |

Rollback: phases 1, 2, 4 and 5 are code-only. Phase 3 keeps the old JSON file, so an older build still reads it.

## 12. Architecture review

This is a single-author review written from several viewpoints. No separate reviewers took part; findings that need independent review are marked.

- **Product:** Svelte affects only how the UI is built, not how it looks. Risk: phase 0 work on plain JS is partly thrown away in phase 5. Accepted, because the app is broken until phase 0 lands.
- **Rust engineer:** The crate split is cheap because the module boundaries already exist. `rusqlite` on `spawn_blocking` is simpler than an async pool for one user. Watch for lock order: the store mutex must never be held across an `.await`. Today's `commands.rs` releases it before network calls; keep it that way.
- **Security:** Keys stay in the OS store, and the UI receives only "a key is set" flags. `redact` covers known secrets plus `key=`, `token=`, `api_key=` style values anywhere in a message. Logging is added only after redaction. Open item: an independent security review of `net.rs` and `commands.rs` before the first public release. **Needs independent review.**
- **API specialist:** The pure adapter plus single transport design keeps protocol quirks (Anthropic's rejected sampling parameters on the current API version, OpenAI's `max_completion_tokens`, Gemini's SSE query flag) in one place each, and each one has a fixture test.
- **Release and QA:** The largest real risk is the three webviews. Phase 6 is not optional before claiming macOS or Linux support.

## Consequences

- Faster: conversation saves stop rewriting the whole history, and core tests run without a webview.
- More tooling: Node and Vite become build-time requirements. The shipped app does not include Node.
- Honest scope: 4 protocols, Windows tested, other OSes pending. Each is stated in the app and the README.

**Phase 1 note:** the app crate's package name is still `lumen`, so the executable and installers keep their names. Build output is in `target/` at the repository root.

**Phase 2 note:** Vite builds two pages from `ui/`: `index.html` (the app) and `confirm.html` (the confirmation window). Destructive actions are confirmed in that separate Rust-owned webview instead of a native OS dialog, so the dialog matches Lumen's design while page script still cannot answer it. See docs/security.md, "Confirmation window". TypeScript types come from Rust through `ts-rs` (`cargo test` writes them to `ui/src/lib/bindings/`). `tauri-specta` is still not used.
