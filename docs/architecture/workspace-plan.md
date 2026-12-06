# Unified workspace: audit, plan and screen specification (Stage A)

- Date: 2026-12-05
- Original status: proposal for owner review, written before any code changed.

> **Historical document.** This is the 2026-12-05 plan for connections, accounts and the model picker, followed by reports of the stages as they were built that day. It is kept for its reasoning and is not updated. For how Lumen works now, read the [README](../../README.md), [integrations.md](../integrations.md), [workspace.md](../workspace.md), [experimental.md](../experimental.md) and [contract.md](contract.md). Open work is tracked only in [backlog.md](../backlog.md).
>
> **Status of the stages in section 3 (checked 2026-12-06):**
>
> | Stage | Status |
> |---|---|
> | B1 service and account label, B2 account-aware picker | Built (see "Stage B1 as built" and "Stage B2 as built" below) |
> | E new presets | Built as "Stage C" below: Mistral AI, xAI, Cerebras |
> | C model facts and their sources | Built, smaller than planned, as "Stage D" below |
> | D Connections center (section 5) | Not built as specified. Settings → Connections and Settings → Models come from B1 and Stage D |
> | F local-model health, G MCP, H agent runtime with file and terminal tools, I usage overview, J security audit | Not built. Listed in [backlog.md](../backlog.md) |
>
> Built later and not planned here: attachments, workspace folders, projects and chat folders (0.2.0); experimental Memory and Sub-agents, whose `delegate` tool is the only tool Lumen runs (0.3.0). Statements below such as "Lumen executes no tools" or "Lumen sends no images" were true on 2026-12-05.

- Companion documents:
  - `docs/integrations.md`: the integration catalog.
  - `docs/architecture/agent-runtime-feasibility.md`: the Claude subscription question, which stays blocked.

## 1. What exists today (audit)

| Area | Today | Where |
|---|---|---|
| Provider record | `Provider` = one endpoint + one auth scheme + one credential + a model list. It is already a **connection that belongs to one account**. Keys live in the OS credential store under the record's id and are bound to the address they were saved for. | `lumen-core/src/config.rs`, `secrets.rs`, `net.rs` |
| Multiple accounts per service | **Already possible**: adding the OpenAI preset twice makes two records with separate ids and keys. Nothing groups them, though: there is no field saying both are "OpenAI", so the UI cannot show "OpenAI · 2 accounts". | `presets.rs` (13 presets plus Custom), `commands.rs::provider_save` |
| Protocols | 4 adapters: OpenAI Chat, OpenAI Responses, Anthropic, Gemini. One shared HTTP transport handles auth, retries, redaction and logging. | `adapters/`, `net.rs` |
| Capabilities | `Caps` per model (text, vision, tools, structured, reasoning, audio, file). They are set by hand or by preset defaults, and nothing records where a value came from. `Supports` per protocol says which sampling parameters are sent. | `config.rs`, `adapters/mod.rs` |
| Model discovery | `models_fetch` returns `ModelInfo { id, name, context }`. Nothing is cached, there is no sync time, and no capabilities or publisher come back. | `commands.rs`, `adapters/mod.rs` |
| Per-chat model | Each conversation stores `provider` + `model`. Recents and a default exist. | `store.rs`, `config.rs::ModelRef` |
| Composer selector | One flat popover listing **every model of every enabled provider**, labelled with the provider name. There is no search and no grouping, so it breaks down past about 20 entries. | `ui/src/chat/renderer.js::renderModels` |
| Settings | 11 sections, including "Providers & API", "Models" and "Tools & Integrations". Tools only explains that Lumen runs no tools. | `ui/src/settings/` |
| Usage | Token usage per reply is stored on each message when the provider reports it. No account-level view exists. | `chat.rs::Usage` |
| Storage | `settings.json` and `conversations.json`. ADR 0001 plans SQLite for conversations; **not done yet**. | `store.rs` |
| Tools and agents | **None.** Lumen executes no tools and starts no processes (security.md row 15). | |
| Concurrent work | A separate session is applying the Lintel brand right now (`ui/index.html`, `style.css`, `renderer.js`, `About.svelte`, icons, `BRAND.md`). It is uncommitted and in this same folder. No code stage below may start until that work is committed or set aside. | `git status` |

### Reusable as is

The adapters, the transport, credential binding, redaction, the confirmation window, the provider editor and validation, per-chat model memory and the e2e mock server.

### Real limitations

1. No service grouping.
2. The composer picker does not scale.
3. Capabilities are not traceable to a source.
4. Discovery results are not cached.
5. OpenAI Chat and OpenAI Responses are separate presets, so one account needs two records and two keys.
6. No tool or process layer exists (MCP and the agent runtime are new ground, not extensions).

## 2. Concepts and how they map to code

| Concept | Meaning | In code (proposed) |
|---|---|---|
| **Service** (the brief's "Provider") | Who serves the inference: OpenAI, OpenRouter, Ollama. | A static catalog built from today's presets: id, name, kind (`cloud`, `gateway`, `local`), auth methods, docs link. Not stored per user. |
| **Account** | The user's identity and billing with a service: "Work". | The user-facing part of the existing record: `label`, credential, `verified_at`, `status`. |
| **Connection** | Endpoint and auth configuration that requests go through. | The rest of the existing record: protocol, base URL, endpoint, auth, headers, proxy, TLS. |
| **Model** | A model reachable through a connection. | `ModelCfg` plus a new `publisher` (from the model id or the gateway's metadata, never guessed) and capability sources. Identity is `(connection id, model id)`, so the same model on two accounts is two entries under two accounts, not two services. |
| **Tool integration** | Something an agent can call: an MCP server, a built-in tool. | A new `ToolServer` record (Stage G). Never mixed into providers. |
| **Agent runtime** | Plans, calls tools, asks permission, keeps sessions. | New module (Stage H). |

**Decision: keep Account and Connection in one stored record for now, typed as two parts.** Today every account reaches exactly one address, and the key is bound to that address for security. Splitting them now would mean either weakening that binding or adding a destination list, with no user benefit yet.
- The split becomes necessary when one credential must serve several endpoints, for example Azure resources or Bedrock regions. The schema is versioned, so that migration stays cheap.
- The concepts stay distinct in the UI and docs: the account is what the user names, the connection is what they rarely touch.
- **Trade-off:** one OpenAI account used by both the Chat and Responses protocols is handled by making the protocol a field of the record (Stage B), not by a second record.

## 3. Stages, smallest useful slices first

Each stage: implement, test, review, update docs, run the full regression, and commit only after the owner reviews.

| Stage | Slice | Depends on | Main risk |
|---|---|---|---|
| **B1** | Add `service` (preset id, or `custom`) and `label` to the record. Settings migration: match existing records to presets by base URL, otherwise `custom`. "OpenAI Chat vs Responses" becomes one OpenAI service with a protocol choice. Add `verified_at` and `status` (set by Test connection and by real request failures, never by guessing). | Lintel work committed | Migrating existing users' settings. Covered by schema tests with old files. |
| **B2** | **Composer selector**: search, grouping by service then account, recents, keyboard navigation and a compact label `Model · Account`. Per-chat memory exists already. Never switches silently: a chat whose account is gone shows why and asks. | B1 | The plain-JS chat view; build the popover as a Svelte component mounted in the page, like the confirmation dialog. |
| **C** | Capability registry: each capability records `source` (`protocol`, `discovered`, `declared by user`, `verified by test`). The UI shows a feature only when protocol and model both allow it. Discovery caches results with a sync time in `settings.json` (small), refreshes on demand, and keeps capabilities the provider's model list reports (OpenRouter `supported_parameters`, Gemini methods). | B1 | Over-claiming. A rule enforced in tests: unknown means hidden, not on. |
| **D** | Connections center UI (section 5): replaces "Providers & API" and "Models", and moves the tool note under it. | B, C | Scope creep in the UI. Stick to the screen spec. |
| **E** | New presets from the catalog after each is checked against official docs: Mistral, xAI, Cerebras, NVIDIA, Hugging Face router, Cohere (compatibility), Azure OpenAI (api-key). Each gets a mock e2e test. | B1 | The "(verify)" items in the catalog. |
| **F** | Local models: llama.cpp preset; a "server not running" health state for local connections, with a clear message and no retries against a dead port. | B1 | — |
| **G** | MCP. Needs its own ADR first, because Lumen goes from "runs no tools" to "starts processes and calls remote tools". Local stdio and remote Streamable HTTP; OAuth 2.1 + PKCE for remote servers; servers untrusted until approved; per-tool permission; no token forwarding between servers. | H's permission model (designed together) | The largest security change in the project. |
| **H** | Agent runtime: file and terminal tools with per-call approval in the confirmation window, cancellation, sessions in SQLite (do ADR 0001's SQLite migration here), and verification steps (run the test, read the file back) before claiming success. | C, G | Size. Build read-only tools first, then writes, then commands. |
| **I** | Usage overview: only provider-reported numbers (OpenRouter `/key`, DeepSeek balance, rate-limit headers last seen) plus "counted by Lumen" token totals from stored replies, each labelled with its source and time. | B1 | Presenting estimates as billing. Every number carries its source. |
| **J** | Security audit (still self-review, labelled as such) and a Windows verification pass. | all | — |

**Main sidebar:** Chat and Settings stay. "Projects", "Agents" and "Activity" appear only when the stage that makes them real ships (H). No empty navigation.

## 4. Rules every stage keeps

- A request uses only the connection the chat has. A failure is reported; it never falls back to another account or service. Any future fallback is an explicit, visible per-chat policy, off by default.
- No automatic account rotation for rate limits or quotas, ever.
- Keys stay in Rust and the OS credential store, bound to their address. Nothing new crosses to TypeScript.
- Capability unknown means hidden. A model id from a gateway keeps its publisher; Lumen never invents metadata.
- Anthropic: API keys only. Claude subscription sign-in is not built without Anthropic's written authorization.

## 5. Screen specification

Layout tokens, type and colours are today's (Geist, monochrome, the existing `s-row` and `s-group` patterns). Lists use rows, not card grids, so 20+ accounts stay scannable.

### 5.1 Connections overview (Settings → Connections)

```
┌ Settings ────────────────────────────────────────────────────────────────┐
│ General          │ Connections                                  [+ Add] │
│ Appearance       │ [ Search services, accounts, models…            ]    │
│ Shortcuts        │ All · Connected · Needs attention · Local · Cloud    │
│ Connections   ●  │                                                       │
│ AI Behavior      │ AI services                                           │
│ Instructions     │  OpenAI           3 accounts · default Work   41 models  › │
│ Data & Storage   │  OpenRouter       2 accounts · 1 needs attention  312   › │
│ Privacy          │  Google Gemini    2 accounts                  18 models  › │
│ About Lumen      │  Anthropic        1 account                    9 models  › │
│                  │ Local models                                          │
│                  │  Ollama           not running                        › │
│                  │ Tools                                                 │
│                  │  No tool servers yet. Coming with agents.             │
│                  │ Custom                                                │
│                  │  Lab vLLM         connected                   4 models  › │
└──────────────────┴───────────────────────────────────────────────────────┘
```

- **One row per service.** Each row shows the account count, the default account, attention state and a model count. Group headings appear only when they have rows.
- **Filters** are one line of text chips, not a panel.
- **Search matches** service, account label, model id or alias, and status words ("expired", "local"). Results become a flat list of matching rows with a breadcrumb (`OpenAI › Work › gpt-…`), so typing "work" finds every account named Work at once.
- **Needs attention** covers: a key is missing, the last test failed, a request was rejected with 401/403, or a local server is down. It is shown as text plus the existing warning dot, never colour alone.

### 5.2 Service detail

```
‹ Connections   OpenAI                                          [+ Add account]
  Accounts
   Work         default · connected · checked 2 h ago      41 models   ›
   Personal     connected · checked yesterday              39 models   ›
   Dev          needs attention: key rejected (401)                    ›
  About OpenAI: API key accounts. Usage data needs an admin key (not requested). Docs ↗
```

### 5.3 Account detail

```
‹ OpenAI   Work                                    [Test connection] [⋯]
  Status        Connected · last checked 14:02 · key saved (never shown)
  Sign-in       API key
  Default       ✓ Default account for OpenAI
  Models        41 · synced 14:02 [Refresh]   [ Search models…  ]
                gpt-…   Text · Tools · Vision · Reasoning (from model list)
                …
  Usage         Rate limit (last response): 9,900 / 10,000 requests per min
                Tokens counted by Lumen this month: 1.2 M (counted locally, not billing)
  ▸ Connection details (endpoint, protocol, proxy, TLS, headers)   ← collapsed
  ⋯ menu: Rename · Replace key · Set as default · Disconnect · Remove…
```

- **Disconnect** removes the key and keeps the account and its chats.
- **Remove** asks in the confirmation window, which lists the number of chats that use it. The chats are kept and show "account removed".

### 5.4 Add a connection

1. **Choose a service.** A search field over the catalog, grouped Cloud / Gateways / Local / Custom. Each entry has one line on what it is and how it signs in.
2. **Account.** Label (prefilled "Personal", "Work" or the service name), then the key field (write-only). Local services skip the key and show the default address with a "Check" button.
3. **Check.** Runs Test connection: address, auth, model list. On success it lists the models found and pre-selects the service's default; on failure it shows the step that failed and how to fix it. Saving is allowed after a failed check, but the account shows "needs attention".

Advanced fields (endpoint, auth scheme, headers, proxy) stay behind "Connection details", as the provider editor does today.

### 5.5 Composer selector

```
[ gpt-… · Work ▾ ]                   ← compact; tooltip shows "OpenAI · Work · gpt-…"
┌──────────────────────────────────────┐
│ [ Search models and accounts…      ] │
│ This chat   gpt-… · OpenAI Work   ✓  │
│ Recent      claude-… · Anthropic      │
│             llama3 · Ollama           │
│ OpenAI › Work (default)          ▾   │
│   gpt-…  gpt-…  (top 5) · Show all 41│
│ OpenAI › Personal                ▸   │
│ OpenRouter › Main                ▸   │
│ Manage connections…                  │
└──────────────────────────────────────┘
```

- Only the default account of each service is expanded; the others are collapsed.
- Typing filters across everything, with the best matches first.
- Arrow keys and Enter work; Esc closes.
- With many chats the menu height is capped and the list scrolls inside it.
- A chat whose account is removed or failing keeps its label with the reason, and sending asks the user to pick. It never picks for them.

### 5.6 Tool integrations (Stage G)

```
‹ Connections   Tools                                          [+ Add server]
  filesystem (local)    approved · 6 tools · 2 allowed always        ›
  github (remote)       sign-in needed                               ›
  Server detail: command or URL · trust: Not trusted / Approved · each tool: Ask every time / Allow / Block
```

New servers start as "Not trusted": no tool runs until the user approves the server and each tool's permission.

## 6. Review with 20 accounts

Fixture: 6 services and 20 accounts (OpenAI ×5 including two named "Work", OpenRouter ×4, Gemini ×3, Anthropic ×2, Groq ×2, Ollama ×1, Custom ×3), about 420 models.

| Task | Path | Steps |
|---|---|---|
| Find the "School" Gemini account | Connections → type "school" | 1 typed word, 1 click |
| Tell the two "Work" OpenAI accounts apart | Labels need not be unique (B1 decision): the user names accounts freely. Accounts are told apart by their position, their status and, later, the key's last-check time. Lumen never adds a suffix on its own. | — |
| See everything broken | Filter "Needs attention" | 1 click |
| Switch a chat to OpenRouter Experimental | Composer → type "exp" → Enter | 3 keystrokes |
| Model from a non-default account | Composer → search the model name → results show every account that has it, labelled by account | 1 search |

What keeps this manageable: one row per service at the top level, accounts behind a click, models behind search, and no account or service in the main sidebar.

### Tests this requires (Stage B–D)

- A 20-account fixture with mock servers per account, checking that each request reaches only its own mock with its own key.
- Duplicate labels.
- Expired or revoked key (the mock returns 401/403): the account shows "needs attention" and the chat says why.
- A provider that is down.
- A missing model.
- A local server that is off.
- Search and filter results.
- Per-chat persistence across restart.
- Credential deletion.
- Rendering speed with 420 models: the picker opens in under 100 ms (measured in e2e).

## 7. Risks

1. **Concurrent edits.** The Lintel session edits the same UI files in the same folder. Code starts after it is committed.
2. **Settings migration.** Users' existing provider records must map cleanly. Unknown records become `custom` and lose nothing.
3. **Security model shift at Stage G/H.** Running tools is the biggest change since launch. It needs an ADR, a threat model and the confirmation window for every new class of action.
4. **Catalog facts.** Several provider details are unverified ("(verify)" in the catalog); each is checked against official docs when its preset is built.
5. **Scope.** The brief spans months of work. The stage order above delivers visible value (B2's picker) early and defers the high-risk parts (G, H) until the foundations are tested.

## Stage B1 as built (2026-12-05)

- `Provider` gained `service` (a preset id, both OpenAI presets mapped to `openai`, or `custom`) and `label` (the account name, at most 60 characters, not unique). The settings schema version is now 2.
- Migration: `config::fill_accounts`, run on every load from `Settings::normalize`. It fills only empty fields. The service comes from matching the base URL to a preset, else `custom`. The label is "Main" for a service's first account and "Account N" after that. Ids, and with them the credential-store entries, never change. It is idempotent, and unit tests cover it.
- Custom services are grouped by name; preset services by id.
- Settings → Connections (renamed from "Providers & API") lists services; a service with several accounts opens to show them. Search appears above 6 accounts. "Add <service> account" copies the connection settings, not the key or the label.
- The composer's model menu shows "Service · Account". The model button names the account when a service has more than one.
- Not in B1: the composer picker redesign (B2), `verified_at`/status, capability provenance, publisher.

## Stage B1 closeout (2026-12-05)

- **Confirmation-window test.** It failed at random steps because it sent OS-level SendKeys to whatever window was in front. Keys now go only to the confirmation page over DevTools, after checking it shows the expected dialog. The native file picker can't be driven without foreground keyboard input, so debug builds take `LUMEN_E2E_PICK`, and the real picker is a manual release check (docs/development/verification.md). Result: 11/11 checks in each of 5 consecutive runs. The protocol rules (duplicate, stale and wrong-window answers) have their own unit tests in `confirm.rs`.
- **Downgrade.** Tested with the real pre-B1 build. It copies the schema 2 file to `settings.backup-v2.json`, warns, and saves schema 1 without `service` and `label`. Ids and keys survive, but names were silently replaced by defaults. Now, when Lumen loads a schema 1 file and such a copy exists, it takes the names back by account id and says so. It also keeps `settings.backup-v1.json` before upgrading a schema 1 file. Re-tested with the old build, plus a unit test. Accounts added while running the old version get default names.
- **Security review.** A separate AI review pass found 8 issues (1 high). All are fixed and listed in docs/security.md.

## Stage B2 as built (2026-12-05): the account-aware model picker

- **Data:** `ui/src/lib/picker.ts`, pure functions with unit tests. An entry is one account plus one exact model id, so a model listed by two accounts is two entries. Display uses the alias; requests always use the id.
- **Structure:** service headings in name order. Account headings appear only when a service has more than one account. Then the models. A "Recent" section (up to 3 actual sends, from `settings.recent`, same account and model only) and the search box appear once there are 9 or more entries. A small setup sees a plain list.
- **Search:** case-insensitive substring match on model name, model id, service and account name. Every word must match ("gpt work"). Typing on a row moves to the search box.
- **Keyboard:** opening focuses the search box (or the selected row). Arrow keys, Home and End move between rows, Enter chooses, Esc closes. Focus returns to the message box.
- **Selection is explicit:** a chat changes account or model only through the picker (`chat_update`). `chat_send` refuses a provider that differs from the chat's account. A chat whose model is no longer in its account's list shows it under "This chat" instead of swapping it. A chat whose account was removed shows "Choose a model", with no request sent.
- **Visibility:** the composer button shows the model and, when the service has several accounts, the account ("gpt-5 · Work"). The account keeps up to 130 px when the model name is truncated. The full text is in the tooltip and the accessible name.
- **Problems are shown, not hidden:** a turned-on account with no key, or one whose key must be entered again, lists its models with that note.
- **Catalog and caching:** the picker reads only each account's saved model list. Opening it makes no network request. Discovery stays manual in Settings → Models ("Find available models"), which keeps the saved list if a refresh fails. There is **no cached full catalog and no last-sync time yet**, because there is nothing to cache besides the saved list. Deferred to Stage C, together with capability provenance.
- **Favorites:** deferred. With search and Recent, 50 accounts and 250 entries were found in a few keystrokes in testing. Favorites would add a control on every row.
- **Measured** (debug build, WebView2, DevTools): opening takes 6–27 ms for 5 to 250 entries; search renders in 2–13 ms, 66–78 ms at 640×480 with 1.5× DPI and 250 entries. No duplicate rows. No virtualization needed.

### Remaining limits
- The full catalog is not cached and the last sync time is not recorded (see above).
- The picker is plain DOM in `renderer.js`, like the rest of the chat page. Moving the chat page to Svelte is a separate decision.
- Account headings repeat for every service with several accounts. With 50 accounts the list is long without search, but search handles it.

### Next stage
Stage C: capability provenance and a per-account model catalog with last-checked time and refresh, then the composer can show only what the selected model and account actually support.

## Stage C as built (2026-12-05): provider ecosystem

The owner's Stage C brief is the provider ecosystem, which is row **E** of the table in section 3 (row C there, capability provenance, was not part of it). B1/B2 **manual acceptance is still outstanding**; Stage C changed none of their code. The pre-release checklist in `docs/development/verification.md` still applies.

### What the audit found
The architecture already separates what the brief asks for: service (`Provider.service`), account (`Provider.id` + `label`), protocol (`Protocol` + one adapter each), endpoint (`base_url`/`endpoint`), auth (`AuthKind`), exact model ids, and credentials bound to account + destination (+ TLS setting). Every candidate that is worth adding now speaks a protocol Lumen already implements, so **no architecture change was needed**: no new protocol, adapter, auth kind or dependency.

### Prioritization
Scored on user value, distinct models, doc quality, fit with existing protocols, security and upkeep. Full facts and sources: `docs/integrations.md`.

| Candidate | Decision | Why |
|---|---|---|
| Mistral AI | **Implement now** (done) | Own model family; documented Bearer + chat + model list with context length. |
| xAI | **Implement now** (done) | Own model family (Grok); Responses API, which Lumen already speaks; Chat Completions is deprecated by xAI. |
| Cerebras | **Implement now** (done) | Distinct (very fast inference), clean OpenAI-compatible docs, one preset. |
| Fireworks AI | Keep, marked **partial** | Chat works; no OpenAI-style model list is documented, so ids are typed by hand (the preset says so). |
| Cohere | Later | Works as Custom today; the compatibility API has no model list, so a preset would not add discovery. |
| Azure OpenAI / Foundry | Later | Works as Custom (`api-key` header, deployment name as model). A preset needs a per-resource base and an unconfirmed deployment list. |
| Perplexity | Research further | Sonar Chat Completions ended 2026-09-27; the Orchestrator is another gateway like OpenRouter; the Agent API is a different format. |
| AWS Bedrock | Research further | API keys are short-lived or "for exploration only"; real support means SigV4 and AWS profiles. |
| Google Vertex AI | Defer | Needs ADC/OAuth; Gemini API keys already cover individual users. |
| NVIDIA NIM, Hugging Face router | Later | Usable as Custom; little beyond OpenRouter. |
| OpenAI, Anthropic, Gemini, DeepSeek, Groq, Together, OpenRouter, SiliconFlow | Unchanged | Re-checked where docs were read; Together's docs moved to `api.together.ai` (preset left as is until `.xyz` is confirmed retired). |

### Changes
- `presets.rs`: Mistral AI (OpenAI Chat, `https://api.mistral.ai/v1`), xAI (Responses, `https://api.x.ai/v1`), Cerebras (OpenAI Chat, `https://api.cerebras.ai/v1`); Fireworks' description says model ids are typed by hand. No model ids are bundled for the new services: they come from each account's own model list.
- `adapters/openai.rs`: model discovery also reads Mistral's `max_context_length` (OpenRouter/xAI `context_length` and Groq/DeepSeek `context_window` were already read). A missing value stays unknown.
- UI: none. "Add a connection" lists the new services from the backend presets, and the B2 picker shows them without changes (checked by e2e).

### Capabilities and usage
- Capability provenance (section 3, row C) was **not** built. Today the context length from a provider's list is provider-reported; feature switches on a model are user-configured; anything else is unknown and not shown as available. A registry with per-capability sources stays a separate stage.
- No usage display was built. Trustworthy sources per provider are listed in `docs/integrations.md` (OpenRouter `/key`, DeepSeek balance, Groq rate-limit headers); everything else is unavailable, not zero. Row I in section 3 still applies.

### Security
- New presets use the existing credential path: one OS credential per account, bound to its destination (base/endpoint, proxy, TLS setting); same-origin redirects only; a model id cannot change the server. Unchanged and still tested.
- New test `new_presets_route_each_account_to_its_own_server_and_key`: two accounts of each new preset on separate mock addresses; each streamed request reaches only its own address with its own key and the exact model id.
- e2e step "Stage C presets": two Mistral accounts and one xAI account added through the UI, chats routed by the explicit pick, Mistral discovery read through the app, no key crossing accounts, no key in page, settings or log.

### Remaining limits
- No live call was made to any provider (no real keys in tests by rule). Provider-specific 400s for parameters the user sets by hand (for example `frequency_penalty` on DeepSeek or Groq) surface as the provider's own error message.
- Cerebras' model list has no context length; Fireworks has no OpenAI-style model list; Mistral's error body is undocumented (Lumen's generic `error.message`/`message`/`detail` reading covers the common shapes).

### Next stage
Finish B1/B2 manual acceptance and commit. Then either capability provenance (section 3, row C), which makes model features truthful per account, or local-model health (row F); both are smaller and more useful than more presets.

## Stage D as built (2026-12-05): model facts and their sources

Row C of section 3 ("capability registry"), kept smaller than first sketched: no separate registry, no cache, no sync time. B1/B2/C manual acceptance is still outstanding.

### Design
- **Where facts live:** on each saved model of each account (`Provider.models[].facts` and `.own`), in `settings.json`. That is already per account, so the same model id on two accounts never shares facts, and nothing new needs persisting or invalidating. No global model catalog exists.
- **What a fact is:** `Fact { value, source, checked? }` for tool calling, image input, structured output (JSON schema) and streaming; `Tokens { value, source, checked? }` for context. A missing fact is unknown. Sources: `provider` (this account's model list), `docs` (bundled from official docs), `user`, `unrecorded` (context saved before Stage D).
- **User values** are stored apart (`own`), so they never overwrite what the provider reported; clearing one shows the reported value again. The backend rejects a `user` source in `facts`, any other source in `own`, a context outside 1..100,000,000, and a malformed date.
- **Discovery:** each adapter maps only the fields its service documents (`adapters/openai.rs` `listed_facts`, `anthropic.rs`, `gemini.rs`); see `docs/integrations.md`, "Model facts". "Find available models" (the existing action) now also refreshes the facts of models already added, stamped with the day; docs facts stay where the list says nothing.
- **Old data:** the pre-Stage D `caps` switches are dropped. They were never shown or used, and `false` meant "not set", not "no". A saved `context` becomes an `unrecorded` fact. `context` is still written as a mirror so an older Lumen keeps the value.
- **Removed:** `Caps` (and its binding), replaced by `Facts`.

### UI
- **Picker rows** add at most two hints, only when known: "128K context", "images". A details line under the list shows every fact of the focused or hovered model, the unknown ones by name, and the sources. Rows carry the same text as `aria-description` for screen readers. No network request on open (e2e-checked).
- **Settings → Models:** headings name the account ("Mistral AI · Work"); the context field shows the effective value and its source; a "Capabilities" disclosure per model offers each fact as "reported value / Yes, set by me / No, set by me".

### Stage C cleanup
- Together preset → `https://api.together.ai/v1` (official docs). Saved `.xyz` accounts are not moved (their key is bound to that address) and still count as Together.
- Mistral error format, Azure model list and Vertex endpoint: researched, recorded in `docs/integrations.md`; none needed code.

### Deferred
- Streaming facts: no provider reports them per model. A "confirmed by connection test" source was considered and left out.
- Using facts to hide or warn about features (for example attaching an image to a model with "Image input: no"): Lumen sends no images or tools today, so there is nothing to gate yet.
- xAI image input via `/v1/language-models` (a second request per discovery).

### Next stage
Manual acceptance of B1–D on the owner's PC, then commit. After that, local-model health (row F) or the Connections center (row D).
