# Phase reports and earlier verification records

Dated records of how each development phase was built and checked, kept for history. They describe the project **as it was on the date given**: file names, test counts, platform status and statements such as "Lumen runs no tools" may no longer be true. For current instructions see [verification.md](verification.md); for current platform status see [platforms.md](../platforms.md).

## Cross-platform status (2026-12-05)

Recorded before CI existed. Superseded by [platforms.md](../platforms.md).

| | Windows 11 x64 | macOS | Linux |
|---|---|---|---|
| Built | Yes (debug and release) | No | No |
| `cargo test` run | Yes | No | No |
| e2e run | Yes | No: the e2e uses WebView2 DevTools. macOS needs a different driver. | No: same, WebKitGTK |
| Manual smoke test | Driven by Claude with computer use (Phase 1). Not yet by a person. | No | No |
| **Supported** | **Not yet claimed** | **No** | **No** |

## Phase 0: UI works against the new backend (2026-12-05)

**Files changed**

| File | Change |
|---|---|
| `ui/api.js` | Rewritten. One wrapper per command, change and quit events |
| `ui/renderer.js` | Rewritten for the new backend: parts-based messages, model picker from configured providers, per-chat model, provider form, in-app confirm, remote images turned into links, sync across windows |
| `ui/index.html` | Provider form replaces the single-key dialog. Generic confirm dialog. |
| `ui/style.css` | `select` uses the existing input style. 3 small rules (delete link, form error spacing), all using existing tokens. |
| `src-tauri/src/secrets.rs` | Keys bound to the provider address (`origin`, `rebind`). Redaction catches `key=` after any word boundary. |
| `src-tauri/src/net.rs` | `destination()`. Warning about plain `http`. |
| `src-tauri/src/commands.rs` | Address-bound secrets in save, test, model list and chat. Native confirmation for 5 destructive commands. |
| `src-tauri/src/config.rs` | Rejects credentials in URLs and credential-named query parameters |
| `src-tauri/src/store.rs`, `main.rs` | Owner-only file modes on Unix. The legacy key migration binds the key to its address. |
| `src-tauri/tauri.conf.json` | CSP: remote images blocked |
| `e2e/run.mjs` | New end-to-end test |
| `docs/*` | Security, contract, database and verification docs. ADR marked accepted. |

**Architectural decisions**

- Saved credentials are bound to the address they were saved for. This was the audit's highest finding.
- Destructive commands confirm in a native dialog owned by Rust, so a compromised page cannot click it.
- The provider form is a stopgap until the phase 2 Settings center. It has the same look as the old key dialog.

**Tests executed and results**

| Check | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets -- -D warnings` | pass (3 warnings fixed) |
| `cargo test` | **39 passed**, 0 failed (2 new security tests) |
| `cargo audit` | 0 vulnerabilities, 4 unmaintained warnings (see security.md) |
| `npm audit` | 0 vulnerabilities |
| e2e, 14 checks | Reported as "3 consecutive passes". **Corrected in Phase 1:** a failed development run had left 3 test keys in the credential store, so those runs most likely exited 1 on the leftover-key check, and the output filter used hid the exit code. The keys were found and removed during the Phase 1 preflight. Phase 1 re-ran the e2e with exit codes checked (below). |
| `npm run build` (release, LTO) | pass: NSIS installer 3.37 MiB, MSI 4.70 MiB, `lumen.exe` 13.1 MiB (13,706,240 bytes). The release build was not launched by hand. |

The e2e failed during development. Two failures were bugs in the test: it changed only the URL path, which by design is the same server, and it did not wait for page load. One failure was a real UI race, now fixed: a quick provider switch could save the previous provider's template. Another came from launching back-to-back while WebView2 from the previous run was still alive. The test now stops the whole process tree.

**Security implications**

Closes the stored-key exfiltration path (via a crafted backup, an edited draft or a compromised page) and the tracking-image leak. It adds native confirmation for wipes. The full list is in security.md.

**Known limitations**

- Keys saved by builds from before this change have no address and must be entered again. No released build had them.
- The provider form covers name, base URL, key and model. Custom auth, headers, proxy and the connection-test display come with the phase 2 Settings center; the backend already supports them.
- At an 800 px window height, the provider form scrolls when an error is shown.
- Appearance settings (theme, font size, density) are stored but not applied yet (phase 2).

**Remaining risks**

- The security review is self-review only.
- The e2e covers Windows only.
- The native confirmation dialogs have not been clicked by a person; the e2e bypasses them in debug builds.
- The OpenAI Responses protocol is covered by unit tests only, not e2e.

**Status**

| | |
|---|---|
| Implemented | everything above |
| Tested (automated) | Rust unit and integration tests, e2e on Windows 11 |
| Manually verified | e2e screenshots inspected (chat view, provider form). No hands-on session by a person yet. |
| Not yet verified | macOS, Linux, the native confirmation dialogs, Unix file modes, Responses protocol end to end |

## Phase 1 preflight: Phase 0 builds checked before any change (2026-12-05)

The Phase 0 release build was launched and driven by Claude using computer use (screenshots, clicks, typing). This was not a person. The provider was a local mock server, not a real provider.

| Check | Build | Result |
|---|---|---|
| Startup | release | Window opens, empty state shown |
| Provider setup | release | Anthropic preset pointed at the mock, key saved |
| Model selection | release | Switched to another model in the picker. The next request used it. |
| Conversation | release | Streamed reply from the mock |
| Delete provider: Cancel / Accept | release | Cancel: provider and key kept. Accept: both removed. |
| Native dialogs, each with Cancel | debug, real dialogs | `credentials_clear`, `data_clear_history`, `data_delete_all`, `provider_delete`, `data_restore` (file picked): every one returned without a change. Providers, chats and keys were the same before and after. |
| Native dialogs with Accept | debug, real dialogs | `data_clear_history`: chats 0, key kept. `data_delete_all`: providers, chats and credential entries all 0. |

**Issues found (none fixed in Phase 1, because none is in its scope)**

1. No single-instance guard: launching the app again starts a second process on the same data files. Planned for phase 3.
2. Some native dialogs focus the destructive button by default (Delete provider, Remove keys, Replace), so pressing Enter confirms.
3. The test-key debris and the wrong Phase 0 e2e claim, described in the Phase 0 report.
4. After its provider is deleted, a chat shows the raw model ID.
5. The open native `<select>` list showed up blank in one screenshot. Keyboard selection worked. Possibly a screenshot artefact; not investigated.

## Phase 1: split into `lumen-core` and the app (2026-12-05)

**What changed**

| Item | Change | Why |
|---|---|---|
| `Cargo.toml` (root, new) | Workspace with `crates/lumen-core` and `src-tauri`. `Cargo.lock` and the release profile moved here. | ADR: core must build and be tested without Tauri. |
| `crates/lumen-core/` (new) | `adapters/`, `chat.rs`, `config.rs`, `engine.rs`, `net.rs`, `presets.rs`, `secrets.rs`, `sse.rs`, `store.rs` moved from `src-tauri/src/`. No logic changes apart from the credential store below. `cargo fmt` reformatted them, and clippy changed two `Default` impls into derives. | Same |
| `lumen-core/src/secrets.rs` | `CredentialStore` trait (get, set, delete), `OsKeyring` (OS store) and `MemoryStore` (tests). `for_request`, `after_input` and `migrate_legacy_key` moved here from the shell. | The ADR's only new abstraction. The address check now lives in one place, next to the key handling. |
| `lumen-core/src/store.rs` | `Store::load` takes the credential store, for the legacy key migration | Tests use `MemoryStore` instead of the real OS store |
| `src-tauri/src/commands.rs`, `main.rs` | Use `lumen_core::*`. `AppState` holds `Box<dyn CredentialStore>`. The shell no longer depends on `keyring`. | Keep Tauri a thin layer |
| `e2e/mock.mjs` (new) | Mock providers taken out of `run.mjs`, also runnable on their own | Needed for the manual smoke tests |
| `e2e/run.mjs` | Removes only the credential entries its own run created, and fails if any are left | The test-key debris above |
| `.gitignore` | `/target` (workspace build folder) | Workspace layout |

The package of the app is still named `lumen`, so the binary stays `lumen.exe`. The UI, the provider behaviour, the data formats and the credential names are unchanged.

Size: core and shell together 5,992 lines of Rust. The shell is 971 of those (`commands.rs` 821, `main.rs` 150).

**Tests and results** (Windows 11 x64)

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace` | **42 passed**, 0 failed. The 39 from Phase 0 plus 3 new ones: an in-memory store round trip, address binding of saved and requested keys, and the legacy key migration. The OS-store round trip still runs against the real Windows Credential Manager. |
| `lumen-core` dependency tree | no Tauri crate. `keyring` is used only in `secrets.rs`. |
| e2e, 14 checks, debug build | **3 runs, each exit code 0**, "E2E PASSED". No data and no credential entries left afterwards. |
| `npm run build` (release) | pass: NSIS 3.45 MiB, MSI 4.84 MiB, `lumen.exe` 14,121,984 bytes |

**Release build smoke test** (driven by Claude with computer use, against the mock)

- Gemini preset pointed at the mock; sending a message gave a reply.
- Closing with the window's X ended the process.
- After relaunch: the chat and "1 connected" were restored, and a new message got a reply. The mock logged the key arriving at the Gemini route both times.
- Deleting the provider removed its credential entry (0 left).
- The test key appeared in neither `settings.json` nor `conversations.json`.
- The data folder was removed afterwards.

**Regressions found:** none in the app. During the work, a failed e2e run in Phase 0 turned out to have left test keys behind (see the preflight), which led to the e2e cleanup change.

**Remaining risks**

- The security review is still self-review by the same agent. No independent review has happened.
- The 5 preflight issues above are open.
- `MemoryStore` stands in for the OS store in most tests. Only one test uses the real Windows store, and none uses the macOS or Linux store.

**Status**

| | |
|---|---|
| Implemented | Everything in the table above |
| Tested (automated) | Rust tests (42), fmt, clippy, the core dependency check, e2e on Windows 11, release build |
| Manually verified | Release and debug builds driven by Claude with computer use, as listed above. **No person has done a hands-on session.** |
| Not yet verified | macOS and Linux (not built), the OpenAI Responses protocol end to end, a real process kill during a data migration, startup, memory and streaming benchmarks (only install size is measured), an independent security review, Unix file modes |

**Gate:** passed for the Phase 1 scope on Windows (same tests plus 3, core builds without Tauri, e2e and release build pass). The cross-platform and independent-review items above stay open and are not claimed.

## Phase 2: Settings center, typed bindings, Lumen confirmation window (2026-12-05)

**What changed**

| Item | Change |
|---|---|
| UI build | Vite 8 + Svelte 5 + TypeScript 5.9. Two pages: `ui/index.html` (app) and `ui/confirm.html` (confirmation window). Static files moved to `ui/public/`. The chat view (`ui/src/chat/`) is still plain JS, now loaded as ES modules. |
| Typed bindings | `ts-rs` on the settings, provider, step, log and response types. `cargo test` writes them to `ui/src/lib/bindings/`. New typed responses in `lumen-core/src/api.rs` (`SettingsView`, `Bootstrap`, `ProviderSaved`, `ProvidersChanged`, `DataInfo`, `About`, `ConfirmRequest`). Credentials reach the UI only as `CredentialState {hasKey, headers (names), needsReentry}`. |
| Settings center | 11 sections in `ui/src/settings/`: General, Appearance, Shortcuts, Providers & API, Models, AI Behavior, Instructions & Prompts, Tools & Integrations, Data & Storage, Privacy & Security, About Lumen. Auto-save through one `save()` with Saving/Saved/error states; Rust validates every change. |
| Providers & API | List with status (Ready, No key, Enter key again, Off), presets, editor with custom endpoint, auth header/prefix/query parameter, secret headers, query parameters, proxy, TLS check, connection test steps, duplicate, delete. Model discovery and per-model names live in Models. |
| Settings entry point | The bottom-left sidebar button is now a gear plus "Settings" (it showed a key and "Providers"). It opens Settings on General, like Ctrl+,. When no provider is ready it notes "Add a provider" (a dot when the sidebar is collapsed). |
| Confirmations | Every destructive action is confirmed in Lumen's confirmation window (`src-tauri/src/confirm.rs`, `ui/src/lib/ConfirmDialog.svelte`) instead of a native OS dialog. Delete chat, delete old chats (shorter retention) and quit-during-a-reply now go through Rust too; the chat page's own `#confirm` dialog is gone. Settings-only resets use the same component in the page. Security design in security.md. |
| Removed settings | `density`, `motion`, `sidebarWidth`, model `favorite`: stored but never implemented. |
| Not exposed in the UI (deferred) | top_p, frequency/presence penalties, extra JSON body, HTTP method, provider description, per-provider and per-model parameter overrides, model capability flags, editable starter templates, settings search. The backend keeps the fields that already existed. |

**Phase 1 issues fixed**

| Issue | Fix | Test |
|---|---|---|
| Destructive dialogs focused the destructive button, so Enter confirmed | Confirmation window with Cancel focused. Along the way, an interim fix that swapped the native dialog's buttons was found by the real-dialog test to make **Escape confirm** (the dialog plugin reports Escape as the second button's label). It was never committed. | `e2e/dialog.mjs`: Enter and Escape cancel, Tab then Enter confirms, on 7 of the 8 flows (not quit), with OS key presses |
| Blank model dropdown | Root cause: the screenshot tool hides windows of processes it was not granted, and the open `<select>` list is drawn by `msedgewebview2.exe`. With that process allowed, the list showed. Option colors are now set explicitly. | e2e contrast check of every option in light and dark themes |
| Deleted provider left a raw model ID | `modelLabel()` explains "provider removed" or "is turned off"; sending is blocked with an explanation | `ui/src/lib/models.test.ts`, e2e regression check |

**Tests and results** (Windows 11 x64)

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace` | **63 passed**, 0 failed (60 core, 3 app: the confirmation rules) |
| `npm run check` (svelte-check, warnings fail) | 0 errors, 0 warnings, 142 files |
| `npm run test:ui` | 8 passed (shortcuts, model labels) |
| `npm run build:ui` | pass |
| `e2e/run.mjs`, debug build | **31 checks, exit 0**, after the last Rust change. The 29 earlier checks plus: the Settings button (keyboard, collapsed sidebar), and the in-app confirmation dialog (focus, Enter, Escape, Tab). |
| `e2e/dialog.mjs`, debug build, no confirm bypass | **10 checks, exit 0**: the chat page cannot answer, read or forge a confirmation and its window is disabled meanwhile; Enter/Escape/Tab on the real window; light and dark rendering; fits 480×360; working and error states with the data unchanged; repeated and replayed answers refused; delete chat, restore backup (through the system file picker), shorter retention, remove keys, delete provider, delete all data. No data or credential entries left. |
| `npm run build` (release, from the committed code) | pass: NSIS 3.54 MiB, MSI 4.94 MiB, `lumen.exe` 14,386,176 bytes. The binary contains the `confirm.html` page. Not launched by hand. |

**Found and fixed during this phase**

- A failed or interrupted dialog-test run left test keys in Windows Credential Manager (5 entries, each verified to hold only the test key `sk-oa-111` before removal). The test now removes its own entries even when it fails. An earlier "0 entries" check had been run in Git Bash, where `cmdkey` output cannot be searched.
- A shortcut typed in lower case (`mod+n`) was rejected as "would get in the way of typing"; the modifier check is now case-insensitive.
- The file picker for restore and import now has its own title ("Choose a Lumen backup", "Import chats").

**Not verified**

- Quit-while-a-reply-is-streaming confirmation: implemented through the same window, not exercised by a test.
- A person has not used the new dialogs or Settings by hand. Screens were checked from automated screenshots and real screen captures.
- macOS and Linux: not built. The confirmation window uses a transparent owned window, which may behave differently there.
- The release build was built but not launched by hand in this phase.

**Status**

| | |
|---|---|
| Implemented | Everything in the tables above |
| Tested (automated) | Rust (63), svelte-check, UI unit tests (8), e2e (31), confirmation window e2e with OS key presses (10), release build |
| Manually verified | None by a person. Claude inspected screenshots of Settings, the sidebar and the confirmation dialog in both themes. |
| Not yet verified | Items in "Not verified", plus the open items from Phase 1 (independent security review, single-instance guard, benchmarks) |

## Stages B1–D: what is automated and what a person must still check (2026-12-05)

**Automated (Stage D run)**

| Check | Result |
|---|---|
| `cargo test --workspace`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `npm run check` | 72 passed (69 + 3); clean; clean; 0 errors |
| `node e2e/dialog.mjs` | 11 checks, 3 of 3 runs |
| `npx tauri build` | MSI and NSIS built |
| `npm run test:ui` | 22 tests, including `facts.test.ts` and account isolation in `picker.test.ts` |
| `node e2e/run.mjs` | 35 checks, passed 3 of 3 runs, including "Stage D": two Mistral accounts with different lists and facts, isolation, user override set and cleared, picker opened with no network request, exact model id sent |
| Picker timing (debug build, 5–250 entries with facts) | opens in 9–26 ms (B2: 6–27 ms); search 1.7–12 ms; 64 ms at 640×480, 1.5× DPI; details line updates in 0.04 ms per hover |

**Manual acceptance checklist:** written for these stages and now kept, still open, in [verification.md](verification.md#manual-checks-before-a-release).

**Known limits:** streaming is never reported by a provider list and so stays unknown unless set by hand; facts are not used to block or warn yet; no live provider was called by any test.
