# Full PI Parity for kak-pi

## Goal

Make kak-pi a complete PI integration — every RPC command, every extension UI method, every slash command accessible from Kakoune. The user should never need to switch to the PI terminal.

## Architecture

Extend the existing monolithic `server.rs` event loop. No new processes, crates, or files. Every new feature follows the same pattern: add `PiCommand` variant → `KakMessage` variant → `msg.rs` builder → `MsgKind` CLI variant → `pi-*` Kakoune command → response handler in `server.rs`.

---

## Phase 1: Missing RPC Commands

### 1.1 New PiCommand Variants (protocol.rs)

Add to `PiCommand` enum:

```rust
CycleModel,
GetAvailableModels,
SetThinkingLevel { level: String },
SetAutoCompaction { enabled: bool },
SetAutoRetry { enabled: bool },
AbortRetry,
Bash { command: String },
AbortBash,
ExportHtml { #[serde(rename = "outputPath", skip_serializing_if = "Option::is_none")] output_path: Option<String> },
SwitchSession { #[serde(rename = "sessionPath")] session_path: String },
Fork { #[serde(rename = "entryId")] entry_id: String },
GetForkMessages,
GetLastAssistantText,
SetSessionName { name: String },
GetCommands,
```

Note: `FollowUp`, `GetState`, `GetSessionStats` already exist. `SetSteeringMode`/`SetFollowUpMode`/`GetMessages` are omitted — low value, can be added later if needed.

### 1.2 New KakMessage Variants (socket.rs)

Add to `KakMessage` enum:

```rust
#[serde(rename = "follow-up")]
FollowUp { message: String, client: String },
#[serde(rename = "cycle-model")]
CycleModel { client: String },
#[serde(rename = "get-available-models")]
GetAvailableModels { client: String },
#[serde(rename = "set-thinking-level")]
SetThinkingLevel { client: String, level: String },
#[serde(rename = "set-auto-compaction")]
SetAutoCompaction { client: String, enabled: bool },
#[serde(rename = "set-auto-retry")]
SetAutoRetry { client: String, enabled: bool },
#[serde(rename = "abort-retry")]
AbortRetry { client: String },
#[serde(rename = "run-bash")]
RunBash { client: String, command: String },
#[serde(rename = "abort-bash")]
AbortBash { client: String },
#[serde(rename = "export-html")]
ExportHtml { client: String },
#[serde(rename = "switch-session")]
SwitchSession { client: String, session_path: String },
#[serde(rename = "fork")]
ForkConversation { client: String, entry_id: String },
#[serde(rename = "get-fork-messages")]
GetForkMessages { client: String },
#[serde(rename = "get-last-assistant-text")]
GetLastAssistantText { client: String },
#[serde(rename = "set-session-name")]
SetSessionName { client: String, name: String },
#[serde(rename = "get-commands")]
GetCommands { client: String },
```

### 1.3 New msg.rs Builders

Functions that emit JSON for `kak-pi msg` subcommands:

- `follow_up(client, message)` — `{"type":"follow-up","message":"...","client":"..."}`
- `set_thinking_level(client, level)` — `{"type":"set-thinking-level","client":"...","level":"..."}`
- `toggle(msg_type, client, enabled)` — `{"type":"...","client":"...","enabled":true/false}`
- `bash_cmd(client, command)` — `{"type":"run-bash","client":"...","command":"..."}`
- `switch_session(client, path)` — `{"type":"switch-session","client":"...","session_path":"..."}`
- `fork_msg(client, entry_id)` — `{"type":"fork","client":"...","entry_id":"..."}` (daemon reads `entry_id` from KakMessage, sends as `entryId` to PI via PiCommand serde rename)
- `set_session_name(client, name)` — `{"type":"set-session-name","client":"...","name":"..."}`

The rest use existing `simple(type, client)`: `cycle-model`, `get-available-models`, `abort-retry`, `abort-bash`, `export-html`, `get-fork-messages`, `get-last-assistant-text`, `get-commands`.

### 1.4 New MsgKind Variants (main.rs)

```rust
FollowUp { client: String, message: String },
SetThinkingLevel { client: String, level: String },
Toggle { #[arg(long = "type")] msg_type: String, client: String, #[arg(long, action = clap::ArgAction::Set)] enabled: bool },
BashCmd { client: String, command: String },
SwitchSession { client: String, #[arg(long = "session-path")] session_path: String },
ForkMsg { client: String, #[arg(long = "entry-id")] entry_id: String },
SessionName { client: String, name: String },
```

### 1.5 Server Response Handlers (server.rs)

New match arms in the `"get_state"` / `"set_model"` response handler block:

**Simple info responses:**
- `"set_thinking_level"` → update `pi_thinking` option
- `"set_auto_compaction"` → update `self.auto_compaction`, show info
- `"set_auto_retry"` → update `self.auto_retry` (new field), show info
- `"export_html"` → show `data.path` via info
- `"bash"` → show `data.output` via info (truncated to 20 lines)
- `"set_session_name"` → show info
- `"get_last_assistant_text"` → send `set-register dquote '{text}'` to Kakoune, show info "copied to register"

**Menu-building responses:**
- `"get_available_models"` → extract `data.models[]`, build `menu` with `"{name} ({provider})"` labels, callbacks invoke `pi-select-model {provider} {model_id}`
- `"get_commands"` → extract `data.commands[]`, build `menu` with `"/{name} — {description}"` labels, callbacks invoke `pi-select-command {name}`
- `"get_fork_messages"` → extract `data.messages[]`, build `menu` with truncated text labels, callbacks invoke `pi-select-fork {entry_id}`
- `"cycle_model"` → update `pi_model`, `pi_provider`, `context_window` from response (same as existing `set_model` handler)

**Session-change responses:**
- `"switch_session"` → call `reset_fifo()`, send `get_state` to refresh statusline
- `"fork"` → call `reset_fifo()`, send `get_state` to refresh statusline

**New server state fields:**
- `auto_retry: bool` (initialized from `get_state` response, though PI doesn't currently expose this — default to `true`)

---

## Phase 2: Extension UI Methods

### 2.1 Editor Method

When PI sends `extension_ui_request` with `method: "editor"`:

1. Daemon sends `edit -scratch *pi-editor*` to Kakoune with the client
2. If `prefill` is present, daemon writes prefill content to the buffer via `execute-keys` or `set-register`/paste
3. Daemon sends `map buffer normal <ret> ': pi-editor-submit {id}<ret>'` to set up the submit key
4. New hidden command `pi-editor-submit` reads the buffer content (`execute-keys '%"ty'`), sends `extension_ui_response` with `value`, deletes the buffer

If the extension has a `timeout`, daemon auto-cancels (sends `cancelled: true` response) after timeout.

### 2.2 Widget Method

When PI sends `extension_ui_request` with `method: "setWidget"`:

- If `widgetLines` is non-empty: show via `info -title {widgetKey} -anchor {placement}` with lines joined by newlines. `aboveEditor` → no anchor (default), `belowEditor` → no anchor.
- If `widgetLines` is empty: dismiss any existing widget for that key.

Requires changing `protocol.rs` `SetWidget.widget_lines` from `Vec<String>` to `Option<Vec<String>>` with `#[serde(default)]`. Empty/null both mean "dismiss". Daemon tracks active widgets by key in a `HashMap<String, String>` to know what to dismiss.

### 2.3 SetTitle Method

Send terminal escape sequence via `kak -p`:
```rust
format!("evaluate-commands -no-hooks %{{ nop %sh{{ printf '\\033]2;{}\\a' }} }}", title)
```

### 2.4 SetEditorText Method

Daemon stores the text. On next `pi-ask`, the KakScript uses `prompt -init '{stored_text}'` to pre-fill. Daemon clears the stored text after use.

Implementation: daemon sends a `set-option global pi_editor_prefill '{text}'` command. The `pi-ask` command checks this option and uses it with `-init` if non-empty, then clears it.

---

## Phase 3: Slash Command System & Session Management

### 3.1 Slash Command Picker (pi-commands)

1. User runs `pi-commands`
2. Daemon sends `get_commands` to PI
3. Response contains `commands[]` with `{name, description, source}`
4. Daemon builds `menu` with items: `"/{name} — {description}"` for each command
5. User picks → `pi-select-command {name}` → daemon sends `prompt` with `"/{name}"` as message
6. PI expands the command (extension commands execute, prompt templates expand, skills invoke)

### 3.2 Fork Picker (pi-fork)

1. User runs `pi-fork`
2. Daemon sends `get_fork_messages` to PI
3. Response contains `messages[]` with `{entryId, text}`
4. Daemon builds `menu` with truncated text previews (first 60 chars of each message)
5. User picks → `pi-select-fork {entry_id}` → daemon sends `fork` with that ID
6. PI responds → daemon calls `reset_fifo()` to start fresh buffer

### 3.3 Session Resume (pi-resume)

1. User runs `pi-resume` → `prompt "Session path: "`
2. User enters `.jsonl` session path
3. Daemon sends `switch_session` with that path
4. PI responds → daemon calls `reset_fifo()`

### 3.4 Session Info (pi-session)

1. User runs `pi-session`
2. Daemon sends `get_session_stats` to PI
3. Response → daemon formats multi-line info popup:
   ```
   Session: {sessionName or sessionId}
   File: {sessionFile}
   Messages: {totalMessages} (↑{userMessages} ↓{assistantMessages})
   Tools: {toolCalls} calls
   Tokens: ↑{input} ↓{output} R{cacheRead}
   Cost: ${cost:.3}
   ```

### 3.5 Copy Last Response (pi-copy)

1. User runs `pi-copy`
2. Daemon sends `get_last_assistant_text` to PI
3. Response → daemon sends `set-register dquote '{escaped_text}'` to Kakoune
4. Shows info "copied to \" register"

### 3.6 Hidden Menu Callback Commands

Defined inside `pi-define-commands`, removed on `pi-remove-commands`:

```kak
define-command -hidden pi-select-model -params 2 %{
  nop %sh{
    kak-pi msg set-model --client "$kak_client" \
      --provider "$1" --model-id "$2" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command -hidden pi-select-fork -params 1 %{
  nop %sh{
    kak-pi msg fork --client "$kak_client" --entry-id "$1" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command -hidden pi-select-command -params 1 %{
  nop %sh{
    kak-pi msg prompt --client "$kak_client" --message "/$1" \
      --file "$kak_buffile" --selection "$kak_selection" \
      --line "$kak_cursor_line" --col "$kak_cursor_column" \
      --language "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command -hidden pi-editor-submit -params 1 %{
  execute-keys '%"ty'
  nop %sh{
    kak-pi msg ui-response --id "$1" --value "$kak_reg_t" --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
  delete-buffer *pi-editor*
}
```

---

## Phase 4: New Kakoune Commands (pi.kak)

All defined inside `pi-define-commands`, removed by `pi-remove-commands`.

### 4.0 Complete New Command List

| Command | Type | Implementation |
|---|---|---|
| `pi-follow-up` | prompt | `prompt "Follow-up: "`, sends `follow-up` message via `kak-pi msg follow-up` |
| `pi-cycle-model` | fire-and-forget | Sends `cycle-model` via `kak-pi msg simple` |
| `pi-models` | fire-and-forget | Sends `get-available-models` via `kak-pi msg simple`, daemon builds menu from response |
| `pi-thinking-level` | prompt | `prompt "Level (off/minimal/low/medium/high/xhigh): "`, sends `set-thinking-level` via `kak-pi msg set-thinking-level` |
| `pi-auto-compaction` | fire-and-forget | Sends `set-auto-compaction` via `kak-pi msg toggle`, daemon toggles internal state |
| `pi-auto-retry` | fire-and-forget | Sends `set-auto-retry` via `kak-pi msg toggle`, daemon toggles internal state |
| `pi-abort-retry` | fire-and-forget | Sends `abort-retry` via `kak-pi msg simple` |
| `pi-bash` | prompt | `prompt "$ "`, sends `run-bash` via `kak-pi msg bash` |
| `pi-abort-bash` | fire-and-forget | Sends `abort-bash` via `kak-pi msg simple` |
| `pi-export` | fire-and-forget | Sends `export-html` via `kak-pi msg simple`, daemon shows path in info |
| `pi-session` | fire-and-forget | Sends `get-stats` + formats as multi-line info popup |
| `pi-fork` | fire-and-forget | Sends `get-fork-messages` via `kak-pi msg simple`, daemon builds menu |
| `pi-resume` | prompt | `prompt "Session: "`, sends `switch-session` via `kak-pi msg switch-session` |
| `pi-copy` | fire-and-forget | Sends `get-last-assistant-text` via `kak-pi msg simple`, daemon copies to register |
| `pi-name` | prompt | `prompt "Name: "`, sends `set-session-name` via `kak-pi msg session-name` |
| `pi-commands` | fire-and-forget | Sends `get-commands` via `kak-pi msg simple`, daemon builds menu |
| `pi-hotkeys` | pure kakscript | Shows key mappings via `info -title "PI Hotkeys"` |

Hidden callback commands (for daemon-generated menus):
- `pi-select-model -params 2` (provider, model_id)
- `pi-select-fork -params 1` (entry_id)
- `pi-select-command -params 1` (command_name)
- `pi-editor-submit -params 1` (ui_request_id)

All new commands added to `pi-remove-commands` cleanup list via `try %{ delete-command pi-X }`.

---

## Phase 5: User Mode & Key Mappings

### 5.1 User Mode Declaration

At top level (outside `pi-define-commands` since `declare-user-mode` can't be undone):

```kak
declare-user-mode pi
```

### 5.2 Mappings (inside pi-define-commands)

```kak
map global pi a ': pi-ask<ret>'              -docstring 'ask'
map global pi s ': pi-steer<ret>'            -docstring 'steer'
map global pi f ': pi-follow-up<ret>'        -docstring 'follow-up'
map global pi c ': pi-compose<ret>'          -docstring 'compose'
map global pi o ': pi-open<ret>'             -docstring 'open buffer'
map global pi q ': pi-abort<ret>'            -docstring 'abort'
map global pi n ': pi-new-session<ret>'      -docstring 'new session'
map global pi m ': pi-models<ret>'           -docstring 'pick model'
map global pi M ': pi-cycle-model<ret>'      -docstring 'cycle model'
map global pi t ': pi-thinking<ret>'         -docstring 'cycle thinking'
map global pi T ': pi-thinking-level<ret>'   -docstring 'set thinking level'
map global pi k ': pi-compact<ret>'          -docstring 'compact'
map global pi / ': pi-commands<ret>'         -docstring 'slash commands'
map global pi b ': pi-bash<ret>'             -docstring 'bash command'
map global pi e ': pi-export<ret>'           -docstring 'export HTML'
map global pi y ': pi-copy<ret>'             -docstring 'copy last response'
map global pi i ': pi-session<ret>'          -docstring 'session info'
map global pi N ': pi-name<ret>'             -docstring 'name session'
map global pi F ': pi-fork<ret>'             -docstring 'fork'
map global pi r ': pi-resume<ret>'           -docstring 'resume session'
map global pi S ': pi-stats<ret>'            -docstring 'refresh stats'
map global pi x ': pi-stop<ret>'             -docstring 'stop'
map global pi ? ': pi-hotkeys<ret>'          -docstring 'show hotkeys'
```

### 5.3 Cleanup (pi-remove-commands)

```kak
evaluate-commands %sh{
  for key in a s f c o q n m M t T k / b e y i N F r S x ?; do
    printf "unmap global pi %s\n" "$key"
  done
}
```

### 5.4 pi-hotkeys Command

Pure kakscript — shows key mappings via `info -title "PI Hotkeys"`.

---

## File Change Summary

| File | Growth | What changes |
|---|---|---|
| `src/pi/protocol.rs` | +80 lines | ~13 new `PiCommand` variants |
| `src/kakoune/socket.rs` | +90 lines | ~16 new `KakMessage` variants + tests |
| `src/pi/protocol.rs` (SetWidget fix) | ~2 lines | Change `widget_lines: Vec<String>` to `Option<Vec<String>>` |
| `src/server.rs` | +250 lines | New `handle_kak_message_static` arms, new response handlers, menu builders |
| `src/msg.rs` | +65 lines | ~7 new builder functions + tests |
| `src/main.rs` | +65 lines | ~7 new `MsgKind` variants + handler arms |
| `src/kakoune/session.rs` | +25 lines | `build_set_register`, `build_terminal_title` |
| `rc/pi.kak` | +200 lines | 17 new commands, 4 hidden callbacks, user mode, 22 mappings, cleanup |

Total: ~785 new lines. No file exceeds 1500 lines. No new files.

---

## New Kakoune Option

```kak
declare-option -hidden str pi_editor_prefill ""
```

Used by `set_editor_text` UI method. `pi-ask` checks this and uses `-init` if non-empty.

---

## Testing Strategy

- Unit tests for all new `msg.rs` builders (special chars, edge cases)
- Unit tests for all new `KakMessage` deserialization variants
- Unit tests for all new `PiCommand` serialization variants
- Verify `cargo run -- init | grep -c 'define-command pi-'` matches expected count
- Verify `cargo run -- msg <subcommand>` produces valid JSON for each new subcommand
- Manual smoke test in Kakoune: `pi-start`, `pi-models`, `pi-commands`, `pi-fork`, `pi-copy`
