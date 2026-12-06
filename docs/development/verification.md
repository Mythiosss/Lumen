# Verification: quality gates, checks and benchmarks

## Quality gate

A phase is done only when all of these hold. The next phase does not start until then.

| # | Gate | How it is checked |
|---|---|---|
| 1 | Compiles | `cargo build` and `npm run build` (release) |
| 2 | Launches | The e2e test starts the real app and drives its window |
| 3 | Core functions work | e2e: provider setup, send, stream, retry, stop, model switch, rename, delete, restart |
| 4 | No provider regressions | `cargo test` (adapter and network tests for all 4 protocols) plus e2e against OpenAI, Anthropic and Gemini mocks |
| 5 | No secrets in logs | e2e checks the page, UI state and network log for the test keys. Unit tests cover redaction. |
| 6 | Tests pass | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, e2e |
| 7 | User data recoverable | e2e restart check. Any format change ships with a migration test, and the old file is kept. |

## How to run the checks (Windows)

From the repository root (a Cargo workspace: `crates/lumen-core` and the app in `src-tauri`; the UI is Svelte 5 + TypeScript + Vite in `ui/`):

```powershell
npm install
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                           # also writes the TS bindings to ui/src/lib/bindings/
git status --short ui/src/lib/bindings           # must print nothing: committed bindings match Rust
cargo tree -p lumen-core | Select-String tauri   # must print nothing
npm run check                                    # svelte-check, warnings are errors
npm run test:ui                                  # UI unit tests (node --test)
npm run test:config                              # release configuration checks
npm run build                                    # Windows release: Vite build, then tauri build
```

End-to-end tests. They need a debug build with the WebView2 DevTools port turned on and the UI embedded. **Never ship this build.**

```powershell
npm run build:ui
$env:TAURI_CONFIG = '{"app":{"windows":[{"title":"Lumen","width":1200,"height":800,"minWidth":640,"minHeight":480,"decorations":false,"visible":false,"label":"main","additionalBrowserArgs":"--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port=9223"}]}}'
cargo build -p lumen --features tauri/custom-protocol   # without the feature, a debug build loads the Vite dev server
Remove-Item Env:TAURI_CONFIG
node e2e/run.mjs target/debug/lumen.exe [screenshot folder]
node e2e/dialog.mjs target/debug/lumen.exe [screenshot folder]
node e2e/workspace.mjs target/debug/lumen.exe [screenshot folder]
node e2e/welcome.mjs target/debug/lumen.exe [screenshot folder]
node e2e/features.mjs target/debug/lumen.exe [screenshot folder]
```

- `run.mjs` drives the app through DevTools with real key events (CDP input). It answers confirmations with the debug-only `LUMEN_E2E_CONFIRM=yes` switch.
- `dialog.mjs` runs without that switch. It answers Lumen's confirmation window with real key presses sent **only to that window's page** over DevTools (`Input.dispatchKeyEvent`: trusted events with their default actions, such as Tab moving focus and Enter pressing the focused button). Before each key it checks that the page is the confirmation window showing the expected title. Nothing is typed at the OS level, so the run cannot type into another app, and it is safe to keep working while it runs. (Until 2026-12-05 it used OS-level SendKeys to the foreground window and failed at random steps when another window took focus.)
- The system file picker in the restore check cannot be pressed without OS keyboard input aimed at the foreground window. Debug builds therefore accept `LUMEN_E2E_PICK=<file>`, which makes the open-file picker return that file; release builds always show the picker. **Manual check before a release:** Settings → Data → Restore, pick a backup in the real picker, and confirm the restore dialog appears.
- Debug builds read `LUMEN_E2E_DATA_DIR`, and all three scripts point it at a new temporary folder, so they never read or change a real Lumen install's data. They still refuse to run if that folder already has settings. At the end they delete their data and remove only the credential entries their own run created, and they fail if any were left. The mock providers can also run on their own for manual testing: `node e2e/mock.mjs 8787` prints the base URLs and test keys.
- `features.mjs` covers reply scrolling (following a stream, scrolling up mid-stream, the jump control) and the experimental Memory and Sub-agents: defaults off, saving and refusing notes, retrieval and project isolation, the `delegate` tool's isolation, limits, cancellation and the no-fallback account rule. It uses the mock server's keyless local route.
- If an installed Lumen is running, the debug build can attach to its WebView2 profile and ignore the debug port. Set `WEBVIEW2_USER_DATA_FOLDER` to an empty temporary folder first (`features.mjs` does this itself), and use a new folder for each script. Only one script can run at a time, since they all use port 9223.
- `workspace.mjs` covers attachments, workspace folders, projects and sidebar chat folders, against the mock server's keyless local route. Files and folders come from a temporary directory through the debug-only `LUMEN_E2E_PICK_FILES` (paths separated by `|`) and `LUMEN_E2E_PICK_DIR`. It checks every original's SHA-256 and modified time before and after. **Manual check before a release:** attach a file with the real picker, drop a file from Explorer, and add a folder with the real folder picker.
- `welcome.mjs` covers the first-run welcome: a fresh install shows it, inline validation, an unreachable server, Back keeping what was typed, a keyless connection, preferences, no duplicate account, revisiting from Settings, Escape as "Set up later" across a restart, and settings from before the welcome existed (shown nothing, nothing overwritten). Each launch gets its own data and WebView2 folders.
- `npm run test:config` checks the release configuration: one version everywhere, the identifier, install mode, publisher and licence, the icons, and that no signing certificate or key is in the repository.

The `cmdkey /list` output is garbled in Git Bash (a `grep` there finds nothing even when entries exist). Check credential entries from PowerShell.

## Manual checks before a release

Automated tests use mock servers and debug-only switches, so these need a person on a Windows release build. None of them is recorded as done yet.

1. Connections: add a second account to a service, name it, and check the key is asked for again (never copied).
2. Delete one of two accounts: the other keeps working; chats of the deleted one explain why they can't send.
3. Composer picker: search by model, service and account; pick with the keyboard only (arrows, Enter, Esc); the button names the account.
4. Type a draft, open the picker and choose a model: the draft must not be sent.
5. With two accounts of one service, send from each and check (provider dashboard or usage page) that each request was billed to the chosen account.
6. Settings → Models → "Find available models" on a real account: models already added show their context with "the account's model list" and today's date; a provider that reports nothing shows "Not known", not "No".
7. Capabilities: set "Image input" to "No, set by me", check the picker details say "set by you", then choose the first option and check the reported value returns.
8. Hover or arrow through the picker: the details line follows; with a screen reader (Narrator), a row reads its facts and sources.
9. Light and dark themes, a narrow window and 150% scaling: picker and Models page stay readable.
10. Upgrade check: start this build on a copy of settings from the previous build; a saved context shows "saved earlier, source not recorded".
11. Restore through the real file picker: Settings → Data → Restore, pick a backup, and check the restore dialog appears.
12. Attach a file with the real file picker, drop a file from Explorer, and add a folder with the real folder picker.

## Benchmarks

No numbers are recorded until they are measured on real builds. Every benchmark runs on a **release** build, on the same machine and power plan, 5 runs each, reporting the median, plus the OS, CPU and build commit.

| Benchmark | Procedure | Baseline |
|---|---|---|
| Install size | Size of the NSIS installer and of the installed `lumen.exe` | Windows x64, phase 0: installer 3.37 MiB, exe 13.1 MiB. Phase 1: installer 3.45 MiB, MSI 4.84 MiB, exe 13.5 MiB (14,121,984 bytes). Phase 2: installer 3.54 MiB, MSI 4.94 MiB, exe 13.7 MiB (14,386,176 bytes) |
| Startup | Time from process start to the first `bootstrap` result, logged by the app behind a `LUMEN_BENCH` flag (to add) | not measured yet |
| Idle memory | Sum of private working set across `lumen.exe` and its WebView2 processes, 30 s after start with an empty profile and with the 1,000-chat fixture | not measured yet |
| Long conversation load | Time to open a 2,000-message chat (fixture): `openChat` start to the last turn rendered | not measured yet |
| Database write | Time to save one reply into a 1,000-chat history: today's JSON rewrite vs SQLite in phase 3 | to measure before phase 3 |
| Streaming responsiveness | Mock server sends 2,000 deltas at 5 ms intervals. Measure time from each delta's send to its paint, as p50 and p95. | not measured yet |
| Large rendering | A 50,000-character markdown reply with 30 code blocks: time to final render and longest main-thread task | not measured yet |

The fixtures and the bench script are built in phase 3, because the database write comparison is the first one that drives a decision.

## Other platforms

Current status per platform, including what CI covers, is in [platforms.md](../platforms.md).

Requirements and known differences (from the docs of each dependency; **none of it has been verified here**):

- **Build requirements:**
  - Windows: Rust (MSVC toolchain), Visual Studio Build Tools, Node.js. WebView2 ships with Windows 11.
  - macOS: Xcode command-line tools.
  - Linux: `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev` (tray), `librsvg2-dev`, `build-essential`.
- **Runtime:**
  - Windows: WebView2 runtime. Missing on some Windows 10 installs; the NSIS installer can bootstrap it.
  - macOS: WKWebView, built in.
  - Linux: WebKitGTK 4.1, plus a running Secret Service (GNOME Keyring or KWallet).
- **Credential backend:**
  - Windows Credential Manager: entries are named `provider:<id>.app.lumen.desktop`.
  - macOS Keychain: may ask the user to allow access on first use.
  - Linux Secret Service: without one, saving a key fails with an error. Lumen does not fall back to files.
- **File system:**
  - Data lives in `%APPDATA%\app.lumen.desktop`, `~/Library/Application Support/app.lumen.desktop` or `~/.local/share/app.lumen.desktop`.
  - Unix files are written `0600` and the folder is set to `0700`. This code is untested.
- **Packaging:**
  - Windows: unsigned installers trigger SmartScreen.
  - macOS: needs Developer ID signing plus notarization, or Gatekeeper blocks the app.
  - Linux: AppImage needs FUSE on some distributions.
- **Known limitations:**
  - The tray depends on the Linux desktop environment.
  - Confirmations use Lumen's own window on every OS; the file pickers are the system's and look different on each OS. The confirmation window is tested on Windows only.
  - `close to tray` on macOS behaves like a menu-bar app.

Dated phase reports (2026-12-05) are in [phase-reports.md](phase-reports.md).
