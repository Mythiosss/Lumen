<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="ui/public/brand/logo-white.svg">
    <source media="(prefers-color-scheme: light)" srcset="ui/public/brand/logo-black.svg">
    <img src="ui/public/brand/logo-primary.svg" alt="Lumen" width="260">
  </picture>
</p>

<p align="center">
  <strong>One workspace for your AI models, accounts, and conversations.</strong>
</p>

<p align="center">
  A Windows desktop AI chat client that connects directly to your own provider API keys and local servers, keeping multiple accounts organized and credentials in Windows Credential Manager.
</p>

<p align="center">
  <a href="https://github.com/Mythiosss/Lumen/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Mythiosss/Lumen"></a>
  <a href="https://github.com/Mythiosss/Lumen/releases"><img alt="Release downloads" src="https://img.shields.io/github/downloads/Mythiosss/Lumen/total"></a>
  <a href="https://github.com/Mythiosss/Lumen/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/Mythiosss/Lumen"></a>
  <a href="https://github.com/Mythiosss/Lumen/network/members"><img alt="GitHub forks" src="https://img.shields.io/github/forks/Mythiosss/Lumen"></a>
  <a href="https://github.com/Mythiosss/Lumen/commits/main"><img alt="Last commit" src="https://img.shields.io/github/last-commit/Mythiosss/Lumen"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
</p>

<p align="center">
  <a href="#install-windows">Installation</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#provider-compatibility">Providers</a> ·
  <a href="#security-and-privacy">Security</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="https://github.com/Mythiosss/Lumen/releases">Releases</a>
</p>

---

## What Lumen is

Lumen is a Windows desktop chat application built with Rust, Tauri 2, Svelte 5, and TypeScript. Instead of juggling separate browser tabs for different AI services or signing in and out of personal, team, and competition accounts, you connect your own API keys and local inference servers inside one native window.

Each conversation stays bound to the exact account and model you selected, conversations and settings are stored locally on your machine, and API keys stay in Windows Credential Manager rather than in application config files or frontend state.

<p align="center">
  <img src="docs/images/chat.png" alt="Lumen chat view showing a user question, an assistant reply with a copyable Rust code block, and the composer displaying the selected model and account" width="820">
</p>
<p align="center">
  <em>Main chat view with streaming Markdown rendering, code copy controls, and explicit account/model selection in the composer.</em>
</p>

## Features

### Multi-provider connections

- **17 built-in presets:** OpenAI (Chat Completions and Responses API), Anthropic, Google Gemini, Mistral AI, xAI, Cerebras, OpenRouter, DeepSeek, Groq, Together AI, Fireworks AI, SiliconFlow, Ollama, LM Studio, vLLM, and Custom endpoint.
- **Custom endpoints:** Connect any server compatible with the OpenAI Chat, OpenAI Responses, Anthropic Messages, or Google Gemini formats, with configurable base URL, full endpoint override (`{model}` path placeholder), auth scheme (Bearer, custom header, query parameter, or none), secret headers, query parameters, proxy, and TLS certificate verification toggle.
- **Model discovery:** Fetch available models directly from supported provider endpoints in **Settings → Models** and review or refresh their listed metadata.

### Multiple accounts

- **Multiple accounts per provider:** Add the same provider more than once with custom labels up to 60 characters (for example `Personal`, `Work`, and `Competition` under OpenAI).
- **Independent account management:** Enable or disable individual accounts, duplicate connection settings without copying API keys, test connections step-by-step, or remove individual accounts.
- **Explicit account selection and isolation:** Each account keeps its own API key, base URL, model list, and capability metadata. Keys are never copied or shared across accounts.

### Account-aware model selection

- **Unified model picker:** Groups models alphabetically by service and then by account, showing the active account directly on the composer button (for example `gpt-5 · Competition`) whenever a service has multiple accounts.
- **Search and recent selections:** Once 9 or more model entries exist, the picker provides multi-word substring search across model name, model ID, service, and account label, plus a **Recent** section for the last 3 used account/model pairs.
- **Keyboard navigation:** Open the picker, search, move with arrow keys / Home / End, confirm with Enter, and dismiss with Escape.
- **No silent account switching:** A conversation keeps its chosen account and model. If an account is disabled, removed, or missing its key, Lumen surfaces the reason and asks you to choose another model instead of silently falling back to another account.

### Model intelligence and capability provenance

For each model, Lumen tracks five capabilities when available:

- **Context window** (in tokens)
- **Tool calling**
- **Image input**
- **Structured output (JSON schema)**
- **Streaming**

Every recorded fact stores its provenance:

- **The account's model list** (with the date fetched)
- **The provider's documentation** (bundled for select preset models, with the date checked)
- **Set by you** (manual overrides in **Settings → Models → Capabilities**, stored separately so clearing an override restores the reported value)
- **Saved earlier, source not recorded** (context lengths migrated from earlier settings)

Facts that a provider does not report and the user has not set are displayed explicitly as **Not known**, never guessed or shown as **No**. Note that provider model lists do not currently report streaming capability, so streaming stays **Not known** unless set manually.

<p align="center">
  <img src="docs/images/model-picker.png" alt="Account-aware model picker grouped by service and account, showing context hints and a bottom details bar with capability values and sources" width="820">
</p>
<p align="center">
  <em>Model picker displaying service and account grouping, context hints, and the capability provenance details line.</em>
</p>

### Credential security

- **OS credential storage:** API keys and custom secret header values are stored in Windows Credential Manager under `app.lumen.desktop` (`provider:<id>`), never in `settings.json`, `conversations.json`, backups, or exports.
- **Backend-controlled handling:** The UI sends write-only `SecretInput` payloads to Rust and receives only presence flags (`hasKey`, header names, `needsReentry`). API keys never enter frontend state.
- **Endpoint-bound credentials:** Every saved credential is bound to the exact origin of its base URL, custom endpoint, proxy, and TLS verification setting. Changing the destination invalidates the binding and requires re-entering the key. HTTP redirects to a different origin are refused.
- **Isolated confirmations:** Destructive actions (deleting a chat, deleting an account, clearing keys, restoring backups, shortening retention so existing chats expire, clearing chat history, deleting all data, or quitting mid-reply) open a separate Rust-owned confirmation window with Cancel focused by default that the chat view cannot answer or forge.

<p align="center">
  <img src="docs/images/connections.png" alt="Settings Connections view listing Anthropic, Google Gemini, and OpenAI with two accounts, each marked Ready" width="820">
</p>
<p align="center">
  <em>Settings → Connections grouping accounts by service with per-account status indicators.</em>
</p>

*Note: All screenshots above were captured from Lumen running against a local mock server with demo accounts (`Personal`, `Work`, `Competition`). No real API keys or personal conversations are shown.*

### Files, folders and projects

- Attach text, code, PDF, Word, Excel, PowerPoint and image files from the paperclip or by dropping them on the window. Images go only to models that read images.
- Add local folders to a chat or a project: Lumen searches them for files related to each message and sends short excerpts with paths and line numbers. Sensitive files, `.gitignore` entries and build folders are skipped. Lumen only reads.
- Projects hold instructions and default folders for related chats. `LUMEN.md` and `AGENTS.md` are read as project context.
- Organize chats in sidebar folders and sort them by date or name.

Details: [docs/workspace.md](docs/workspace.md).

### Experimental (off by default)

- **Memory:** short notes you save, for every chat or for one project. Lumen sends only the notes that match a message, within a token budget, and shows which ones each reply used.
- **Sub-agents:** a model known to call tools can hand a self-contained task to a separate, tool-less request. Limits, cancellation and per-run usage are all visible, and Lumen never switches accounts on its own.

Details: [docs/experimental.md](docs/experimental.md).

### Conversation experience

- Streaming replies rendered as sanitized Markdown (`marked` + `DOMPurify`) with syntax-labelled code blocks and one-click copy.
- Remote images in model replies are stripped and shown as clickable links rather than fetched over the network.
- Copy replies, retry the last prompt, stop an active stream, search conversations, rename titles, and delete chats.
- Global and per-chat controls for system instructions (built-in presets or custom), temperature, max tokens, history limit, context-fit truncation, and optional token usage display per reply.
- Light, dark, and system themes; Geist or system font; adjustable reply font size (12–22 px) and UI zoom (80–150%); customizable keyboard shortcuts; optional close-to-tray and launch-on-startup.
- Local export (Markdown or JSON), chat import, key-free settings/chat backup and restore, retention auto-cleanup, optional in-memory network request log (method, query-stripped URL, status, timing), and one-click **Delete all Lumen data**.

## Install (Windows)

The current release is **[0.3.1](https://github.com/Mythiosss/Lumen/releases/latest)** ([changelog](CHANGELOG.md)). Lumen provides prebuilt 64-bit Windows installers on the [GitHub Releases](https://github.com/Mythiosss/Lumen/releases) page. Ordinary users do **not** need Rust or Node.js installed.

| Platform | Status |
|---|---|
| Windows 10/11 x64 | Supported. Installers are published with each release. Tested on Windows 11 only. |
| Ubuntu 24.04, macOS (Apple silicon) | Not supported yet. CI builds and tests them, but no packages are published and nobody has used Lumen on them. See [docs/platforms.md](docs/platforms.md). |

1. Open [Releases](https://github.com/Mythiosss/Lumen/releases/latest) (or browse all releases at [https://github.com/Mythiosss/Lumen/releases](https://github.com/Mythiosss/Lumen/releases)).
2. Download one of the Windows x64 installers:
   - **`Lumen_<version>_x64-setup.exe` (NSIS)** — Per-user installation, does not require administrator privileges. Recommended for most users.
   - **`Lumen_<version>_x64_en-US.msi` (MSI)** — Machine-wide installation, requires administrator privileges. Useful for shared or managed systems.
3. *(Optional)* Verify the download against `SHA256SUMS.txt` from the same release using PowerShell:
   ```powershell
   Get-FileHash .\Lumen_0.3.1_x64-setup.exe -Algorithm SHA256
   ```
4. Run the downloaded installer and follow the setup steps.
   - Because the installers are **not code-signed**, Windows SmartScreen may display *"Windows protected your PC"*. Click **More info** → **Run anyway** only after confirming the installer came from `Mythiosss/Lumen` Releases and its SHA-256 hash matches.
5. Launch **Lumen** from the Start menu.

**System requirements:** Windows 10 or Windows 11 (64-bit; tested on Windows 11) and Microsoft Edge WebView2 Runtime (included on Windows 11; the NSIS installer downloads it automatically if missing). See [docs/install.md](docs/install.md) for update, data location, and uninstall instructions.

## Getting started

1. Launch Lumen. When no providers are configured, Settings opens automatically on **Connections**.
2. Click **Add service** and choose a provider (or **Custom endpoint**).
3. Enter an account label (such as `Personal` or `Work`) and paste your API key. Leave **Base URL** blank to use the provider's official endpoint.
4. Click **Test connection** to verify reachability, authentication, and model access, then click **Save**.
5. Open **Settings → Models** and click **Find available models** to load models and any provider-reported capabilities into that account's list.
6. Close Settings, select your account and model from the composer menu, and start a conversation.

To add another account for the same service, open **Settings → Connections**, expand the service, and click **Add \<Service\> account**.

> **Important:** Lumen is a client application only. It does **not** include AI credits or subscriptions. You must supply your own API keys (or run a local inference server), and all usage, billing, and rate limits apply directly through your provider accounts.

## Provider compatibility

| Provider | Integration type | Model discovery | Notes |
|---|---|---|---|
| **OpenAI** | Native (Chat Completions or Responses API) | Yes (`GET /models`) | Choose either Chat Completions or Responses per account. |
| **Anthropic** | Native (Messages API) | Yes (`GET /v1/models`) | API keys only (`x-api-key`). Claude consumer subscription sign-in is not supported. Bundled preset models include docs-sourced facts. |
| **Google Gemini** | Native (Generative Language API) | Yes (`GET /v1beta/models`) | Uses `x-goog-api-key` header and reports `inputTokenLimit`. |
| **xAI** | Native (Responses API) | Yes (`GET /v1/models`) | Uses xAI's Responses API and reads `context_length`. |
| **Mistral AI** | OpenAI-compatible (Chat Completions) | Yes (`GET /v1/models`) | Reads `max_context_length`, `function_calling`, and `vision` flags. |
| **DeepSeek** | OpenAI-compatible (Chat Completions) | Yes (`GET /models`) | Reads `context_window` and `input_modalities`. |
| **Cerebras** | OpenAI-compatible (Chat Completions) | Yes (`GET /v1/models`) | Model list does not include context size; set manually if needed. |
| **Groq** | OpenAI-compatible (Chat Completions) | Yes (`GET /models`) | Reads `context_window`. |
| **Together AI** | OpenAI-compatible (Chat Completions) | Yes (`GET /v1/models`) | Uses `https://api.together.ai/v1`; legacy `.xyz` accounts remain bound to their saved address. |
| **Fireworks AI** | OpenAI-compatible (Chat Completions) | No (partial) | Does not expose an OpenAI-style model list; enter model IDs manually (`accounts/fireworks/models/...`). |
| **SiliconFlow** | OpenAI-compatible (Chat Completions) | Yes (`GET /models`) | Defaults to `api.siliconflow.com`; configurable to `api.siliconflow.cn`. |
| **OpenRouter** | Aggregator (OpenAI-compatible) | Yes (`GET /models`) | Reads `context_length`, `supported_parameters` (`tools`, `structured_outputs`), and `architecture.input_modalities`. |
| **Ollama** | Local server (OpenAI-compatible) | Yes (`GET /models`) | Defaults to `http://localhost:11434/v1`; no API key required by default. |
| **LM Studio** | Local server (OpenAI-compatible) | Yes (`GET /models`) | Defaults to `http://localhost:1234/v1`; no API key required by default. |
| **vLLM** | Local server (OpenAI-compatible) | Yes (`GET /models`) | Defaults to `http://localhost:8000/v1`; no API key required by default. |
| **Custom endpoint** | OpenAI Chat, Responses, Anthropic, or Gemini | Server-dependent | Supports custom auth headers/query params, secret headers, proxy, and manual model IDs. |

See [docs/integrations.md](docs/integrations.md) for endpoint details, verified documentation references, capability field mappings, and unsupported/deferred services.

## Security and privacy

- **Credential isolation:** API keys and secret headers are stored in Windows Credential Manager (`app.lumen.desktop`) and never leave the Rust backend or appear in `settings.json`, `conversations.json`, backups, exports, or error logs.
- **Destination binding and redirect safety:** Credentials are bound to the exact base URL origin, endpoint origin, proxy, and TLS setting they were saved with, and HTTP redirects to another origin are blocked.
- **Redaction and minimal network log:** Provider error responses are scrubbed of known secrets and credential query parameters before display. The optional network log stays in memory only and records timestamps, methods, query-stripped URLs, HTTP status codes, and timings.
- **Local storage and deletion:** Settings and chats are saved locally in `%APPDATA%\app.lumen.desktop` (`settings.json` and `conversations.json`), with copies of attached files in its `files` folder. Lumen contains no telemetry, analytics, or account system. Use **Settings → Data & Storage → Delete all Lumen data** to wipe local files, attachment copies and stored credentials.

These protections reflect the project's architecture and automated test suite. **No independent third-party security audit has been performed.** Read [docs/security.md](docs/security.md) for the complete threat model and known limits.

## Troubleshooting

| Issue | Suggested action |
|---|---|
| Windows SmartScreen blocks the installer | The installers are unsigned. Verify the SHA-256 hash against `SHA256SUMS.txt` from Releases, then choose **More info → Run anyway**. |
| `HTTP 401` or invalid key error | Confirm the API key in **Settings → Connections** belongs to the selected account and is active. |
| Key needs to be entered again | Changing a connection's base URL, endpoint, proxy, or TLS setting invalidates the saved credential binding by design. Re-enter the key and save. |
| Local server (Ollama, LM Studio, vLLM) does not respond | Ensure the local server is running and that the base URL and port match in **Settings → Connections**. |
| Model menu is empty | Run **Find available models** in **Settings → Models** or enter a model ID manually (required for Fireworks AI). |
| A capability shows **Not known** | The provider did not report that field in its model list. Set your own value under **Capabilities** in **Settings → Models**. |
| Blank application window | Confirm Microsoft Edge WebView2 Runtime is installed on Windows, then relaunch Lumen. |

## For developers

Lumen is a Cargo workspace with a Tauri 2 desktop shell and a Vite + Svelte 5 + TypeScript front end:

- `crates/lumen-core/`: the Rust core (provider adapters, HTTP and streaming, credentials, storage, attachments and workspace search). No Tauri dependency.
- `src-tauri/`: the Tauri 2 app, IPC commands, tray, the confirmation window and installer packaging.
- `ui/`: the Svelte 5 Settings center and confirmation window, and the plain-JavaScript chat view (`ui/src/chat/`).

Quick start on Windows (Node.js 22.18+, Rust stable with the MSVC toolchain, Visual Studio Build Tools and WebView2):

```powershell
npm ci
npm start              # Vite dev server + the Tauri app
cargo test --workspace # Rust tests; also regenerates ui/src/lib/bindings/
npm run check          # svelte-check, warnings are errors
npm run test:ui        # UI unit tests
npm run build          # release build and unsigned NSIS and MSI installers
```

[CONTRIBUTING.md](CONTRIBUTING.md) covers the full setup, every check including the end-to-end tests, coding guidelines and the pull request process.

## Documentation

The [documentation index](docs/README.md) lists every document. The main ones:

- [docs/install.md](docs/install.md): Windows installation, verification, updates and uninstallation
- [docs/workspace.md](docs/workspace.md): attachments, workspace folders, projects and chat folders
- [docs/experimental.md](docs/experimental.md): the experimental Memory and Sub-agents features
- [docs/integrations.md](docs/integrations.md): provider protocols, endpoints and capability field mapping
- [docs/platforms.md](docs/platforms.md): platform status, installers and code signing
- [docs/security.md](docs/security.md): threat model, mitigations and security review notes
- [docs/architecture/](docs/README.md#architecture): IPC contract, technology stack decision, planned database and stage plans
- [docs/development/verification.md](docs/development/verification.md): quality gates, end-to-end setup and manual acceptance checklist
- [PRODUCT.md](PRODUCT.md): what Lumen is and is not, its capabilities and principles
- [docs/backlog.md](docs/backlog.md): features that are not implemented yet
- [CHANGELOG.md](CHANGELOG.md): release history and known limitations
- [BRAND.md](BRAND.md): Lintel symbol, wordmark and icon rules

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request, and report security problems as described in [SECURITY.md](SECURITY.md), never with details in a public issue.

## Translations

This English README is the canonical version. No translations are available yet. Community translations are welcome through pull requests; see the [translation guide and progress tracker](docs/translations/README.md).

## License

Lumen is open-source software released under the MIT License. You may use, copy, modify and distribute it under the terms of that license. See [LICENSE](LICENSE) for the full text.

The MIT License covers Lumen's own code. Bundled third-party assets and dependencies keep their own licenses, and the AI services you connect to have their own terms. Third-party assets and dependencies include Geist and Geist Mono fonts by Vercel (SIL Open Font License, `ui/public/fonts/OFL-Geist.txt`), `marked` (MIT) and `DOMPurify` (Apache-2.0) in `ui/public/vendor/`, Lucide icons (ISC, `ui/public/icons/LICENSE-Lucide.txt`), Tauri (MIT or Apache-2.0) and Svelte (MIT).

Lumen is an independent project and is not affiliated with OpenAI, Anthropic, Google, Mistral AI, xAI, or any other model provider.
