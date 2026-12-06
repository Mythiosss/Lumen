# Backlog

The one place where work that is not implemented is tracked. Status as of 2026-12-06. Nothing here is implemented, and nothing here has a release date. Lumen reads workspace folders and never writes to them (see `security.md` and `workspace.md`).

## Deferred: workspace file editing, Changes panel, environment panel

Editing files needs the model to call tools that act on the computer. Since 0.3.0 all four adapters can send tool definitions and read tool calls, but only for the experimental `delegate` tool (Sub-agents, off by default), which sends text to another model and touches nothing on the computer. Lumen has no general tool layer: no file or command tools, no tool permissions, and no stored tool results. Every item below depends on that layer.

| Item | Depends on |
|---|---|
| Agent file tools (list, read, search, create, edit, delete, move) | A general tool layer in the chat loop (the adapters already carry tool calls); a tool-result message type in the store |
| Workspace sandbox (canonical-path check, symlink and junction refusal, sensitive-file denylist, write-if-unchanged checks, atomic writes) | The general tool layer. The scanner in `workspace.rs` already refuses links and sensitive files for reading and can be reused |
| Approval modes (ask, trusted in workspace, confirm destructive) | The general tool layer; the existing confirmation window in `src-tauri` can be reused |
| Change journal, per chat, with before/after content | The file tools. Attribution is only honest if the journal records what the agent itself wrote |
| Changes panel and diff viewer, revert | The journal. Revert is only offered when the file still matches what the agent wrote |
| Environment panel (workspace path, git branch, context usage) | Git branch needs a `.git/HEAD` read; context usage needs per-model token counts. Both are small and independent of the tool layer, but not done |

## Planned or under investigation

From the 2026-12-05 plan ([architecture/workspace-plan.md](architecture/workspace-plan.md), section 3). Not started.

| Item | Status | Notes |
|---|---|---|
| Local-model health: a "server not running" state for Ollama, LM Studio and vLLM connections | Planned | Small; independent of the tool layer |
| Usage overview from provider-reported numbers only, each labelled with its source | Planned | Sources per provider are in [integrations.md](integrations.md) |
| MCP servers (local and remote tools) | Under investigation | Needs its own decision record and the permission model of the general tool layer. The largest security change in the plan |
| SQLite conversation store | Planned | Design in [architecture/database.md](architecture/database.md). Chats are JSON files today |
| Independent security audit | Not scheduled | Reviews so far are self-reviews, listed in [security.md](security.md) |
| Claude subscription sign-in | Blocked | Not built without Anthropic's written authorization; see [architecture/agent-runtime-feasibility.md](architecture/agent-runtime-feasibility.md) |

## Already present (not duplicated)

- Dropping files on the window and the paperclip button attach files as chat context, with chips, removal, per-file errors, type and size limits. They never copy the file into a workspace or authorize edits. See `workspace.md`.
