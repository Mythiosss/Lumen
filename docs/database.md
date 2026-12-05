# Conversation database (phase 3 design)

Not implemented yet. Phase 3 starts only after phases 0–2 pass their quality gates.

## Verified build configuration

Measured on 2026-12-05, Windows 11 x64, with a throwaway probe crate (not part of the repository):

| Item | Result |
|---|---|
| Crate | `rusqlite = { version = "0.43", features = ["bundled"] }` (0.43.0 is the newest on crates.io) |
| SQLite | 3.54.1, compiled from the bundled source, so it is the same version on every OS |
| FTS5 | `ENABLE_FTS5` is in `PRAGMA compile_options`, and a `MATCH` query returned the expected row |
| JSON functions | `json_extract` works. They are built in since SQLite 3.38, so there is no `ENABLE_JSON1` flag. |
| Thread safety | `THREADSAFE=1` (serialized) |
| WAL | `PRAGMA journal_mode=WAL` returned `wal` |
| Rollback | A transaction dropped without commit left 0 rows |
| Duplicates | A `UNIQUE(conv_id, seq)` violation is rejected, and `INSERT OR IGNORE` changes 0 rows |
| Concurrency | While one connection held an `IMMEDIATE` write transaction, a reader saw only committed rows, and a second writer got `SQLITE_BUSY` after its 300 ms busy timeout. It succeeded after the first committed. |
| Interrupted migration (simulated) | A transaction that ran `CREATE TABLE` plus `PRAGMA user_version = 2` and was then dropped left `user_version` at 0, with no table created |

Not yet verified: a **real process kill** in the middle of a migration, and macOS or Linux. Both are phase 3 tests.

## Schema v1

```sql
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;

CREATE TABLE conversations (
  id           TEXT PRIMARY KEY,
  title        TEXT NOT NULL,
  created      INTEGER NOT NULL,
  updated      INTEGER NOT NULL,
  provider     TEXT NOT NULL DEFAULT '',
  model        TEXT NOT NULL DEFAULT '',
  params       TEXT NOT NULL DEFAULT '{}',   -- JSON, config::Params
  instructions TEXT NOT NULL DEFAULT '{}'    -- JSON, store::ConvInstructions
);
CREATE TABLE messages (
  conv_id  TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
  seq      INTEGER NOT NULL,
  role     TEXT NOT NULL CHECK (role IN ('user','assistant')),
  parts    TEXT NOT NULL,                    -- JSON, Vec<chat::Part>
  model    TEXT, provider TEXT, usage TEXT,
  PRIMARY KEY (conv_id, seq)
) WITHOUT ROWID;
CREATE INDEX conversations_updated ON conversations(updated DESC);
```

FTS5 search over message text is added in a later schema version, when search exists in the UI.

## Access rules

- One `rusqlite::Connection` owned by the store behind the existing `Mutex`. Calls run on `spawn_blocking`.
- Only one Lumen process runs. A single-instance guard (`tauri-plugin-single-instance`) is added in phase 3, so two processes never write at once. `busy_timeout` covers the brief overlap during an update or restart.
- Each reply is **one transaction**: insert the new messages and update `conversations.updated`. A whole history is never rewritten again.
- Migrations: `PRAGMA user_version` names the schema. Each step runs in one `IMMEDIATE` transaction that also sets the new `user_version`, so a crash leaves the previous version intact.
- A database newer than the app knows is opened **read-only**, with a notice. It is never downgraded.

## JSON → SQLite migration

1. If `lumen.db` exists with `user_version >= 1`, do nothing.
2. Copy `conversations.json` to `conversations.pre-sqlite-<timestamp>.json` and verify the copy byte-for-byte. **The original file is never modified, moved or deleted.**
3. Create `lumen.db.partial`, then build the schema and insert every conversation in one transaction.
4. Verify inside the same process, before going live:
   - same number of conversations;
   - same number of messages per conversation;
   - for every conversation, `serde_json::to_value` of the read-back value equals that of the original (titles, timestamps, parts, usage, params, instructions).
5. Only if verification passes: close the file, rename `lumen.db.partial` to `lumen.db`, and from then on read from SQLite.
6. If anything fails: delete the partial file, keep using the JSON file, and show a notice. The next launch tries again.
7. Duplicate IDs in the JSON file (possible after old imports): keep the newer one by `updated`, and report the count in the notice. The JSON file keeps both.

A crash at any step leaves either no `lumen.db` (and the JSON file is used again) or a complete, verified one.

## Phase 3 tests

| Test | Proves |
|---|---|
| `init_creates_schema_v1` | A fresh database has the tables and `user_version = 1` |
| `migration_round_trip_matches_json` | Real fixture files (empty, one chat, tool calls and native parts, 1,000 chats) read back equal to the original |
| `original_json_is_untouched` | Hash of `conversations.json` is the same before and after |
| `failed_verification_keeps_json` | A tampered read-back aborts, leaves no `lumen.db`, and keeps JSON in use |
| `corrupt_or_empty_json` | A corrupt file migrates nothing and creates no database. An empty file creates an empty database. |
| `duplicate_ids_keep_newest` | Duplicate conversation IDs are handled as described above |
| `rollback_on_error` | A failing insert mid-reply leaves the conversation as it was |
| `interrupted_migration_process_kill` | A child process killed during migration leaves a state the next launch recovers from |
| `concurrent_writer_waits` | A second connection waits on `busy_timeout` and does not corrupt data |
| `newer_schema_opens_read_only` | `user_version = 99` is not modified |
