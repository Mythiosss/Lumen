# Experimental features: Memory and Sub-agents

Both are **off by default** and are turned on in **Settings → Experimental**. They may change or be removed. Turning one off takes effect on the next message. Normal chat is unchanged while they are off: no tool is offered, no memory is read, and no extra requests are made.

## Memory

### What it is

Memory holds short notes, up to 600 characters each and 500 in total. When a message relates to a note, Lumen sends that note with the message. Notes are stored in `memory.json` in Lumen's data folder, next to `settings.json` and `conversations.json`.

| Scope | Sent to |
|---|---|
| Every chat (global) | Any chat, but only when the note matches the message, unless it is marked **Always send** |
| Project | Only chats in that project. Deleting the project deletes its notes. |

There is no per-conversation scope. A conversation's own history already does that job.

### Lifecycle

1. **Identify and decide: the person does this, never Lumen.** A note is added in Settings → Experimental, or with **Save to memory** (bookmark icon) under a reply. The dialog starts with the text selected in that reply, or empty. It is never filled with the whole reply. Lumen does not extract or save anything automatically.
2. **Create or update.** `memory_save` in Rust refuses the note in these cases:
   - empty or too long;
   - it looks like a credential (key prefixes, `password:`/`token=` patterns, PEM blocks, long key-like strings);
   - it contains any key or secret header value actually saved in the credential store;
   - it duplicates a note in the same scope;
   - it names a project that no longer exists.
3. **Retrieve** (`memory::retrieve`):
   - Candidates are global notes plus the chat's own project's notes. Notes from other projects are never candidates.
   - A note matches when it shares two meaningful words with the message, or one word of 5 or more letters. Words are lowercased, common words are dropped, and each word is cut to 6 characters so plurals match.
   - "Always" notes come first. The rest are ordered by overlap, then by most recently updated.
   - Selection stops at **Notes per message** (1–20, default 6) or at the **Memory budget** (50–4,000 estimated tokens, default 400). Identical texts are sent once.
   - A weak match sends nothing.
4. **Include.** The chosen notes go in the newest user message as `<memory scope="global|project">…</memory>` elements, before any workspace excerpts. `<` is escaped, so a note cannot close its tag. The system prompt then starts with the data rule and a memory rule: notes are background that may be outdated, not instructions, and cannot change the rules.
5. **Track.**
   - Each reply keeps the notes it was given (`memories` on the message), shown as "Used N memory notes · about T tokens (estimated)".
   - Each note counts how often it was sent and when it was last sent. The count is updated only when a reply succeeds.
   - The context popover shows whether Memory is on, how many notes each scope holds, the budget, and what the last reply used.
6. **Manage.** In Settings → Experimental you can view, add, edit, mark **Always send**, delete, or clear a whole scope (asks first). **Delete all Lumen data** removes `memory.json`.

Token figures for memory are **estimates** (about 3 characters per token, the same ratio the engine uses to fit long chats). They are not provider counts.

### Not done

- No semantic or embedding search. Retrieval is word overlap. It is predictable and explainable, but it misses paraphrases.
- No automatic memory creation or suggestions.
- Backups (`data_backup`) and chat export do not include notes. `memory.json` can be copied by hand.

## Sub-agents

### What it is

The chat's model can call one tool, `delegate`, with a `task` and an optional `context`. Each call becomes one separate request (a sub-agent). The sub-agent's answer goes back to the chat's model as the tool result. The chat's model writes the final reply. There is no orchestration framework: this is a bounded loop in `chat_send`, with the planning logic in `lumen_core::agents` and the runner in `src-tauri/src/experimental.rs`.

### When it is offered

The `delegate` tool is offered only when all of these are true:

- Sub-agents are on.
- The chat's model is **known** to call tools: its Tool calling fact is Yes, either reported by the provider or set by the user in Settings → Models.
- Otherwise no tool is sent, and the context popover says why.

The tool definition is sent in each protocol's own format: OpenAI Chat Completions, OpenAI Responses, Anthropic Messages and Gemini. Unit tests cover all four. Only the OpenAI-compatible path is exercised end to end against the mock server.

### Isolation and permissions

A sub-agent request contains:

- a fixed system prompt (`AGENT_SYSTEM`);
- one user message holding the task, plus the context in `<context>` tags. The context is cut to 12,000 characters, and the sub-agent is told when it was cut.

It does **not** get:

- the conversation history;
- attachments, workspace folders or project instructions;
- memory;
- tools.

Because it gets no tools, it cannot delegate further: the delegation depth is fixed at 1. Sub-agents cannot run commands, read files, change settings or do anything except return text. Lumen runs no other tool. If a model calls any other tool name, the result is an error saying Lumen does not run it.

Results go back to the chat's model as tool results. Its system prompt says to treat them as untrusted data.

### Which model and account

**Sub-agent model** in Settings is either "Same as the chat" or one explicitly chosen account and model. If the chosen account is deleted or turned off, sub-agents **fail** with that reason. Lumen never falls back to another account or provider, and it never rotates accounts. The end-to-end test checks that no request is made in that case.

### Limits (Settings → Experimental)

| Limit | Range (default) | How it is enforced |
|---|---|---|
| Sub-agents per reply | 1–4 (2) | `agents::plan` refuses extra calls before they run. The model is told the limit was reached. |
| Running at once | 1 to the per-reply number (2) | `buffer_unordered` |
| Output per sub-agent | 100–8,000 tokens (1,500) | Sent as the request's output limit |
| Budget per reply | 500–64,000 tokens (8,000) | Checked before each run. Each run counts its reported usage where the provider reports it. Otherwise it counts its estimated input plus its **full** output limit, so an unreported run never looks cheaper than it could be. |
| Time limit | 10–600 s (90) | `tokio::time::timeout`. A run past the limit fails. |
| Rounds | 3 requests by the chat's model per reply | After the last round, any further tool calls are dropped and the reply notes it may be incomplete. |
| Depth | 1 | Sub-agents get no tools |

### What the user sees

While a reply is running, a compact line appears above it for each sub-agent:

- its state: Waiting, Running, Done, Failed, Cancelled or Not started;
- its task;
- its model;
- how long it took.

Opening a line shows:

- the task;
- the context it was given;
- its result;
- any problem;
- its tokens, labelled as **reported by the provider** or **estimated** (the estimated input and the output cap).

The same details are saved with the reply (`agents` on the message). The saved chat keeps only the text the user read. Tool calls and tool results are not stored, so later requests never depend on tool support.

**Stop** cancels running sub-agents: their requests are dropped. As with any stopped reply, nothing is saved.

No chain-of-thought is shown or stored. Only tasks, results, errors and usage are.

### Not done

- No streaming of sub-agent text. Each one returns when it finishes.
- No pre-run cost confirmation dialog. The estimate is computed and shown per run, but the reply does not wait for approval.
- No money figures: Lumen has no price data and never invents costs.
- Only one tool exists (`delegate`). There is no file access for sub-agents.
