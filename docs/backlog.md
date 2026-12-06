# Backlog: workspace file editing, Changes panel, environment panel

Status as of 2026-12-06. Nothing here is implemented. Lumen reads workspace folders and never writes to them (see `security.md` and `workspace.md`).

## Why these are deferred

Editing files needs the model to call tools. Lumen has no tool-calling layer: none of the four adapters sends tool definitions or handles tool-call responses, and the app runs no tools. Every item below depends on that layer.

| Item | Depends on |
|---|---|
| Agent file tools (list, read, search, create, edit, delete, move) | Tool-call support in all four adapters and the chat loop; a tool-result message type in the store |
| Workspace sandbox (canonical-path check, symlink and junction refusal, sensitive-file denylist, write-if-unchanged checks, atomic writes) | The tool layer. The scanner in `workspace.rs` already refuses links and sensitive files for reading and can be reused |
| Approval modes (ask, trusted in workspace, confirm destructive) | The tool layer; the existing confirmation window in `src-tauri` can be reused |
| Change journal, per chat, with before/after content | The file tools. Attribution is only honest if the journal records what the agent itself wrote |
| Changes panel and diff viewer, revert | The journal. Revert is only offered when the file still matches what the agent wrote |
| Environment panel (workspace path, git branch, context usage) | Git branch needs a `.git/HEAD` read; context usage needs per-model token counts. Both are small and independent of the tool layer, but not done |

## Already present (not duplicated)

- Dropping files on the window and the paperclip button attach files as chat context, with chips, removal, per-file errors, type and size limits. They never copy the file into a workspace or authorize edits. See `workspace.md`.
