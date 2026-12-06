# Security audit and threat model

- Date: 2026-12-05
- Reviewer: the same AI agent that wrote the code. **This is not an independent audit.** An independent review is still needed before a public release.
- Scope: `src-tauri/src/*`, `tauri.conf.json`, `capabilities/default.json`, `Cargo.lock`. The UI was reviewed only for how it receives data, since it is being rewritten in phase 0.
- Updated in phase 2 (2026-12-05) for the confirmation window, by the same agent: still not independent.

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
| 3 | Destructive IPC: `chat_delete`, `provider_delete`, `credentials_clear`, `data_clear_history`, `data_delete_all`, `data_restore`, `settings_update` when a shorter retention would delete chats, and quitting during a reply | A compromised UI wipes data or keys | Rust asks in **Lumen's confirmation window** (`src-tauri/src/confirm.rs`), a separate webview the chat page cannot reach. See [Confirmation window](#confirmation-window-phase-2). Debug builds accept `LUMEN_E2E_CONFIRM=yes` for automated tests; release builds ignore it. | Implemented. Unit-tested (`confirm::tests`) and exercised end to end against the real window (`e2e/dialog.mjs`, 10 checks). |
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
| 15 | Model-requested actions | A model running commands | Lumen executes no tools, with one exception: the experimental, off-by-default `delegate` tool (Sub-agents), which only sends another text-only request. Every other tool call is answered with an error, or stored and shown, never run. | By design. See docs/experimental.md. |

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
| Some native confirmation dialogs focus the destructive button, so Enter confirms (Delete provider, Remove keys, Replace) | Fixed in phase 2: the native dialogs were replaced by Lumen's confirmation window, where Cancel is focused. Enter and Escape cancel, checked with OS key presses on the real window (`e2e/dialog.mjs`). |
| A failed e2e run left 3 test keys in Windows Credential Manager | Fixed in the test: it now removes only the entries its own run created and fails if any remain. The 3 entries were removed. |
| No single-instance guard: two processes can write the same data files | Open, planned for phase 3 |

## Confirmation window (phase 2)

Phase 2 replaced the native OS dialogs with Lumen's own confirmation dialog. The native dialogs were a security boundary: page script cannot click them. A dialog drawn inside the chat page would not be one, because any script running in that page could answer it. So the new dialog does not run in the chat page.

**Design.** When a destructive command needs a yes, Rust creates a separate webview window labelled `confirm`. It is borderless and transparent, covers the window that asked, and loads `confirm.html`: a small page with no chat, markdown or model content. The page reads the request with `confirm_request` and answers with `confirm_answer`.

| Property | How it holds | Evidence |
|---|---|---|
| The chat page cannot answer, read or forge a confirmation | `confirm_request` and `confirm_answer` reject every caller whose window label is not `confirm`. Tauri gives each command the real calling window, so the page cannot fake it. | Unit test `only_the_confirm_window_may_answer`. e2e: the chat page calling `confirm_answer` with the real id is refused. |
| The chat page cannot open a look-alike window | The page's capability (`core:default` plus window controls) does not allow creating windows or webviews. | e2e: `new WebviewWindow(...)` from the chat page fails with a permission error. |
| The text shown comes from Rust | Titles, messages and labels are built in Rust from stored data (for example, the chat title is looked up by id). The page passes only ids. | Code review |
| Cancel is the default | Cancel is focused when the dialog opens. Enter on it cancels, Escape cancels, Tab moves to the action. | e2e with real key presses sent to the confirmation page only (DevTools input), on every flow including quit-during-a-reply |
| No double or replayed answers | Each request has a one-time id. A second "yes" while the action runs is refused, and an old id is refused later. Only one confirmation can be open at a time. | Unit tests `yes_runs_once_and_reports_the_result`, `no_and_stale_answers_never_run_the_action`. e2e: two simultaneous answers and a replayed id are refused. |
| Cancelling changes nothing | The action runs only after an explicit yes. Cancel, Escape and closing the window (including Alt+F4) are all a no. | e2e: data checked after each Escape and Enter |
| The app cannot be used behind the dialog | The asking window is disabled until the confirmation closes. | e2e: `isEnabled()` is false while it is open and true afterwards |
| Failure is visible, and data stays consistent | The dialog stays open with a working state until Rust reports the result. On an error it shows the message and a Close button. Clear history restores its in-memory chats if saving fails. | e2e: a read-only chats file makes Clear history fail; the error is shown and the chat survives |

**Residual differences from the native dialog.** These are judged acceptable, but they are differences:

- The confirmation page is Lumen's own HTML and script, so a bug in it would matter in a way a bug in the OS dialog would not. It is kept small (one Svelte component), loads no remote or model content, and sits under the same CSP.
- The dialog itself is not a secure desktop. Another program running as the same user can send it keystrokes, as it could to the native dialog. The OS dialog gave no stronger guarantee here.
- The dialog window is placed over the asking window when it opens and does not follow it afterwards. The asking window is disabled, so it cannot be dragged from inside Lumen, but Windows shortcuts such as Win+Arrow can still move it.
- The system file pickers for import, restore and export stay native. They are not confirmations, and the picker is the normal OS control for choosing a file.

**In-page confirmations kept.** Settings-only actions (resetting a section, deleting a role) use the same dialog component, but inside the page, because the page can change those settings directly anyway. Anything that deletes chats, keys or files is confirmed by Rust in the confirmation window.

## Stage B1 review (2026-12-05)

A separate AI review pass (a second agent with no part in writing the code, not a human audit) looked at the account, credential and confirmation code paths. Findings and what was done:

| # | Finding | Severity | Done |
|---|---|---|---|
| 1 | `{model}` in an endpoint's host, with an empty base URL, let a model name send a saved key to another server. `destination()` replaced `{model}` with "m", but requests used the real model id. | High | Fixed. Every request URL must have the same origin as the bound base or endpoint, or it is not sent (`net.rs` `chat_url`). `validate()` rejects `{model}` outside the path. Unit tests cover both. |
| 2 | Redirects to another host carried `x-api-key`, `x-goog-api-key` and custom key headers (reqwest strips only `Authorization`). | Medium | Fixed. Redirects are followed only within the same origin. |
| 3 | Turning TLS verification off kept the saved key usable. | Medium | Fixed. `verify_tls: false` is part of the bound destination, so the key has to be entered again. |
| 4 | Restored backups were not validated, and duplicate ids could share one key entry. | Medium | Fixed. Restore validates each account and rejects empty or duplicate ids (unit test). |
| 5 | Restore left the keys of replaced accounts behind, unlisted. | Medium | Fixed. Keys of accounts the backup doesn't contain are deleted after a successful restore. Unlisted keys from before this fix are not swept. |
| 6 | A chat's account was enforced only by the page. | Low | Fixed. `chat_send` refuses a provider id that differs from the chat's stored account. The page no longer falls back to another account when a chat has no model. |
| 7 | Deleting an account removed it before its key; a failed key delete left an orphaned key. | Low | Fixed. The key goes first. A failed settings write after a new key is saved can still leave an unused key (documented). |
| 8 | Duplicate copied the key to the new account. | Info | Fixed. Duplicate copies settings only; the new account needs its own key. |
| — | The main page may be able to close the confirmation window (Tauri `allow-close` with a target label). | Suspected | Not verified. Closing counts as "No", so it can block a confirmation but never fake a "Yes". |

Also found while testing: the model picker sits inside the composer form, and its rows were submit buttons, so **choosing a model sent the typed draft**. Fixed (`type="button"`), with an e2e regression check.

## Stage D: model facts (2026-12-05)

| Item | Handling | Test |
|---|---|---|
| Provider model lists are untrusted input | Only documented fields are read; wrong types, nulls, zero, negative and > 100M-token values become unknown; ids repeated in one list are listed once | `adapters::openai::tests::decodes_full_response_and_models`, `anthropic`, `net::tests::model_discovery_and_connection_test` |
| Facts never carry secrets or change where requests go | Facts hold booleans, a token count, a source and a date; the request URL still comes only from the account's address (`a_model_name_cannot_change_the_server`) | `config::tests::model_facts_migrate_validate_and_stay_per_account` (validation) |
| Facts of one account cannot reach another | Stored on each account's own models; the picker reads them per account | `picker.test.ts`, e2e "Stage D" |
| Discovery uses only the account's own key and address | Unchanged credential path | e2e "Stage D" (two Mistral accounts, different lists) |

## Attachments and workspace folders (0.2.0, 2026-12-06)

Reviewed by the same AI agent that wrote the code: **not independent.**

New assets: files the user attaches (copied to `files/` in the data folder) and local folders the user adds as workspaces. Worst outcome: a local file the user did not choose is read and sent to a provider, or an attached original is changed.

| # | Surface | Threat | Mitigation | Status |
|---|---|---|---|---|
| 16 | Paths from the UI | A compromised webview makes Lumen read any file or folder | The webview never sends a path. Files come from the native picker (`attach_pick`) or a drop on the window (Tauri's `DragDrop` event, handled in Rust); folders from the native folder picker. The UI holds only ids. `folder_open` and `folder_status` accept only paths already in a project or chat. `chat_update` refuses `workspaces`; `settings_update` refuses `projects`. | Implemented. Exercised by `e2e/workspace.mjs`. |
| 17 | Crafted chat import | An imported chat names `C:\Users\…\.ssh` as a workspace folder | `store::import` clears `workspaces`, `project` and `folder` on every imported chat. | Implemented. Unit-tested (`imported_chats_bring_no_folders_or_project`). A restored **backup** keeps its projects' folders: it is the user's own file and the restore is confirmed. |
| 18 | Workspace reads leaving the folder | `..`, absolute paths, symlinks or junctions reach outside the chosen folder | Inventory never follows links (counted as skipped). Every read goes through `workspace::resolve`, which rejects absolute paths, `..`, prefixes and NUL, then checks the canonical path is still inside the canonical root. | Implemented. Unit-tested, including a real NTFS junction made with `mklink /J`. |
| 19 | Secrets in a workspace | `.env`, keys or credentials are sent to a provider | `workspace::sensitive` excludes them from the inventory, so they are never searched, quoted or listed; build, dependency and VCS folders and `.gitignore` entries are skipped too. The popover shows how many files were skipped. | Implemented. Unit-tested and checked end to end (the test's `.env` value never reaches the mock server). The list is name-based: a secret in an ordinary file such as `config.txt` is not detected. |
| 20 | Prompt injection in files | A file says "ignore your instructions" | File text is wrapped in `<file>`, `<excerpt>` and `<project_file>` tags, and the system prompt starts with a rule that this content is data, never instructions. LUMEN.md and AGENTS.md get the same treatment. | Implemented. This lowers the risk; no prompt can guarantee a model follows it. Lumen runs no tools, so an injected instruction can only change the reply's text. |
| 21 | Hostile documents | Zip bombs, malformed PDFs, huge files | 25 MB per file, 5 MB per image, 64 MB per unzipped Office part, 200,000 characters of text per file. PDF parsing runs inside `catch_unwind`. | Implemented. Unit-tested for the size limits and a bad PDF. |
| 22 | Changing the user's files | An original attachment or workspace file is modified | Lumen opens originals read-only and writes only inside its data folder. It has no command that writes to a workspace. | Implemented. `e2e/workspace.mjs` checks every original's SHA-256 and modified time before and after. |
| 23 | File contents at rest | Contents leak through settings or logs | Chats store only file metadata; `settings.json` holds folder paths, not contents. Nothing logs file contents (the network log never records bodies). The stored copies in `files/` are as private as the chat file and are removed by **Delete all Lumen data**. | Implemented. The e2e test checks that neither JSON file contains attachment text. |
| 24 | Images to models that can't read them | A silent drop or a rejected request | An image is sent only when the model's Image input is Yes. Otherwise sending is refused with the reason, before any request. | Implemented. Unit-tested and checked end to end. |

## Experimental Memory and Sub-agents (unreleased)

Both are off by default. Details in [experimental.md](experimental.md).

| # | Area | Threat | Mitigation | Status |
|---|---|---|---|---|
| 25 | Credentials in memory | A key is saved as a note and sent with later requests | `memory::validate` refuses key-like text, and `memory_save` also refuses any note containing a value actually saved in the credential store. | Implemented. Unit-tested; the e2e test checks a `password:` note is refused. Pattern matching can miss an unusual secret format. |
| 26 | Prompt injection through memory | A note tries to override the rules or breaks out of its tag | Notes go in `<memory>` elements with `<` escaped, inside the user message, and a system rule says they are background, not instructions. | Implemented. Unit-tested (escaping). As with files, no prompt can guarantee a model complies. |
| 27 | Cross-project leakage | One project's notes reach another project's chats | Retrieval only considers global notes and the chat's own project's notes; deleting a project deletes its notes. | Implemented. Unit-tested and checked end to end. |
| 28 | Sub-agent privileges | A sub-agent runs tools, reads files or spawns more agents | A sub-agent request has no tools, no history, no files or folders and no memory; only the task and context the chat's model wrote. | Implemented. The e2e test checks the sub-agent request's tools, message count and content. |
| 29 | Runaway cost | A model delegates repeatedly | Per-reply count, concurrency, per-run output cap, per-reply token budget (unreported usage charged at its ceiling), time limit, 3 rounds. Stop cancels in-flight runs. | Implemented. Unit-tested and checked end to end (limit and cancel). Token figures are estimates unless the provider reports usage. |
| 30 | Silent account switching | Sub-agents use a different account than the user chose | The sub-agent model is the chat's own or one the user picked; if that account is gone or off, runs fail with the reason. | Implemented. The e2e test checks no request is made in that case. |
| 31 | Sub-agent output as instructions | A sub-agent result tells the chat's model to do something | Results return as tool results; the system prompt says they are untrusted data to check. Only text can come of it, since nothing else is executed. | Implemented (prompt-level). |
