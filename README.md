# Lumen

Desktop chat app that uses your own API keys (BYOK) for OpenAI, Anthropic, Google Gemini and
OpenAI-compatible services (OpenRouter, Ollama, LM Studio and others).
Built with Tauri: a Rust core (`crates/lumen-core/`, no Tauri), the app shell (`src-tauri/`) and the UI in `ui/` (Settings and the confirmation dialog in Svelte 5 + TypeScript, built with Vite; the chat view is still plain JS).

Tested on Windows 11 only. macOS and Linux builds have not been tested; see docs/verification.md.

Needs Node.js, Rust (rustup) and, on Windows, the MSVC build tools.

```
npm install
npm start          # run in development (Vite dev server plus the app)
npm run build      # installer in target/release/bundle
```

On first launch, Settings opens on Providers & API: pick a provider, paste its API key and a model ID.
Settings is always one click away from the bottom-left of the sidebar.
Keys are kept in the OS credential store (Windows Credential Manager, macOS Keychain, Secret Service on Linux),
never in Lumen's files, and a saved key is only ever sent to the address it was saved for.
Settings and chats are `settings.json` and `conversations.json` in the app's data folder.

Tests: `cargo test --workspace` (also regenerates the TypeScript bindings), `npm run check`, `npm run test:ui`,
and the end-to-end tests in `e2e/` (see docs/verification.md).
Design notes: docs/decisions (architecture), docs/security.md, docs/contract.md, docs/database.md.

Default shortcuts: Ctrl+N new chat, Ctrl+K search chats, Ctrl+, settings, Ctrl+B toggle sidebar, Esc stops a reply.
They can be changed in Settings → Shortcuts.

Fonts: Geist and Geist Mono by Vercel (SIL Open Font License, see ui/public/fonts/OFL-Geist.txt).
Markdown: marked and DOMPurify (MIT / Apache-2.0), vendored in ui/public/vendor.
Settings icon: from Lucide (ISC license, see ui/public/icons/LICENSE-Lucide.txt).
