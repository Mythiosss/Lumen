# Changelog

All notable changes to Lumen. Versions follow [Semantic Versioning](https://semver.org/).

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
- Conversations are stored in JSON (`conversations.json`); the planned SQLite storage migration (`docs/database.md`), MCP server support, and agent tools are not implemented yet.
- Manual human acceptance testing (including the real system file picker restore flow and live provider API calls) remains to be completed after release build verification; automated checks use local mock servers.

[0.1.0]: https://github.com/Mythiosss/Lumen/releases/tag/v0.1.0
