# Claude Code as an agent runtime: feasibility, compliance and design (Stage A)

- Date: 2026-12-05
- Status: **proposal, blocked for public release** (see [Blockers](#7-blockers)). No code has been written.
- Author: the same AI agent that maintains this repository. This is not a legal opinion, and it is not an independent review.
- Checked against Claude Code **2.1.336** installed on this machine (`%USERPROFILE%\.local\bin\claude.exe`, the native build).

## 1. Summary

| Question | Answer |
|---|---|
| Can Lumen keep several Claude accounts signed in at once? | **Yes, by a documented mechanism.** Each account gets its own `CLAUDE_CONFIG_DIR`. Anthropic documents this for running multiple accounts side by side. On Windows the login file (`.credentials.json`) and `.claude.json` both live inside that folder (checked). |
| Can Lumen verify a login without touching tokens? | **Yes.** `claude auth status` prints JSON (`loggedIn`, `authMethod`, `configDirectory`, `loginExpiresAt`) and exits 0 when signed in, 1 when not. Checked against an empty folder: `loggedIn: false`, exit 1, nothing outside that folder read or written. |
| Can Lumen show official 5-hour and 7-day usage? | **Partly.** The documented status-line JSON carries `rate_limits.five_hour` and `rate_limits.seven_day`, but **only inside an interactive Claude Code session** and only after its first API response. The status line **did not run in `claude -p` mode** (checked). So Lumen sees usage only while a session it launched is running, and shows "as of" times otherwise. |
| Can Lumen embed the chat inside its own window? | **Not with a subscription login, in my reading of the terms** (section 3.2). Lumen should launch the official interactive Claude Code in a terminal window and stay out of the conversation. |
| Can Lumen ship this publicly today? | **No.** Running Claude Code inside a product needs agreement to Anthropic's Commercial Terms "unless we've mutually agreed otherwise", and that is not established. The feature must stay out of release builds until it is. |
| Does Lumen have an agent runtime this plugs into? | **No.** Lumen today is a chat client: it runs no tools and starts no processes (`docs/security.md` row 15). This would be Lumen's first child-process feature, which is why the threat model below is new. |

**Recommendation:** build a small, compliant first version.
- Separate accounts, each in its own Lumen-managed config folder.
- Official sign-in in a terminal window, checked with `auth status`.
- Sessions launched as the official interactive CLI in their own console window.
- A status-line bridge feeding per-account usage gauges.

Keep it behind a Cargo feature that release builds do not enable until the commercial question is answered. Do not build an embedded chat on subscription logins, and do not build any automatic switching between accounts.

## 2. Sources read

- Legal and compliance: https://code.claude.com/docs/en/legal-and-compliance
- Settings: https://code.claude.com/docs/en/settings
- Environment variables (`CLAUDE_CONFIG_DIR`): https://code.claude.com/docs/en/env-vars
- Authentication (credential storage, multiple accounts): https://code.claude.com/docs/en/authentication
- Status line: https://code.claude.com/docs/en/statusline
- CLI reference (`auth status`, `--settings`, `--session-id`, `--resume`): https://code.claude.com/docs/en/cli-reference
- Programmatic use (`-p`, stream-json): https://code.claude.com/docs/en/headless
- Use Claude Code with your Pro, Max, or Ultra plan: https://support.claude.com/en/articles/11145838
- Usage limit best practices: https://support.claude.com/en/articles/9797557
- Using agents according to our Usage Policy: https://support.claude.com/en/articles/12005017

## 3. Commercial and policy assessment

### 3.1 What the terms say (quoted where short, paraphrased otherwise)

1. **Running Claude Code in a product.** The legal page says, in Anthropic's words, "preinstalling or running Claude Code in your products or services … requires agreeing to our Commercial Terms of Service", unless Anthropic has agreed otherwise. The conditions that come with it:
   - The binary is unmodified, and no built-in sign-in method is removed or restricted.
   - No paying for, reselling or intermediating usage: each end user authenticates with their own subscription or key and is billed directly.
   - No use of the Claude Code or Anthropic names or logos in Lumen's product, feature or company name or logo, or in a way that implies endorsement. Saying in plain text that Lumen "runs Claude Code" is allowed.
2. **Subscription logins in third-party apps.**
   - OAuth (subscription) login is for "ordinary use of Claude Code and other native Anthropic applications".
   - Developers building products, including with the Agent SDK, should use API-key authentication.
   - Anthropic does not permit third parties to offer Claude.ai login in their apps, to route requests through Free/Pro/Max/Ultra credentials on behalf of users, or to collect, store or intermediate Claude.ai credentials. Sign-in must complete through Anthropic's own flow.
   - The same page says this does not prevent an end user from signing in to the **unmodified Claude Code binary** with their own subscription, including where a platform hosts Claude Code.
3. **Usage limits.** Advertised Pro/Max/Ultra limits "assume ordinary, individual usage". The Usage Policy guidance for agents prohibits using agents to "create or manage multiple accounts to evade detection or circumvent platform safeguards".
4. **Plans differ.** Pro and Max have 5-hour and weekly limits. Verified Ultra accounts have no 5-hour limit. Max and Ultra also have a separate weekly limit for Fable, which the status-line JSON does not report.

### 3.2 What that means for Lumen

| Proposed behaviour | Assessment |
|---|---|
| Launch the user's own installed, unmodified `claude.exe` with the user's own login, billed to the user | Fits the conditions. It is still "running Claude Code in your product", so the Commercial Terms requirement applies to **distributing** Lumen with this feature. |
| Sign in through `claude auth login`, run by Lumen in a visible terminal | Fits: Anthropic's own flow. Lumen never sees the browser, the code or the token. |
| Verify with `claude auth status` | Fits: a documented command. Lumen reads `loggedIn` and `authMethod` and stores no email or token. |
| Drive `claude -p --output-format stream-json` from Lumen's own chat UI on a **subscription** login | **Do not build.** That is Lumen's interface sending requests on subscription credentials, which is close to "route requests through … plan credentials on behalf of their users". It would be fine with an API key, but Lumen already supports Anthropic API keys natively. |
| Show each account's usage | Fits, as long as it is read from the documented status line and labelled with its time. |
| "Personal hit its limit, switch to Work?" prompt, or automatic rotation | **Automatic rotation: never.** A proactive switch prompt at the limit also reads as helping to get around limits, which the Usage Policy prohibits for multiple accounts. Lumen should show every account's state and let the user pick an account when starting a session, with no nudge tied to hitting a limit. Needs the owner's decision (section 8). |
| Calling the section "Claude Code Accounts" | **Not allowed as a feature name** under the naming rule. Use a neutral name such as "Agent accounts", with a plain-text line "Sessions run Claude Code by Anthropic" and no Anthropic logos. |

### 3.3 The exact question for Anthropic

The release gate needs a written answer to this question, sent to Anthropic sales (the route the legal page gives for authentication questions):

> Lumen is a free, open-source desktop app distributed on GitHub. It does not bundle Claude Code. If the user has installed the official Claude Code themselves, Lumen can start that unmodified binary in a terminal window with a per-account `CLAUDE_CONFIG_DIR`. The user signs in with `claude auth login` and their own Pro/Max/Ultra/Team account. Lumen reads only `claude auth status` and the documented status-line JSON (`rate_limits`) to show each account's usage. Lumen never handles tokens, never sends requests itself on subscription credentials, and charges nothing.
> 1. Does distributing Lumen with this feature require the Lumen publisher to accept the Commercial Terms of Service, or another agreement?
> 2. If so, is accepting them through a Claude Console account enough, or is a separate agreement needed?
> 3. Is letting one user keep several of their own accounts (for example personal and employer) signed in side by side, with per-account usage shown, acceptable under the Usage Policy?

Until there is an answer, the feature stays out of release builds. A personal-use workflow on the owner's machine does not grant distribution rights.

## 4. Architecture

### 4.1 Where it lives

The feature lives in two modules:
- `lumen-core::agents`: account metadata, usage parsing, validation and freshness rules. Pure logic, unit-tested.
- `src-tauri::agents`: process launching, folders and commands.

It is behind a Cargo feature `agent-claude-code`, off by default, so `npx tauri build` produces release artifacts without it. It is not a provider: it does not touch `Adapter`, `Conn`, `engine` or the provider list. The only new dependency is `uuid` if the existing id helper is not enough. Notifications use in-app banners; `tauri-plugin-notification` is added later only if needed.

### 4.2 Data layout

```
%APPDATA%\app.lumen.desktop\
  agents.json                         account metadata (no secrets), schema-versioned, atomic writes
  agent-runtimes\claude-code\
    accounts\<account-uuid>\          CLAUDE_CONFIG_DIR: Claude Code owns everything inside
    usage\<account-uuid>\<launch-id>.json   latest status-line snapshot per launch, written by the bridge
```

- **Account record:** `id` (UUID, never the email), `name`, `created`, `state` (`new`, `signing_in`, `connected`, `signed_out`, `missing`), `last_verified`, `cli_version`, `is_default`, `usage` (last snapshot per window).
- **Session record:** `launch_id`, `account_id`, `native_session_id` (the UUID Lumen passes with `--session-id`), `cwd`, `started`, `last_activity`, `pid`, `state` (`running`, `exited(code)`, `lost`).
- **Lumen never opens any file inside `accounts\<uuid>\`.** It only creates the folder and, on removal, deletes it after confirmation, and only if the canonical path is inside `agent-runtimes\claude-code\accounts\`. The user's own `~/.claude` is never read or written.
- Existing features need explicit rules:
  - **Backup/export** must exclude `agent-runtimes` (it contains logins).
  - **Delete everything** must say it signs these accounts out.
  - **Clear history** does not touch them.

### 4.3 Sign-in

1. **Add account:** create the folder and the record (`new`).
2. **Connect:** start `claude.exe auth login` in a new console window with `CLAUDE_CONFIG_DIR=<folder>` and nothing else changed. The user completes Anthropic's browser flow there.
3. When that process exits, run `claude.exe auth status` with the same folder and parse the JSON.
   - Exit 0 and `authMethod` is `claude.ai` (or `api_key` if the user chose Console): the account becomes `connected`.
   - Anything else: it becomes `signed_out`, with the reason.
   - A closed window or Ctrl+C counts as cancelled.
4. **Recheck:** run `auth status` on each account at startup and before each launch. A login that has expired or been revoked makes the account `signed_out` again.
5. **Disconnect:** run `claude.exe auth logout` with that folder. History is kept.
6. **Remove:** disconnect, then, after Lumen's confirmation window says "deletes this account's sign-in and its Claude Code session history", delete the folder.

### 4.4 Sessions

- **Runtime: launch the interactive CLI in its own console window.** Use `std::process::Command` on the resolved `claude.exe`:
  - args: `--session-id <uuid>`, `--settings <inline JSON for the status-line bridge>`;
  - env: `CLAUDE_CONFIG_DIR`;
  - `current_dir` set to the chosen project folder;
  - `CREATE_NEW_CONSOLE`.

  No shell is involved and no argument is built by string interpolation. The user gets the real Claude Code UI with its normal permission prompts, streaming and cancellation. Lumen tracks the PID and exit code.
- **Resume:** `--resume <native_session_id>` under the **same** account folder. Sessions cannot cross accounts, because the history lives in the account's folder.
- **Changing account** affects only new sessions, never a running one. Continuing work under another account starts a new session. An optional handoff copies text the user chooses (for example a summary they wrote) into the new session's first prompt; it never copies files from the account folder.
- **Not in the first version:** an embedded terminal (ConPTY plus xterm.js). It is possible later, but it adds a terminal emulator and is not needed to prove the feature. No pseudo-terminal output is parsed, ever.
- **Executable discovery:** check the configured path, then `%USERPROFILE%\.local\bin\claude.exe` (the native installer), then `PATH`. The npm `.cmd` shim needs `cmd.exe` and is not supported in the first version; Lumen will say so. The version comes from `claude --version`.
- **Minimum version: 2.1.268**, because `auth status` reports `configDirectory` from that release.

### 4.5 Usage bridge

```
claude.exe (interactive, per account)
   │ status-line JSON on stdin (documented)
   ▼
lumen.exe statusline-bridge --account <uuid> --launch <launch-id>   (same exe, exits before any window)
   │ keeps only rate_limits.*, session_id, version; prints a short "5h 42% · 7d 18%" line to stdout
   ▼
usage\<uuid>\<launch-id>.json  (write to temp, then atomic rename)
   ▼
Rust ingestion (on file change and at startup) → validated → agents.json → UI event `agents:usage`
```

- **Why a file drop, not a pipe or socket:** nothing listens; it works while Lumen is closed or restarting; concurrent sessions write different files; and it inherits the user-only folder permissions. Rust trusts a file only if:
  - its account and launch ids are ones Lumen issued;
  - the launch belongs to that account;
  - the JSON parses;
  - percentages are numbers from 0 to 100;
  - `resets_at` is a plausible epoch.

  Everything else is dropped. Duplicate or older reports never replace newer ones.
- **The bridge never writes** `transcript_path`, `cwd`, model output or anything credential-like. It prints a line so Claude Code's status line still shows something useful.
- **On Windows the command is a forward-slash path** (Claude Code runs status-line commands through Git Bash when it is installed). To check in Stage D: a GUI-subsystem `lumen.exe` writing to the inherited stdout pipe. If that fails, the fallback is a tiny console helper in the same crate.
- **Workspace trust:** the status line runs only after the user accepts Claude Code's trust prompt for the folder. Until then usage is "Not yet reported".

### 4.6 Usage model and honesty rules

- **Stored per account and window** (`five_hour`, `seven_day`): `used_percentage`, `resets_at`, `reported_at`, `source = status_line`, `launch_id`.
  - `remaining = 100 − used` is computed for display, never stored.
  - No token or message counts are derived.
- **States:**

  | State | Rule |
  |---|---|
  | Not yet reported | No report ever |
  | Unavailable | The plan does not report this window, for example Ultra's 5-hour, or an API-key account |
  | Live | Reported within 5 minutes by a running session |
  | As of <time> | Older; shown in muted text with the time, never as current |
  | Reset since report | `resets_at` has passed, so the value is unknown; it is shown empty, not as 0% |
  | Limit reached | `used ≥ 100` and `resets_at` is in the future |
  | Sign-in required | The account is `signed_out` |

- **A missing window has its own visual,** distinct from an empty gauge. The Fable weekly limit is not reported by Claude Code, and the UI says so rather than implying full coverage.
- **Notifications are in-app, once per state change per account:**
  - a threshold crossed (configurable, default 80%);
  - limit reached;
  - reset passed;
  - signed out.

  Never repeated. **No automatic account switching, and no "switch to continue" prompt when a limit is hit,** pending the owner's decision.

### 4.7 UI

- Settings → **Agent accounts** (a new Settings section, not inside Providers & API, because it is not a provider). It holds account cards: name, connection state, default marker, two gauges, reset countdown and report time, plus Connect, Rename, Set default, Disconnect and Remove.
- A **New agent session** dialog: account selector (each option shows its gauges or "Not yet reported"), project folder picker, Launch. The account list on the same screen shows running sessions per account.
- Monochrome Geist tokens. "Approaching" and "reached" use the existing warning and danger tokens. No new colours.

## 5. Threat model

| # | Threat | Mitigation |
|---|---|---|
| 1 | Lumen or its UI exposes Claude logins | Lumen never reads account folders. No command returns anything from them. `auth status` output is reduced to `loggedIn` and `authMethod` before leaving Rust. The email is not stored. |
| 2 | The compromised webview launches processes | Launch, connect, disconnect and remove are Rust commands. Remove asks in the confirmation window. Launch requires a folder the user picked in the native folder dialog (Rust keeps the picked path; the UI passes only an id), so the page cannot choose arbitrary folders or arguments. |
| 3 | Argument or shell injection | `Command` with an argument vector and no shell. The settings JSON is built with `serde_json`. Paths are validated: they must exist, be absolute, and be directories. |
| 4 | Forged usage reports | Only ids Lumen issued are accepted. Payloads are validated and size-capped (64 KiB). Reports cannot move between accounts because the account is fixed by Lumen's launch record, not by the payload. |
| 5 | Deleting the wrong folder | Remove deletes only a canonicalized path under the managed accounts root, after confirmation. It never touches `~/.claude`. |
| 6 | Logins leaking through Lumen's own features | Backup and export exclude `agent-runtimes`. Delete everything states that it signs these accounts out. Logs never include paths inside account folders or status-line payloads. |
| 7 | Secrets on the command line | None are passed. The only values are a UUID, a path and the bridge settings. |
| 8 | A modified or fake `claude.exe` | Lumen runs what the user installed and shows its path and version. Lumen cannot vouch for that binary and does not claim to. |
| 9 | Limit evasion | No automatic rotation. Accounts are chosen by the user per session. The documentation states each account keeps its own plan, limits and billing. |
| 10 | Other local users | Folders sit in the user profile with inherited per-user ACLs, as Claude Code's own default does. |

## 6. Tests planned (no real subscription needed)

- **Core unit tests:**
  - status-line parsing for both windows, each one missing, both missing, 0, 100, negative, over 100, NaN, strings, bad epochs, huge payloads and malformed JSON;
  - freshness states over time, including a passed reset and duplicate or older reports;
  - the account state machine.
- **App tests:**
  - environment construction gives two accounts two different `CLAUDE_CONFIG_DIR`s and changes nothing else;
  - removing account A leaves B's folder;
  - removing refuses paths outside the root;
  - session records keep their account;
  - ingestion rejects unknown account or launch ids and reports moved between accounts.
- **Runtime tests** use a **fake `claude.exe`**: a small test binary that implements `--version`, `auth status` (logged in or out by a file in its config folder), `auth login`, `auth logout`, and an interactive mode that calls the configured status-line command with fixture JSON and then exits with a chosen code or crashes.
- **e2e (Windows):**
  - two accounts;
  - connect, cancel and fail;
  - launch;
  - usage appears, goes stale, reaches its limit and resets;
  - delete confirmation;
  - the release build does not contain the feature.
- **Manual and labelled as manual:** a real sign-in with the owner's own account, and comparing Lumen's gauge with Claude Code's `/usage`.

## 7. Blockers

1. **Commercial Terms / permission to distribute** (section 3.3). Until it is resolved, the feature stays out of release builds and is not mentioned as available in the README.
2. **Naming:** the feature cannot be named after Claude Code. Proposed: "Agent accounts".
3. **Usage is session-bound:** gauges update only while a session launched by Lumen is running. Use on claude.ai, other devices or terminals Lumen did not start shows up only at the next report. Lumen must show report times, not live claims.
4. **No embedded chat on subscription logins** (section 3.2). Streaming and cancelling happen in Claude Code's own window.
5. **Ultra and Fable:** no 5-hour window for verified Ultra accounts, and no Fable weekly limit in the status-line data.
6. **Not yet verified on this machine:**
   - the status line inside a real signed-in interactive session (only the logged-out `-p` case was tested);
   - a GUI-subsystem `lumen.exe` used as the status-line command;
   - Git Bash path handling with the bridge command.

   These are the first Stage B/D checks.

## 8. Decisions needed from the owner

1. Build Stages B–F as a **dev-only** feature (`agent-claude-code`, off in release builds) while the Anthropic question is pending?
2. Drop the "switch to Work at the limit" prompt from the brief and keep a neutral account picker? (Recommended, because of the Usage Policy on multiple accounts.)
3. Accept the external console window for the first version, with an embedded terminal considered later?
