# Changelog

All notable changes to Lumen. Versions follow [Semantic Versioning](https://semver.org/).

## [0.3.1] - 2026-12-06

Windows (x64). Installers are not code-signed, so Windows SmartScreen may still warn.

### Fixed

- **The MSI installer now matches the redesigned NSIS installer.** In 0.3.0 only the NSIS `.exe` was redesigned. The MSI still showed WiX's stock dialogs, because Tauri builds it from a separate WiX template that the NSIS settings don't reach. It now uses the same Lintel panel and header and Lumen wording on its welcome, folder, finish, maintenance and removal pages. Removal says chats, settings and files are kept and API keys stay in Windows Credential Manager. The MSI still installs for all users and needs administrator rights, as before.

## [0.3.0] - 2026-12-06

Windows (x64) is the only tested platform. Installers are not code-signed, so Windows SmartScreen may still warn. Linux and macOS are not supported releases; CI for them exists but had not run when this was written.

### Added

- **Windows installer (NSIS) redesign.** Lintel sidebar and header images, Lumen-specific welcome, finish and uninstall wording, and a Launch Lumen option on the finish page. Still per-user, no administrator rights, and no extra pages. The uninstaller keeps chats, settings and files unless its opt-in tickbox is ticked, and says API keys in Windows Credential Manager are never removed. Checked on a real installer run (all pages, silent install, reinstall and uninstall).
- **In-app first-run welcome** for provider setup and preferences (separate from the installer), with an end-to-end test.
- CI workflow for Windows, Ubuntu and macOS (not yet run at the time of writing) and `npm run test:config` release checks.
- [docs/backlog.md](docs/backlog.md): workspace file editing, a Changes panel with diff viewer, approval modes and an environment panel are **not implemented**; they need a general tool layer (file and command tools with permissions) first.
- **Experimental Memory** (off by default, Settings → Experimental): short notes you save yourself, for every chat or for one project. Only notes that match a message are sent, within a token budget, and each reply lists the notes it used. Credential-like text is refused. See [docs/experimental.md](docs/experimental.md).
- **Experimental Sub-agents** (off by default): a model known to call tools may hand self-contained tasks to separate, tool-less requests through one `delegate` tool. Limits on count, concurrency, output, total tokens, time and rounds. Each run shows its status, result and usage, reported or estimated. Stop cancels them, and a missing sub-agent account fails instead of falling back to another one.
- A **Jump to latest** button while scrolled up during a reply. Lumen keeps your reading position when you scroll up mid-stream. Copy buttons confirm, and code block headers stay visible while scrolling.
- MIT [LICENSE](LICENSE).

## [0.2.0] - 2026-12-06

Windows (x64). Installers are not code-signed. See [docs/workspace.md](docs/workspace.md) for details.

### Added

- **Attachments.** Attach files with the paperclip or by dropping them on the window: text and code, PDF, Word (`.docx`), Excel (`.xlsx`), PowerPoint (`.pptx`), PNG, JPEG, WebP and GIF. Chips show name, type and size, image thumbnails, and a reason plus **Retry** for files that can't be added. Lumen keeps a copy in its data folder, named by content hash, and never changes the original.
- **Images** are sent only to models whose Image input is Yes, in each provider's own format (OpenAI Chat Completions, Responses, Anthropic, Gemini). Otherwise sending is refused with the reason; nothing is dropped silently.
- **Workspace folders.** Add local folders to a chat or project. For each message Lumen searches them for related files and sends short excerpts with paths and line numbers, within a budget set by the model's context window. `.gitignore` entries, build and dependency folders, `.env` files, keys and other sensitive files are skipped, and links are never followed. Replies show which files they used. Lumen only reads the folders.
- **Projects** (Settings → Projects): name, description, instructions and default folders shared by the chats in the project. `LUMEN.md` and `AGENTS.md` at a folder's top level are sent as project context, never as rules that override the app or the user.
- **Context popover** next to the paperclip: project, folders and their state (files, what was skipped, problems), instruction files, attachments, and what the last reply used.
- **Chat folders** in the sidebar: create, rename and delete folders (chats move to Unfiled), move chats between folders, collapse folders, and sort chats by recently updated, recently created, oldest first, A–Z or Z–A. The sort and collapsed folders are remembered. A **+** button next to the sort button starts a new chat.
- A chat's **⋯** menu in the sidebar with Rename, Move to folder and Delete.

### Changed

- Settings schema 3. A schema 2 file loads unchanged, and a copy is kept as `settings.backup-v2.json`. Providers and keys are not touched.
- Imported chats no longer bring folder paths, a project or a sidebar folder with them.
- Debug builds read `LUMEN_E2E_DATA_DIR`, so the end-to-end tests run in a temporary folder and never touch real Lumen data.

### Known limitations

- No drag and drop for chats, no manual folder order, no nested folders.
- Lumen does not edit workspace files or run commands.
- Workspace search is word-based (no embeddings); PDFs and Office files inside a workspace folder are not searched (attach them instead).
- Sensitive files are recognized by name only.
- The token estimate is about 3 characters per token, with a flat estimate per image.
- Not tested by a person yet: the real Windows file and folder pickers, dropping files from Explorer, and live provider calls with attachments. Automated tests use a mock server and debug-only picker overrides.

## [0.1.0] - 2026-12-05

Initial public release for Windows (x64). Installers are not code-signed.

### Added

- Chat workspace with streaming replies, sanitized Markdown rendering, syntax-labelled code blocks with copy buttons, reply copy and retry, stream cancellation, conversation search, title renaming, and chat deletion.
- 17 built-in provider presets: OpenAI (Chat Completions and Responses API), Anthropic, Google Gemini, Mistral AI, xAI, Cerebras, OpenRouter, DeepSeek, Groq, Together AI, Fireworks AI, SiliconFlow, Ollama, LM Studio, vLLM, and Custom endpoint (OpenAI Chat, Responses, Anthropic, or Gemini formats).
- Multiple named accounts per service (such as `Personal`, `Work`, and `Competition`), each with isolated credentials, base URL, model list, and enable/disable toggle.
- Account-aware composer model picker grouped by service and account, with multi-word search, recent picks, full keyboard navigation, and explicit account labeling on the composer button.
- Model intelligence and capability provenance tracking context window, tool calling, image input, structured output (JSON schema), and streaming with source attribution (`the account's model list`, `the provider's documentation`, `set by you`, or `saved earlier, source not recorded`), displaying unverified capabilities explicitly as "Not known".
- Settings center with 11 sections: General, Appearance, Shortcuts, Connections, Models, AI Behavior, Instructions & Prompts, Tools & Integrations, Data & Storage, Privacy & Security, and About Lumen.
- Export (Markdown and JSON), chat import, key-free settings and conversation backup/restore, retention cleanup, optional in-memory network log, and full data/credential wipe.
- Lintel brand identity, SVG lockups, and Windows/app icon assets.

### Improved

- Automatic settings schema v1-to-v2 migration (`service` and `label` assignment without altering credential IDs) and schema v2 downgrade name recovery.
- Typed Rust-to-TypeScript IPC contracts via `ts-rs` and `lumen-core` workspace separation.
- Step-by-step connection testing and model discovery refreshing capabilities for already-added models while preserving user overrides.

### Fixed

- Isolated destructive confirmation flow moved out of the chat webview and native OS dialogs into Lumen's own confirmation window (`confirm.html`), ensuring Cancel stays focused by default so Enter and Escape cancel rather than confirm.
- Model picker rows changed to `type="button"` so selecting a model never submits a drafted message.
- Deleted or disabled provider references in existing chats now display a clear explanation instead of a raw model ID, and prevent unintended requests.
- Explicit light and dark theme colors applied to `<select>` options.
- Case-insensitive shortcut conflict detection naming both conflicting actions.

### Security

- API keys and secret headers are stored in Windows Credential Manager (`app.lumen.desktop`) and never enter frontend state, `settings.json`, `conversations.json`, backups, or exports.
- Credentials are bound to their saved destination (base URL origin, endpoint origin, proxy, and TLS verification setting); cross-origin redirects are blocked, and `{model}` placeholders are restricted to the URL path.
- Provider errors and network log entries redact known secrets and strip query strings.
- Strict Content Security Policy (`default-src 'self'`, no remote `img-src`); remote images in replies are rendered as links rather than fetched.

These protections come from the project's own design and automated tests. No independent third-party security audit has been conducted.

### Known limitations

- Tested on Windows 11 x64 only; macOS and Linux builds are untested.
- Installers are unsigned, so Windows SmartScreen may warn before installation.
- No automatic updates; install newer releases over the existing installation.
- Fireworks AI has no OpenAI-compatible model list in Lumen; model IDs must be entered manually.
- Streaming capability is not reported by provider model lists and remains "Not known" unless set manually.
- Conversations are stored in JSON (`conversations.json`); the planned SQLite storage migration (`docs/architecture/database.md`), MCP server support, and agent tools are not implemented yet.
- Manual human acceptance testing (including the real system file picker restore flow and live provider API calls) remains to be completed after release build verification; automated checks use local mock servers.

[0.3.1]: https://github.com/Mythiosss/Lumen/releases/tag/v0.3.1
[0.3.0]: https://github.com/Mythiosss/Lumen/releases/tag/v0.3.0
[0.2.0]: https://github.com/Mythiosss/Lumen/releases/tag/v0.2.0
[0.1.0]: https://github.com/Mythiosss/Lumen/releases/tag/v0.1.0
