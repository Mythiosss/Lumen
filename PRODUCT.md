# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

- **Developers and technical users who work with several AI providers.** They hold API keys for more than one service (for example OpenAI, Anthropic, Google Gemini, OpenRouter) or run local models (Ollama, LM Studio, vLLM), often with separate personal, work or competition accounts, and want one desktop window instead of a browser tab and sign-in per service.
- **People who prefer a desktop app** to a website for long working sessions: their chats and settings stay on their own computer, and their keys stay in the operating system's credential store.
- **Contributors** who want to read, run and extend an open-source AI desktop app built with Rust and Tauri.

Lumen is not for people who want an AI subscription included: it ships no credits, no accounts and no hosted service. Every user brings their own API keys or local server.

## Product Purpose

Lumen is an open-source, multi-provider AI desktop workspace. It brings different AI providers, accounts and models into one coherent desktop application, with the user in control of which account and model every conversation uses.

Success means that someone with several providers and accounts can set them up once, always see which account a chat is using, never be switched to another account behind their back, and trust that keys and conversations stay on their computer.

What Lumen is not:

- Not a Claude-only or single-provider app. Anthropic is one of 17 presets.
- Not a browser wrapper around provider websites. It talks to provider APIs directly from a native app.
- Not a claim that every provider or model works: only the presets and the four API formats listed under Capabilities are implemented, and model capabilities that a provider doesn't report are shown as "Not known".
- Not an autonomous coding agent. It reads workspace folders but never writes to them or runs commands.

## Positioning

- **Accounts are first-class.** The same service can be added many times as named accounts, each with its own key, address, model list and model facts. The composer always names the account when a service has more than one, and a chat never falls back to another account or service.
- **Facts have sources.** Every model capability Lumen shows (context window, tool calling, image input, structured output, streaming) says where it came from: the account's model list, the provider's documentation, or the user. Unknown is shown as "Not known", never as "No" and never guessed.
- **Keys never reach the interface.** API keys live in the OS credential store, are bound to the exact destination they were saved for, and never enter the web view, settings files, backups, exports or logs.
- **Local and open.** Chats, settings and attachment copies are local files. There is no telemetry, analytics or Lumen account. The code is MIT-licensed.

## Operating Context

- **A native desktop window** (Tauri 2). Windows 10/11 x64 is the supported platform (tested on Windows 11 only), with NSIS (per-user, no administrator rights) and MSI (all users) installers. Ubuntu 24.04 and macOS on Apple silicon are experimental: CI builds and tests them, but no packages are published and nobody has used Lumen on them. Installers are not code-signed.
- **The core loop:** pick an account and model in the composer, write a message (optionally with attached files or workspace folders), read the streamed reply, copy code, retry or stop, switch chats.
- **Setup:** a first-run welcome helps add a provider and set preferences; Settings → Connections and Settings → Models handle accounts and model discovery afterwards.
- **Long sessions** in light and dark themes, with chats organized in sidebar folders and projects.
- **Providers' own terms apply:** billing, rate limits and data handling are between the user and each provider. Lumen adds nothing in between.

## Capabilities and Constraints

**Providers and accounts (implemented)**

- Four API formats, one adapter each in `crates/lumen-core/src/adapters/`: OpenAI Chat Completions, OpenAI Responses, Anthropic Messages and Google Gemini.
- 17 presets: OpenAI (Chat Completions or Responses), Anthropic, Google Gemini, Mistral AI, xAI, Cerebras, OpenRouter, DeepSeek, Groq, Together AI, Fireworks AI, SiliconFlow, Ollama, LM Studio, vLLM, and Custom endpoint (any of the four formats).
- Authentication: the provider's default scheme, Bearer token, a custom header, a query parameter, or none (local servers). Custom endpoints also take secret headers, extra query parameters, a proxy and a TLS verification switch.
- Multiple named accounts per service, each enabled or disabled on its own, tested step by step, and duplicated without copying the key. Changing an account's address, proxy or TLS setting requires entering the key again.
- Model discovery from the account's own model list where the provider offers one (Fireworks AI does not; its model ids are typed by hand). Users can override any capability, and clearing an override restores the reported value.
- Anthropic: API keys only. Claude subscription sign-in is not supported.

**Chat (implemented)**

- Streaming replies rendered as sanitized Markdown, with labelled code blocks and copy buttons; copy reply, retry, stop, rename, delete, search; reading position kept when scrolling up during a reply, with a jump-to-latest control.
- Per-chat or global system instructions (presets or custom), temperature, max tokens, history limit, context-fit truncation and optional token usage per reply.
- Attachments from the paperclip or by dropping files on the window: text and code, PDF, Word, Excel, PowerPoint, PNG, JPEG, WebP and GIF, up to 25 MB per file (5 MB per image). Lumen keeps a copy and never changes the original. Images go only to models whose image input is known to be Yes; otherwise sending is refused with the reason.
- Workspace folders (read-only): Lumen searches added folders for files related to each message and sends short excerpts with paths and line numbers, within a budget based on the model's context window. It skips `.gitignore` entries, build and dependency folders, `.env` files, keys and other sensitive files, and never follows links. `LUMEN.md` and `AGENTS.md` are sent as project context.
- Projects (instructions and default folders shared by their chats) and sidebar chat folders with sorting.
- Errors are shown with the provider's message, with secrets redacted. A chat whose account or model is gone explains why and sends nothing.
- Destructive actions are confirmed in a separate confirmation window with Cancel focused.

**Experimental (implemented, off by default, Settings → Experimental)**

- **Memory:** short notes the user saves, for all chats or one project. Only notes that match a message are sent, within a token budget, and each reply lists the notes it used. Credential-like text is refused.
- **Sub-agents:** a model whose tool calling is known to be Yes may call one tool, `delegate`, which sends a self-contained task to a separate, tool-less request. Limits on count, concurrency, output, tokens, time and rounds; per-run status and usage; Stop cancels them; no fallback to another account. This is the only tool Lumen runs.
- Both may change or be removed.

**Desktop (implemented)**

- Settings center with 13 sections: General, Appearance, Shortcuts, Connections, Models, AI Behavior, Instructions & Prompts, Projects, Tools & Integrations, Experimental, Data & Storage, Privacy & Security, About Lumen.
- Light, dark and system themes; Geist or system font; reply font size and UI zoom; customizable shortcuts; close to tray and launch at sign-in.
- Export (Markdown, JSON), import, key-free backup and restore, retention clean-up, an optional in-memory network log, and delete all Lumen data.
- No automatic updates: users install newer releases over the old one, and upgrades keep chats, settings and keys.

**Architecture**

- `crates/lumen-core` (Rust, no Tauri dependency): provider adapters, HTTP and streaming with retries and redaction, settings and chat storage, credential handling, attachments, workspace search, memory and sub-agent planning.
- `src-tauri` (Rust, Tauri 2): the commands the UI calls, windows, tray, the confirmation window and installer packaging.
- `ui` (Vite): the Settings center and confirmation window in Svelte 5 and TypeScript, the chat view in plain JavaScript. TypeScript types are generated from the Rust types.
- The UI talks to Rust only through the commands and events in `docs/architecture/contract.md`. Keys are sent to Rust write-only; the UI receives only whether a key exists.
- Storage: JSON files (`settings.json`, `conversations.json`, `memory.json`) and a `files` folder in the app data folder (`%APPDATA%\app.lumen.desktop` on Windows). Keys are in Windows Credential Manager, macOS Keychain or the Linux Secret Service.

**Not implemented (do not design controls for these)**

- Editing workspace files, running commands or any tool other than `delegate`.
- A Changes panel, diff viewer, revert, or approval modes for file changes.
- An environment panel (workspace path, git branch, context usage).
- MCP servers, an agent runtime, a usage or billing overview, a SQLite chat store, automatic updates, local-model health checks.
- These are tracked in `docs/backlog.md`, with no dates.

**Terminology:** service (who serves the model, such as OpenAI), account (the user's named identity with a service, such as "Work"), connection (an account's address and authentication), model (an exact model id on one account), fact (a model capability with its source).

## Brand Commitments

- Name: Lumen. Mark: **Lintel**, an L made of two slabs with one narrow opening, plus a Geist wordmark; both monochrome. Rules and files are in `BRAND.md` and `ui/public/brand/`.
- Type: Geist and Geist Mono. Colour: black, white and neutral grey, with blue only for links, focus and selection, and red only for destructive or broken states. Visual details are in `DESIGN.md`.
- Layout: a familiar desktop chat structure (sidebar with chats and folders, a centered reading column, a composer card, and a Settings view).
- Lumen must not use any provider's name, logo or brand marks as its own, and must not suggest affiliation with any provider.

## Evidence on Hand

- Screenshots in `docs/images/` (chat view, model picker, Settings → Connections), captured against a local mock server with demo accounts. No real keys or conversations.
- Public releases 0.1.0 to 0.3.1 on GitHub with changelog (`CHANGELOG.md`) and SHA-256 checksums.
- Automated tests: Rust unit tests, UI unit tests, release-configuration tests, and Windows end-to-end tests against mock providers; CI on Windows, Ubuntu and macOS.
- No users, testimonials, usage metrics, benchmarks or third-party security audit exist. Do not invent any. No live provider call is part of the automated tests.

## Product Principles

- **Explicit over automatic.** The user chooses the account and model; Lumen never switches, rotates or falls back on its own, and every failure says why.
- **Honest about what is known and what works.** Show only controls that work, mark experimental features as experimental, show unknown values as unknown, and claim only platforms and features that have been verified.
- **Secrets and data stay with the user.** Keys stay in Rust and the OS credential store, bound to their destination; data stays local; destructive actions are confirmed in a window the chat cannot answer.
- **Reliable and quiet before feature-rich.** Progressive disclosure (search and extra controls appear only when there is enough to need them), small focused changes, and few dependencies, so one maintainer can keep it working.

## Accessibility & Inclusion

- Every control is reachable and usable from the keyboard: the model picker supports arrows, Home, End, Enter and Escape, focus returns to the message box, and confirmation dialogs focus Cancel.
- Controls have accessible names, and picker rows carry their facts for screen readers. Screen-reader use (Narrator) is on the manual release checklist and has not been verified yet.
- Light and dark themes, adjustable reply font size (12–22 px) and UI zoom (80–150%), and reduced motion respected for the streaming indicator.
