# kak-pi: Deep PI Agent Integration for Kakoune

**Date**: 2026-03-20
**Status**: Design
**Project**: kak-pi (separate project from kak-claude)

## Overview

kak-pi is a Rust daemon that deeply integrates the [PI coding agent](https://pi.dev/) with the Kakoune editor. PI runs headless via its RPC mode (`pi --mode rpc`), communicating over stdin/stdout JSONL. The daemon bridges PI and Kakoune, rendering PI's streaming output directly inside Kakoune buffers and translating PI's UI requests into native Kakoune dialogs.

Unlike kak-claude (which adapts Claude Code's MCP protocol where the AI reaches into the editor), kak-pi is client-driven: Kakoune drives PI via commands, and PI's events stream back as rich buffer content.

## References

- [PI RPC Protocol Documentation](https://github.com/badlogic/pi-mono/blob/main/packages/coding-agent/docs/rpc.md)
- PI RPC uses strict JSONL (LF-delimited) over stdin/stdout
- Commands: `prompt`, `steer`, `follow_up`, `abort`, `new_session`, `get_state`, `set_model`, `cycle_thinking_level`, `bash`, `compact`, etc.
- Events: `agent_start/end`, `turn_start/end`, `message_start/update/end`, `tool_execution_start/update/end`, `extension_ui_request`, etc.

## Architecture

```
┌─────────────┐     unix socket      ┌──────────────┐    stdin/stdout     ┌──────────┐
│   Kakoune   │◄────────────────────►│   kak-pi     │◄──────────────────►│  pi CLI   │
│  + rc/pi.kak│  JSON messages       │ (Rust daemon) │  JSONL             │ --mode rpc│
└─────────────┘                      └──────────────┘                    └──────────┘
```

- **kak-pi**: single-threaded Rust daemon, mio event loop
- **PI process**: child process owned by daemon, stdin/stdout pipes
- **Kakoune**: thin RC scripts, communicates via unix socket + `kak -p` fire-and-forget
- **mio tokens**: unix socket listener (Token 0), PI stdout via `SourceFd` (Token 1), client connections (Token 2+)
  - Note: PI stdout is a pipe fd registered via mio's `SourceFd` wrapper (works on macOS/kqueue and Linux/epoll)

## PI Process Management

### CLI Subcommands

**`kak-pi init`** — prints RC script to stdout for Kakoune to evaluate:
```
eval %sh{ kak-pi init }
```
This defines all `:pi-*` commands and hooks in the Kakoune session. The init script includes `require-module menu` (needed for `select` UI), `declare-option str pi_status ""`, and all command/hook definitions.

**`kak-pi start --session <name> --client <name> --cwd <dir>`** — spawns the daemon.

**`kak-pi send --session <name> [--stdin]`** — sends a JSON message to the daemon's unix socket. Used by RC scripts to communicate with the daemon. With `--stdin`, reads the message from stdin (for large payloads like selections). Without, takes the message as a positional argument.

### Startup

`kak-pi start --session <name> --client <name> --cwd <dir>`

1. Forks and detaches (setsid). Redirects stdout/stderr to `$TMPDIR/kak-pi/<session>/log`. Parent exits immediately so Kakoune's `%sh{}` doesn't block.
2. Writes PID file to `$TMPDIR/kak-pi/<session>/pid`
3. Creates unix socket at `$TMPDIR/kak-pi/<session>/sock`
4. Spawns `pi --mode rpc --no-session` with cwd set to project root
5. Registers PI's stdout as mio event source via `SourceFd` for JSONL reading
6. Registers PI's stdin handle for writing commands

### Shutdown

Daemon receives `shutdown` on unix socket:
1. Sends `{"type": "abort"}` to PI if currently streaming
2. Waits briefly for PI to exit gracefully
3. SIGTERM → SIGKILL if needed
4. Removes socket and PID files

### Session Persistence

Default: `--no-session` (ephemeral). User can configure `--session-dir <path>` for persistent conversations across daemon restarts. `new_session` command supported for clearing context.

### Unexpected Exit

Daemon detects PI stdout EOF → sets `%opt{pi_status}` to `[dead]` → appends notice to `*pi*` buffer. User can `:pi-start` to restart.

## Kakoune → Daemon Communication (Unix Socket)

Kakoune scripts send newline-delimited JSON messages to the daemon.

### Prompt Messages

```json
{"type": "prompt", "message": "explain the error handling", "context": {
  "file": "src/main.rs",
  "selection": "fn main() { ... }",
  "cursor": {"line": 42, "col": 5},
  "language": "rust"
}}
```

The daemon injects context into the prompt sent to PI, wrapping with file/language/selection information.

### Control Messages

| Type | Purpose | PI RPC command sent |
|------|---------|---------------------|
| `steer` | Redirect PI mid-stream | `{"type": "steer", "message": "..."}` |
| `abort` | Cancel current PI operation | `{"type": "abort"}` |
| `new-session` | Clear conversation, reset `*pi*` buffer | `{"type": "new_session"}` |
| `shutdown` | Stop daemon | `{"type": "abort"}` then kill process |

**Steer semantics**: if PI is not currently streaming, the daemon sends a `{"type": "follow_up", "message": "..."}` instead (PI's own follow_up command, delivered when agent next finishes). If PI is streaming, sends `{"type": "steer", "message": "..."}` directly.

**Prompt while streaming**: if user sends a new prompt via `:pi-ask` while PI is streaming, the daemon sends it as `{"type": "follow_up", "message": "..."}` — queued until PI finishes. The user sees an info notification: "Queued — PI is still working".

**Daemon state tracking**: daemon tracks `is_streaming` flag via `agent_start` (set true) and `agent_end` (set false) events. Also uses `get_state` on startup to sync initial state.

### UI Response Messages

Answering PI's extension UI requests:

```json
{"type": "ui-response", "id": "uuid-1", "value": "Allow"}
{"type": "ui-response", "id": "uuid-2", "confirmed": true}
{"type": "ui-response", "id": "uuid-3", "cancelled": true}
```

### Editor State Messages

Pushed by hooks on cursor/selection changes:

```json
{"type": "state", "client": "client0", "file": "src/main.rs", "selection": "...", "cursor": {"line": 10, "col": 1}, "language": "rust"}
```

The `client` field tracks the originating Kakoune client for multi-client routing (UI dialogs go to the client that sent the prompt).

Daemon always has fresh editor context for injection into prompts. State pushes are debounced at 100ms to avoid flooding on rapid edits.

All messages from Kakoune include the `client` field so the daemon knows where to route UI dialogs and notifications.

## Daemon → Kakoune Rendering

### The `*pi*` Buffer

All PI output renders in a dedicated `*pi*` scratch buffer created via `edit -scratch *pi*`. Append-only during a conversation. Text is appended via `kak -p` using:
```
evaluate-commands -buffer '*pi*' %{ execute-keys -draft 'gjo<text><esc>' }
```
The `-draft` flag preserves the user's cursor/selection. Visual sections:

```
── You ──────────────────────────────
explain the error handling here
── PI ───────────────────────────────
The error handling in this function uses...
── bash: cargo test ─────────────────
running 12 tests
test result: ok. 12 passed
── exit 0 ───────────────────────────
── PI ───────────────────────────────
All tests pass. The fix looks correct.
── edit: src/main.rs ────────────────
  +42: let result = foo().map_err(|e| ...
── end ──────────────────────────────
```

### Event → Rendering Mapping

| PI Event | Rendering |
|----------|-----------|
| `message_update` (text_delta) | Append text to current PI section, live |
| `message_update` (thinking_delta) | Append to `── thinking ──` section. Hidden by default: daemon tracks thinking text but doesn't render it. `:pi-toggle-thinking` re-renders the buffer with thinking blocks included/excluded. |
| `tool_execution_start` (bash) | Open `── bash: <cmd> ──` section |
| `tool_execution_update` (bash) | Stream partial output into section |
| `tool_execution_end` (bash) | Close with `── exit <code> ──` |
| `tool_execution_end` (file edit) | One-liner `── edit: <path> ──` with changed line summary |
| `agent_start` | Open `── PI ──` section |
| `agent_end` | Visual separator, move cursor to last line |

### Debouncing

Text deltas arrive rapidly. Buffer updates batched at ~100ms intervals — collect deltas, apply as one `kak -p` command.

### Cursor Tracking

After each buffer update, move cursor to last line (`execute-keys gj`) — but only if the user's cursor was already at the end. Don't move cursor if user is reading earlier output. Uses `execute-keys -draft` for buffer modifications to avoid disrupting user's cursor position during edits.

### Design Note: FIFO vs `kak -p` for Rendering

Kakoune supports FIFO buffers (`edit -fifo <pipe> -scroll *pi*`) which auto-append and auto-scroll — ideal for streaming. However, FIFO buffers are append-only: the daemon cannot modify earlier content (e.g., toggle thinking blocks, insert section separators retroactively). We use `kak -p` with `execute-keys -draft` for full control over buffer content. FIFO could be explored as an optimization for bash output streaming in the future.

### Output Limits

Bash output capped at ~50KB. Appends `── output truncated ──` with reference to `fullOutputPath` if PI provides one.

## User Interaction Commands

### Core

| Command | Purpose |
|---------|---------|
| `:pi-start` | Spawn daemon, create `*pi*` buffer |
| `:pi-stop` | Shutdown daemon, optionally close buffer |
| `:pi-open` | Open/focus `*pi*` buffer in a split |

### Prompting

| Command | Purpose |
|---------|---------|
| `:pi-ask` | Kakoune prompt line, sends message + selection context |
| `:pi-compose` | Opens `*pi-input*` buffer for multi-line prompts, `<ret>` in normal mode sends |
| `:pi-steer` | Prompt line, sends steer message mid-stream |
| `:pi-abort` | Cancel current PI operation |

### Selection-Driven Shortcuts

| Command | Prompt injected |
|---------|----------------|
| `:pi-explain` | "Explain this code" |
| `:pi-fix` | "Fix this code" |
| `:pi-refactor` | "Refactor this code" |
| `:pi-test` | "Write tests for this code" |
| `:pi-doc` | "Document this code" |

All attach current selection + file/language context automatically.

### Session & Model

| Command | Purpose |
|---------|---------|
| `:pi-new-session` | Clear conversation, reset buffer |
| `:pi-model` | Prompt to switch PI's model |
| `:pi-thinking` | Cycle thinking level |
| `:pi-compact` | Compact conversation context to reduce token usage |

### Navigation (inside `*pi*` buffer)

| Action | Behavior |
|--------|----------|
| `:pi-toggle-thinking` | Show/hide thinking blocks |
| `<ret>` on `── edit: <path> ──` | Open file at changed line |
| `<ret>` on file path reference | Open the file |

### Hooks

`NormalIdle`, `InsertIdle`, `FocusIn` push editor state to daemon via unix socket. Debounced at 100ms (Kakoune-side timestamp check to avoid redundant sends).

### Kakoune String Escaping

All text rendered into Kakoune buffers via `kak -p` must be escaped — this applies to both AI-generated output and PI-provided UI labels (extension_ui_request option text). The daemon escapes by replacing single quotes with `''` (Kakoune's quote-escaping) and wrapping in single quotes. For large payloads, text is written to a temp file and loaded via `execute-keys '!cat /tmp/kak-pi-xyz<ret>'`. Temp files are deleted immediately after the `kak -p` command is dispatched.

## Extension UI Handling

PI's `extension_ui_request` events are translated to native Kakoune UI.

### Dialog Methods (require response)

**`select`** → Kakoune `menu` command (requires `require-module menu` in init script):
```
menu "Allow" "pi-ui-respond uuid-1 Allow" "Block" "pi-ui-respond uuid-1 Block"
```
Note: `menu` is not a built-in — it's a standard module that presents options as a fuzzy-match prompt with completions, not a popup dialog.

**`confirm`** → Kakoune `prompt`:
```
prompt "Clear session? [y/n]: " %{ pi-ui-respond-confirm uuid-2 %val{text} }
```

**`input`** → Kakoune `prompt`:
```
prompt "Enter a value: " %{ pi-ui-respond uuid-3 %val{text} }
```

**`editor`** → Temporary buffer:
- Opens `*pi-editor-<id>*` buffer pre-filled with content
- User edits freely
- `:pi-editor-submit` sends buffer contents, closes buffer
- `:pi-editor-cancel` sends cancelled response, closes buffer

### Fire-and-Forget Methods (no response)

| Method | Kakoune rendering |
|--------|------------------|
| `notify` | `info -title "PI" %{message}` with face by severity |
| `setStatus` | Updates `%opt{pi_status}` shown in modeline |
| `setTitle` | Ignored (not applicable to Kakoune) |
| `setWidget` | Ignored |
| `set_editor_text` | Ignored |

### Timeouts

If PI includes a `timeout` on a dialog request, daemon starts a timer. If Kakoune hasn't responded when it fires, daemon sends the default/cancel response to PI automatically.

Exception: `editor` requests (temp buffer editing) ignore timeouts — auto-closing a user's in-progress edit would lose work. The daemon responds with `cancelled` only on explicit user action.

## File Edit Handling & Auto-reload

### Detection

Daemon watches `tool_execution_end` events for file operation tools. Extracts file path from tool arguments.

### Auto-reload

For files already open in Kakoune:
```
evaluate-commands -buffer %{src/main.rs} %{ edit! %val{buffile} }
```

Files not already open are NOT auto-opened — just logged in `*pi*` buffer.

### Dirty Buffer Conflict

If the edited file has unsaved changes in Kakoune:
1. Show `info` warning: "PI modified src/main.rs but you have unsaved changes"
2. Do NOT auto-reload
3. User can `:pi-reload <file>` to accept PI's version

### New Files

Logged as `── new: src/foo.rs ──` in `*pi*` buffer. User can `<ret>` to open.

## Error Handling

| Scenario | Behavior |
|----------|----------|
| PI process crashes | Detect stdout EOF, set status `[dead]`, log in buffer |
| Daemon crashes | Kakoune commands detect missing socket, show `info "PI not running. Use :pi-start"`. No auto-reconnect — explicit restart. |
| PI error response | Append `── error: <message> ──` in error face |
| `*pi*` buffer closed mid-stream | Stop rendering, don't recreate. `:pi-open` re-renders from daemon's in-memory conversation cache (all rendered sections stored as strings). Cache cleared on `new_session`. |
| Kakoune session gone | Daemon detects repeated `kak -p` failures (3+ consecutive) → self-shutdown, clean up socket/pid |
| Stale PID file on start | Kill stale process, clean up, proceed |
| Multiple Kakoune clients | UI dialogs sent to originating client, buffer updates to all |

## Dependencies

| Crate | Purpose |
|-------|---------|
| mio | Event loop multiplexing (PI stdout + unix socket) |
| serde, serde_json | JSON serialization |
| clap | CLI argument parsing |
| uuid | Unique IDs for UI request tracking |
| libc | Signal handling, process management |

### Logging

Daemon logs to `$TMPDIR/kak-pi/<session>/log`. Controllable via `--log-level` flag (default: `info`). Logs include: PI process lifecycle, JSONL parse errors, unix socket events, `kak -p` command dispatch. Useful for debugging since the daemon is detached from any terminal.

### Session & Model PI RPC Commands

`:pi-model` prompts the user for provider/model, then sends `{"type": "set_model", "provider": "...", "modelId": "..."}` to PI.

`:pi-thinking` sends `{"type": "cycle_thinking_level"}` to PI. Response updates `%opt{pi_status}` with the new level.

`:pi-compact` sends `{"type": "compact"}` to PI. Response shown as info notification with token reduction stats.

Note: PI's `bash` RPC command allows running shell commands outside of agent context. This is not exposed as a Kakoune command — PI's agent runs its own bash tool calls internally. The `bash` RPC command is for programmatic clients, not end users.

## Non-Goals

- No MCP/WebSocket — PI uses stdin/stdout JSONL, not MCP
- No direct Claude API calls — kak-pi is a bridge, not an AI client
- No TUI rendering — all output in Kakoune buffers, not terminal UI
- No image support in initial version — text-only prompts and responses
