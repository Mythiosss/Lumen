# Lumen

Desktop chat app that uses your own API keys (BYOK) for OpenAI, Anthropic, Google Gemini and
OpenAI-compatible services (OpenRouter, Ollama, LM Studio and others).
Built with Tauri: a Rust core (`crates/lumen-core/`, no Tauri), the app shell (`src-tauri/`) and a plain HTML/CSS/JS UI (`ui/`).

Tested on Windows 11 only. macOS and Linux builds have not been tested; see docs/verification.md.

Needs Node.js, Rust (rustup) and, on Windows, the MSVC build tools.

```
npm install
npm start          # run in development
npm run build      # installer in target/release/bundle
```

On first launch, Settings opens: pick a provider, paste its API key and a model ID.
Keys are kept in the OS credential store (Windows Credential Manager, macOS Keychain, Secret Service on Linux),
never in Lumen's files, and a saved key is only ever sent to the address it was saved for.
Settings and chats are `settings.json` and `conversations.json` in the app's data folder.

Tests: `cargo test --workspace` from the repository root, and the end-to-end test in `e2e/` (see docs/verification.md).
Design notes: docs/decisions (architecture), docs/security.md, docs/contract.md, docs/database.md.

Shortcuts: Ctrl+N new chat, Ctrl+K search chats, Ctrl+B toggle sidebar, Esc stops a reply.

Fonts: Geist and Geist Mono by Vercel (SIL Open Font License, see ui/fonts/OFL-Geist.txt).
Markdown: marked and DOMPurify (MIT / Apache-2.0), vendored in ui/vendor.
