# Security audit and threat model

- Date: 2026-12-05
- Reviewer: the same AI agent that wrote the code. **This is not an independent audit.** An independent review is still needed before a public release.
- Scope: `src-tauri/src/*`, `tauri.conf.json`, `capabilities/default.json`, `Cargo.lock`. The UI was reviewed only for how it receives data, since it is being rewritten in phase 0.

## Assets

| Asset | Where it lives | Worst outcome if exposed |
|---|---|---|
| API keys and secret header values | OS credential store, one entry per provider (`app.lumen.desktop` / `provider:<id>`) | Billing abuse, access to the user's provider account |
| Chat history | `conversations.json` in the app data folder | Private conversations disclosed |
| Settings and provider configuration | `settings.json` | Endpoints and model names disclosed (no secrets, by design) |
| Backups and exports | Files the user saves | Same as chat history. They hold no keys. |

## Trust boundaries

```
 [Model output / provider responses]  untrusted text
            │ (HTTPS, parsed by Rust adapters)
            ▼
 [Rust core]  holds keys, talks to the network, writes files      ← trusted
            │ Tauri IPC: commands in, JSON + events out
            ▼
 [Webview UI]  renders markdown from model output                 ← partly trusted:
            │                                                       assume it can be
            ▼                                                       made to run script
 [User]
```

The design assumption is that **the webview can be compromised**. A model can return hostile markdown, and a sanitizer bug is always possible. Rust must therefore never hand a secret to the webview, and it must not let the webview send a saved key somewhere new or wipe data without the user's own confirmation.

## Attack surfaces and mitigations

| # | Surface | Threat | Mitigation | Status |
|---|---|---|---|---|
| 1 | IPC responses | Key values reach UI state | `credentials()` returns only `hasKey`, the header **names** and `needsReentry`. `Provider` stores header names only. `SecretInput` is accepted as input and never serialized back. | Implemented. Checked by code review. |
| 2 | IPC: `provider_save`, `models_fetch`, `provider_test`, `data_restore` | A compromised UI or a crafted backup points a provider at an attacker's server; the saved key would be sent there | **Keys are bound to the address they were saved for** (`net::destination`: origin of the base URL, origin of the endpoint, and the proxy). A changed address drops the saved values and requires the key to be typed again. `chat_send` refuses a key whose address no longer matches. | Implemented. Unit-tested (`saved_values_are_never_carried_to_a_new_address`, `destination_covers_base_endpoint_and_proxy`). |
| 3 | Destructive IPC: `provider_delete`, `credentials_clear`, `data_clear_history`, `data_delete_all`, `data_restore` | A compromised UI wipes data or keys | Each asks in a **native OS dialog**, which page script cannot click. Debug builds accept `LUMEN_E2E_CONFIRM=yes` for automated tests; release builds ignore it. | Implemented. Not yet exercised end to end. |
| 4 | Model output rendered as HTML | Script injection; tracking images that leak chat content (prompt-injection exfiltration) | DOMPurify sanitizes all markdown. CSP is `default-src 'self'` with no inline script. **`img-src` no longer allows `https:`**, so remote images cannot load. | CSP changed. Image-to-link handling lands with the phase 0 UI. |
| 5 | Links in model output | Navigating the app window to a remote page | Remote pages get no IPC: Tauri grants capabilities only to the app's own origin. Links open in the system browser through the opener plugin. | Tauri default. To verify in phase 0 e2e. |
| 6 | Error messages and the network log | Keys echoed back by servers, or keys in query strings | Every provider error goes through `Conn::err` → `redact()`, which removes the saved values and any `key=`, `token=`, `api_key=`, `access_token=` or `apikey=` value. The network log stores `public_url` (no query string, no user info) and fixed error words. | Implemented. Unit-tested (`invalid_key_gives_clear_redacted_error`, `redaction_removes_known_secrets_and_query_keys`, `public_url_strips_query_and_credentials`). |
| 7 | Plain-text settings | Credentials typed into the wrong field end up in `settings.json` | Validation rejects `user:password@` in the base, endpoint and proxy URLs, and rejects query parameters named like credentials (`key`, `api_key`, `token`, …), pointing to Authentication instead. | Implemented. Unit-tested. |
| 8 | Event payloads | Broadcast data leaks | `chat:delta` carries the conversation ID and reply text, sent only to the window that asked. `lumen:changed` carries only a topic and a window label. | Checked by code review |
| 9 | Command exposure | Remote content invoking commands | Only the bundled UI is loaded. The capability set covers window controls and `opener:allow-open-url`. Custom commands are reachable from app windows only. | Checked by code review |
| 10 | Local files | Other local users reading chats | Windows: the app data folder is in the user profile, which is per-user by default. Unix: the data folder is set to `0700` and files to `0600` when written. | Implemented. **The Unix part is untested** (no Unix machine here). |
| 11 | Custom endpoints (SSRF-like) | Lumen sends requests to internal hosts | Lumen has no server. Every request goes where the user configured it, and local servers (Ollama, LM Studio) are a supported use. The real risk is a crafted backup redirecting a provider, which #2 covers: the key does not follow. | Accepted, documented |
| 12 | Plain `http://` providers | Key sent unencrypted | The connection test warns when a key would travel over `http` to anything other than localhost. Not blocked, because LAN servers are a supported use. | Implemented |
| 13 | `verify_tls: false` | Man-in-the-middle | Off by default. The setting is per provider and must be labeled as dangerous in the UI. | Backend done. UI label pending. |
| 14 | Dependencies | Known vulnerabilities | `cargo audit` (0.23.0, 1,617 advisories, 509 crates): **0 vulnerabilities**. 4 "unmaintained" warnings: `chrono`, and `zbus_names`, `zvariant`, `zvariant_derive` (Linux D-Bus, pulled in by `tauri-plugin-opener`). None has a fix available. `npm audit`: 0 vulnerabilities. | Run 2026-12-05 |
| 15 | Model-requested actions | A model running commands | Lumen executes no tools. Tool calls are stored and shown, never run. | By design |

## Verification checklist (from the brief)

| Requirement | Result | How it was checked |
|---|---|---|
| API keys never enter frontend state | Holds in the backend: no command returns a key | Code review of every `#[tauri::command]` return value. The UI's `SecretInput` is write-only. |
| API keys never appear in logs | Holds: no logging framework yet, and the network log has no headers, bodies or query strings | Code review plus the `public_url` test. Re-check when `tracing` is added (phase 4 has its own test). |
| API keys never in serialized responses | Holds | Same review as row 1 |
| Not persisted in plaintext settings | Holds: settings have no key fields. URL user info and credential-named query parameters are rejected. | Types, plus validation tests |
| Errors don't leak auth headers or secrets | Holds for provider errors | Redaction tests. Errors from reqwest itself are built with `without_url()` and then redacted. |
| Credential operations isolated | Yes (phase 1). All OS-store access is in `lumen-core/src/secrets.rs` behind the `CredentialStore` trait. The address check for requests and saves lives there too, and is tested with `MemoryStore`. The app shell has no `keyring` dependency. | `cargo test --workspace`, code review |

## Remaining risks

- The webview can still **read what the user types** into the key field before it is sent. This is inherent to any UI that accepts a key.
- A compromised UI can still **send chats** with a saved key to the provider's **unchanged** address. That spends credit but does not move the key.
- **Single-author review.** It should be followed by an independent review of `net.rs`, `commands.rs` and `secrets.rs`, plus the phase 0 UI.
- macOS Keychain and Linux Secret Service behaviour is untested.

## Findings added in phase 1

| Finding | Status |
|---|---|
| Some native confirmation dialogs focus the destructive button, so Enter confirms (Delete provider, Remove keys, Replace) | Open. Found while the dialogs were exercised with computer use (Cancel and Accept, every destructive command). |
| A failed e2e run left 3 test keys in Windows Credential Manager | Fixed in the test: it now removes only the entries its own run created and fails if any remain. The 3 entries were removed. |
| No single-instance guard: two processes can write the same data files | Open, planned for phase 3 |
