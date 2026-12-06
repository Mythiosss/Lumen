# Contributing to Lumen

Thank you for your interest in Lumen. It is a desktop AI chat app that connects to the user's own API keys and local model servers. It is built with Rust, Tauri 2, Svelte 5 and TypeScript, and it keeps API keys in the operating system's credential store.

Contributions are welcome: bug fixes, documentation, tests, accessibility improvements and features that fit the project. Small, focused changes that solve a real problem are more useful than large ones that add options nobody asked for. A change is finished when it is tested, documented where users or contributors need it, and honest about its limits.

## Before you contribute

- Read the [README](README.md) and the [documentation index](docs/README.md), especially the page for the area you want to change.
- Search the [open and closed issues](https://github.com/Mythiosss/Lumen/issues) and [pull requests](https://github.com/Mythiosss/Lumen/pulls) to see whether someone is already working on it.
- Check [docs/backlog.md](docs/backlog.md). It lists features that are known and deliberately not built yet, and what they depend on.
- **Open an issue before starting large work**: a new provider protocol, a change to how keys or user data are stored, the IPC contract, a new dependency, or anything that runs tools or touches the user's files. Agreeing on the approach first saves you from rewriting it.
- **Bugs:** open a [bug report](https://github.com/Mythiosss/Lumen/issues/new?template=bug_report.yml).
- **Ideas:** open a [feature request](https://github.com/Mythiosss/Lumen/issues/new?template=feature_request.yml).
- **Security problems:** never describe them in a public issue. Follow [SECURITY.md](SECURITY.md).

## Development environment

### Platform support

| Platform | Status for development |
|---|---|
| Windows 10/11 x64 | **Supported.** The only platform used on real hardware (Windows 11; Windows 10 is untested) and the only one with end-to-end tests. |
| Ubuntu 24.04 x64 | Experimental. CI builds, tests and bundles it, but nobody has used Lumen on it. |
| macOS (Apple silicon) | Experimental. CI builds, tests and bundles it, but nobody has used Lumen on it. |

See [docs/platforms.md](docs/platforms.md) for details.

### Requirements

- **Node.js 22.18 or later**, with the npm that comes with it. The UI unit tests run `.ts` files directly with `node --test`, which needs Node 22.18 or later. CI uses Node 24.
- **Rust stable** with `rustfmt` and `clippy` (`rustup component add rustfmt clippy`). The crates use Rust edition 2021.
- **Tauri 2 prerequisites** for your system ([Tauri's prerequisites guide](https://v2.tauri.app/start/prerequisites/)):
  - **Windows:** the MSVC Rust toolchain, Visual Studio Build Tools with the "Desktop development with C++" workload, and the Microsoft Edge WebView2 Runtime (included in Windows 11).
  - **Ubuntu 24.04 (experimental):** `sudo apt-get install -y build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libdbus-1-dev pkg-config`. Storing keys needs a running Secret Service such as GNOME Keyring.
  - **macOS (experimental):** the Xcode command-line tools.
- **Git.**

The Tauri CLI is a dev dependency, so `npm install` provides it. You don't need to install it globally.

## Getting started

1. Fork [Mythiosss/Lumen](https://github.com/Mythiosss/Lumen) on GitHub.
2. Clone your fork and add the main repository as `upstream`:

   ```powershell
   git clone https://github.com/<your-username>/Lumen.git
   cd Lumen
   git remote add upstream https://github.com/Mythiosss/Lumen.git
   ```

3. Install the dependencies:

   ```powershell
   npm ci
   ```

4. Start the app in development mode. This runs the Vite dev server on port 1420 and opens the Tauri window:

   ```powershell
   npm start
   ```

   Development builds use the same data folder (`%APPDATA%\app.lumen.desktop`) and the same Credential Manager entries as an installed Lumen. To keep your own chats and settings out of it, point debug builds at an empty folder first with `$env:LUMEN_E2E_DATA_DIR = "$env:TEMP\lumen-dev"`. Keys are still saved in Credential Manager, so use test keys.

5. Run the tests (all commands are listed under [Testing](#testing)):

   ```powershell
   cargo test --workspace
   npm run check
   npm run test:ui
   ```

6. Build the release installers. The output goes to `target/release/bundle/`, and the installers are unsigned:

   ```powershell
   npm run build
   ```

7. Create a branch for your change:

   ```powershell
   git fetch upstream
   git switch -c fix/short-description upstream/main
   ```

## Project structure

| Path | Purpose |
|---|---|
| `crates/lumen-core/` | Rust core with no Tauri dependency: provider adapters (`src/adapters/`), HTTP and streaming, settings and chat storage, credentials, attachments, workspace search, memory and sub-agents. Most logic and most Rust tests live here. |
| `src-tauri/` | The Tauri 2 app: IPC commands, windows, tray, the confirmation window, and packaging (`tauri.conf.json`, icons, NSIS files in `nsis/`, MSI files in `wix/`). |
| `ui/` | The front end, built by Vite. `src/settings/` holds the Svelte Settings center, `src/chat/` the plain-JavaScript chat view, `src/confirm/` the confirmation window, and `src/lib/` shared TypeScript with its unit tests. |
| `ui/src/lib/bindings/` | TypeScript types generated from Rust by `cargo test` (ts-rs). Don't edit them by hand; commit them when they change. |
| `ui/public/` | Static assets: styles, fonts, brand SVGs and vendored libraries (`marked`, `DOMPurify`). |
| `e2e/` | End-to-end tests that drive a debug build through WebView2 DevTools, and a mock provider server (`mock.mjs`). Windows only. |
| `scripts/` | Release configuration checks (`npm run test:config`). |
| `docs/` | User, architecture and development documentation. See the [index](docs/README.md). |
| `.github/` | The CI workflow and the issue and pull request templates. |
| `.cargo/config.toml` | Tells `cargo test` where to write the generated TypeScript bindings. |
| `Cargo.toml`, `Cargo.lock` | The Cargo workspace (`crates/lumen-core`, `src-tauri`) and its locked versions. |
| `package.json`, `package-lock.json` | npm scripts and front-end dev dependencies. |
| `vite.config.ts`, `tsconfig.json` | Front-end build and type-checking settings. |
| `BRAND.md`, `DESIGN.md`, `PRODUCT.md` | Brand rules, the UI design system, and what the product is and is not (also read by the design tooling). |
| `CHANGELOG.md` | Release history. Add an entry for changes users will notice. |

## Coding guidelines

Follow the style of the code around your change. These are the conventions already used in the project.

### Rust

- Format with `cargo fmt`. `cargo clippy --workspace --all-targets -- -D warnings` must pass with no warnings.
- Put logic in `lumen-core` when it doesn't need Tauri. `lumen-core` must not depend on Tauri: `cargo tree -p lumen-core | Select-String tauri` must print nothing.
- Tauri commands return `Result<T, String>`. The error string is shown to the user, so write it in plain language and never include a key, token or secret header.
- Don't panic on input from a provider, a file or the UI. Return an error instead.
- Changing a type shared with the UI regenerates `ui/src/lib/bindings/` when you run `cargo test`. Commit the regenerated files; `git status --short ui/src/lib/bindings` must be clean afterwards.
- Changing the settings or chat file format needs a migration, a test for it, and a backup of the old file, as earlier schema changes did.

### TypeScript and Svelte

- `npm run check` (svelte-check with warnings treated as errors) is the type check and lint step. The project has no ESLint or Prettier setup, so match the formatting of the surrounding file.
- The Settings center is Svelte 5. The chat view in `ui/src/chat/` is plain JavaScript; keep it that way unless an issue agrees on a migration.
- Call Rust through the typed wrappers in `ui/src/lib/api.ts` (or `ui/src/chat/api.js` in the chat view). New or changed commands and events go in [docs/architecture/contract.md](docs/architecture/contract.md).
- Put logic that can be tested without the UI in `ui/src/lib/` with a `*.test.ts` next to it.

### UI and accessibility

- Use the existing tokens and components (`ui/public/style.css`, the Svelte components in `ui/src/settings/`) and follow [DESIGN.md](DESIGN.md) and [BRAND.md](BRAND.md). Check light and dark themes.
- Everything must work from the keyboard, with a visible focus and an accessible name on every control.
- Write labels and messages in plain language. When Lumen doesn't know a value, say "Not known" rather than guessing.
- Attach screenshots of UI changes to the pull request.

### Security

Lumen handles API keys and private conversations, so these rules apply to every change:

- API keys and secret headers stay in Rust and the OS credential store. They never go into front-end state, `settings.json`, chat files, backups, exports, logs or error messages.
- A credential is bound to the destination it was saved for. Don't weaken that binding, the redirect checks or the redaction of provider errors.
- Destructive actions are confirmed in Lumen's separate confirmation window, with Cancel focused by default.
- Keep the Content Security Policy strict. Don't load remote scripts, styles or images.
- Lumen only reads workspace folders and skips sensitive files. Don't add file writes, command execution or broader file access without an agreed design (see [docs/backlog.md](docs/backlog.md)).
- [docs/security.md](docs/security.md) has the full threat model. Changes that affect it should update it.

### Dependencies and maintainability

- Avoid new dependencies. Use the standard library or what the project already has; if a new crate or npm package is really needed, explain why in the pull request.
- Keep changes small and readable. Comment why something is done when the code can't show it.
- Update documentation in the same pull request as the behavior it describes, and don't describe features that don't exist yet.

## Testing

Run the checks that cover your change before opening a pull request. CI runs everything here except the end-to-end tests on Windows, Ubuntu and macOS.

| What | Command |
|---|---|
| Rust formatting | `cargo fmt --all --check` |
| Rust lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Rust tests (also regenerates the TypeScript bindings) | `cargo test --workspace` |
| Type check and Svelte lint | `npm run check` |
| UI unit tests | `npm run test:ui` |
| Release configuration (versions, installer settings, no signing keys in the repository) | `npm run test:config` |
| Production build and installers | `npm run build` |
| End-to-end tests (Windows) | `node e2e/run.mjs`, `dialog.mjs`, `workspace.mjs`, `welcome.mjs`, `features.mjs`, each with the path to a debug build |

The end-to-end tests need a special debug build with the WebView2 DevTools port turned on. [docs/development/verification.md](docs/development/verification.md) has the exact build command, what each script covers, and how they isolate their data from a real Lumen install. Never distribute that build.

Some things can't be tested automatically, such as the real file pickers, dropping files from Explorer and live provider calls. If your change touches them, test them by hand (see the manual checks in [verification.md](docs/development/verification.md#manual-checks-before-a-release)) and say so in the pull request.

**Report what you ran.** In the pull request, list the commands you ran and their results, and name any check you could not run (for example, end-to-end tests on a non-Windows machine). Don't say a test passed unless you ran it.

## Pull requests

- **Branches:** use a short descriptive name such as `fix/picker-escape` or `docs/install-steps`. There is no enforced scheme.
- **Commits:** the history uses a short imperative sentence starting with a capital letter and no prefix, for example `Make two end-to-end steps wait instead of racing`. Keep each commit to one logical change.
- **Keep it focused:** one problem per pull request. Unrelated refactoring or formatting makes review harder.
- **Description:** fill in the [pull request template](.github/PULL_REQUEST_TEMPLATE.md): what changed and why, the related issue (`Fixes #123`), the tests you ran, screenshots for UI changes, and known limitations.
- **Documentation:** update the README, the relevant page in `docs/` and `CHANGELOG.md` when users will notice the change.
- **Review:** a maintainer reviews every pull request, and CI must pass. Expect questions or requests for changes, especially about security and user data. Push follow-up commits to the same branch instead of opening a new pull request.

## Translating the README

README translations come from the community. Each one is a new `README.<locale>.md` file in the repository root, submitted as a pull request like any other change; the English `README.md` stays the source of truth and is not edited in a translation pull request. Before starting, check the progress tracker and the step-by-step instructions in [docs/translations/README.md](docs/translations/README.md). Only the README is translated; the app and the other documents are English only.

## Licensing

Lumen is released under the [MIT License](LICENSE). By contributing, you agree that your contribution is licensed under the same terms. Only submit code and assets that you wrote or have the right to submit under the MIT License, and keep the license notices of any third-party material.

## Questions and support

Ask questions and start discussions in [GitHub Issues](https://github.com/Mythiosss/Lumen/issues). For security problems, follow [SECURITY.md](SECURITY.md) instead.
