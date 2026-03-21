# Full PI Parity — Plan 1: Commands & KakScript

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add all missing RPC command types, msg builders, CLI subcommands, and Kakoune commands to achieve full PI feature parity.

**Architecture:** Extend existing enums/functions following the established pattern: `PiCommand` variant → `KakMessage` variant → `msg.rs` builder → `MsgKind` CLI variant → `pi-*` Kakoune command. Server handlers are deferred to Plan 2.

**Tech Stack:** Rust (serde, clap, serde_json), KakScript

**Spec:** `docs/superpowers/specs/2026-03-21-full-pi-parity-design.md`

---

### Task 1: Add new PiCommand variants to protocol.rs

**Files:**
- Modify: `src/pi/protocol.rs:10-60`

- [ ] **Step 1: Add new variants to PiCommand enum**

After the existing `ExtensionUiResponse` variant (line 59), add:

```rust
    #[serde(rename = "cycle_model")]
    CycleModel,
    #[serde(rename = "get_available_models")]
    GetAvailableModels,
    #[serde(rename = "set_thinking_level")]
    SetThinkingLevel {
        level: String,
    },
    #[serde(rename = "set_auto_compaction")]
    SetAutoCompaction {
        enabled: bool,
    },
    #[serde(rename = "set_auto_retry")]
    SetAutoRetry {
        enabled: bool,
    },
    #[serde(rename = "abort_retry")]
    AbortRetry,
    Bash {
        command: String,
    },
    #[serde(rename = "abort_bash")]
    AbortBash,
    #[serde(rename = "export_html")]
    ExportHtml {
        #[serde(rename = "outputPath", skip_serializing_if = "Option::is_none")]
        output_path: Option<String>,
    },
    #[serde(rename = "switch_session")]
    SwitchSession {
        #[serde(rename = "sessionPath")]
        session_path: String,
    },
    Fork {
        #[serde(rename = "entryId")]
        entry_id: String,
    },
    #[serde(rename = "get_fork_messages")]
    GetForkMessages,
    #[serde(rename = "get_last_assistant_text")]
    GetLastAssistantText,
    #[serde(rename = "set_session_name")]
    SetSessionName {
        name: String,
    },
    #[serde(rename = "get_commands")]
    GetCommands,
```

- [ ] **Step 2: Write serialization tests**

Add to the existing `mod tests` block at the end of `protocol.rs`:

```rust
    #[test]
    fn serialize_cycle_model() {
        let cmd = PiCommand::CycleModel;
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "cycle_model");
    }

    #[test]
    fn serialize_set_thinking_level() {
        let cmd = PiCommand::SetThinkingLevel { level: "high".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "set_thinking_level");
        assert_eq!(v["level"], "high");
    }

    #[test]
    fn serialize_set_auto_compaction() {
        let cmd = PiCommand::SetAutoCompaction { enabled: false };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "set_auto_compaction");
        assert_eq!(v["enabled"], false);
    }

    #[test]
    fn serialize_bash() {
        let cmd = PiCommand::Bash { command: "ls -la".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "bash");
        assert_eq!(v["command"], "ls -la");
    }

    #[test]
    fn serialize_export_html() {
        let cmd = PiCommand::ExportHtml { output_path: Some("/tmp/out.html".into()) };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "export_html");
        assert_eq!(v["outputPath"], "/tmp/out.html");
    }

    #[test]
    fn serialize_export_html_no_path() {
        let cmd = PiCommand::ExportHtml { output_path: None };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "export_html");
        assert!(v.get("outputPath").is_none());
    }

    #[test]
    fn serialize_switch_session() {
        let cmd = PiCommand::SwitchSession { session_path: "/tmp/s.jsonl".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "switch_session");
        assert_eq!(v["sessionPath"], "/tmp/s.jsonl");
    }

    #[test]
    fn serialize_fork() {
        let cmd = PiCommand::Fork { entry_id: "abc123".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "fork");
        assert_eq!(v["entryId"], "abc123");
    }

    #[test]
    fn serialize_set_session_name() {
        let cmd = PiCommand::SetSessionName { name: "my session".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "set_session_name");
        assert_eq!(v["name"], "my session");
    }

    #[test]
    fn serialize_get_commands() {
        let cmd = PiCommand::GetCommands;
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "get_commands");
    }

    #[test]
    fn serialize_get_available_models() {
        let cmd = PiCommand::GetAvailableModels;
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "get_available_models");
    }

    #[test]
    fn serialize_get_fork_messages() {
        let cmd = PiCommand::GetForkMessages;
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "get_fork_messages");
    }

    #[test]
    fn serialize_get_last_assistant_text() {
        let cmd = PiCommand::GetLastAssistantText;
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "get_last_assistant_text");
    }
```

- [ ] **Step 3: Run tests**

Run: `cargo test`
Expected: All pass (existing 62 + 13 new = 75).

- [ ] **Step 4: Commit**

```bash
git add src/pi/protocol.rs
git commit -m "feat: add all missing PiCommand variants for full PI parity"
```

---

### Task 2: Add new KakMessage variants to socket.rs

**Files:**
- Modify: `src/kakoune/socket.rs:27-78`

- [ ] **Step 1: Add new variants to KakMessage enum**

After the existing `Shutdown` variant (line 75-77), add:

```rust
    #[serde(rename = "follow-up")]
    FollowUp {
        message: String,
        client: String,
    },
    #[serde(rename = "cycle-model")]
    CycleModel {
        client: String,
    },
    #[serde(rename = "get-available-models")]
    GetAvailableModels {
        client: String,
    },
    #[serde(rename = "set-thinking-level")]
    SetThinkingLevel {
        client: String,
        level: String,
    },
    #[serde(rename = "toggle-auto-compaction")]
    ToggleAutoCompaction {
        client: String,
    },
    #[serde(rename = "toggle-auto-retry")]
    ToggleAutoRetry {
        client: String,
    },
    #[serde(rename = "abort-retry")]
    AbortRetry {
        client: String,
    },
    #[serde(rename = "run-bash")]
    RunBash {
        client: String,
        command: String,
    },
    #[serde(rename = "abort-bash")]
    AbortBash {
        client: String,
    },
    #[serde(rename = "export-html")]
    ExportHtml {
        client: String,
    },
    #[serde(rename = "switch-session")]
    SwitchSession {
        client: String,
        #[serde(rename = "session_path")]
        session_path: String,
    },
    #[serde(rename = "fork")]
    ForkConversation {
        client: String,
        #[serde(rename = "entry_id")]
        entry_id: String,
    },
    #[serde(rename = "get-fork-messages")]
    GetForkMessages {
        client: String,
    },
    #[serde(rename = "get-last-assistant-text")]
    GetLastAssistantText {
        client: String,
    },
    #[serde(rename = "set-session-name")]
    SetSessionName {
        client: String,
        name: String,
    },
    #[serde(rename = "get-commands")]
    GetCommands {
        client: String,
    },
```

- [ ] **Step 2: Write deserialization tests**

Add to the existing `mod tests` block:

```rust
    #[test]
    fn test_parse_follow_up() {
        let json = r#"{"type":"follow-up","message":"then what?","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::FollowUp { message, client } => {
                assert_eq!(message, "then what?");
                assert_eq!(client, "c1");
            }
            _ => panic!("expected FollowUp"),
        }
    }

    #[test]
    fn test_parse_cycle_model() {
        let json = r#"{"type":"cycle-model","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::CycleModel { client } => assert_eq!(client, "c1"),
            _ => panic!("expected CycleModel"),
        }
    }

    #[test]
    fn test_parse_set_thinking_level() {
        let json = r#"{"type":"set-thinking-level","client":"c1","level":"high"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::SetThinkingLevel { client, level } => {
                assert_eq!(client, "c1");
                assert_eq!(level, "high");
            }
            _ => panic!("expected SetThinkingLevel"),
        }
    }

    #[test]
    fn test_parse_toggle_auto_compaction() {
        let json = r#"{"type":"toggle-auto-compaction","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::ToggleAutoCompaction { client } => assert_eq!(client, "c1"),
            _ => panic!("expected ToggleAutoCompaction"),
        }
    }

    #[test]
    fn test_parse_run_bash() {
        let json = r#"{"type":"run-bash","client":"c1","command":"ls -la"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::RunBash { command, .. } => assert_eq!(command, "ls -la"),
            _ => panic!("expected RunBash"),
        }
    }

    #[test]
    fn test_parse_switch_session() {
        let json = r#"{"type":"switch-session","client":"c1","session_path":"/tmp/s.jsonl"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::SwitchSession { session_path, .. } => assert_eq!(session_path, "/tmp/s.jsonl"),
            _ => panic!("expected SwitchSession"),
        }
    }

    #[test]
    fn test_parse_fork() {
        let json = r#"{"type":"fork","client":"c1","entry_id":"abc123"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::ForkConversation { entry_id, .. } => assert_eq!(entry_id, "abc123"),
            _ => panic!("expected ForkConversation"),
        }
    }

    #[test]
    fn test_parse_set_session_name() {
        let json = r#"{"type":"set-session-name","client":"c1","name":"my session"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::SetSessionName { name, .. } => assert_eq!(name, "my session"),
            _ => panic!("expected SetSessionName"),
        }
    }

    #[test]
    fn test_parse_get_commands() {
        let json = r#"{"type":"get-commands","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::GetCommands { client } => assert_eq!(client, "c1"),
            _ => panic!("expected GetCommands"),
        }
    }
```

- [ ] **Step 3: Run tests**

Run: `cargo test`
Expected: All pass (75 + 9 new = 84).

- [ ] **Step 4: Commit**

```bash
git add src/kakoune/socket.rs
git commit -m "feat: add all missing KakMessage variants for PI parity"
```

---

### Task 3: Add new msg.rs builders and MsgKind variants

**Files:**
- Modify: `src/msg.rs`
- Modify: `src/main.rs`

- [ ] **Step 1: Add new builder functions to msg.rs**

Add before the `#[cfg(test)]` block:

```rust
pub fn follow_up(client: &str, message: &str) -> String {
    json!({ "type": "follow-up", "message": message, "client": client }).to_string()
}

pub fn set_thinking_level(client: &str, level: &str) -> String {
    json!({ "type": "set-thinking-level", "client": client, "level": level }).to_string()
}

pub fn bash_cmd(client: &str, command: &str) -> String {
    json!({ "type": "run-bash", "client": client, "command": command }).to_string()
}

pub fn switch_session(client: &str, session_path: &str) -> String {
    json!({ "type": "switch-session", "client": client, "session_path": session_path }).to_string()
}

pub fn fork_msg(client: &str, entry_id: &str) -> String {
    json!({ "type": "fork", "client": client, "entry_id": entry_id }).to_string()
}

pub fn set_session_name(client: &str, name: &str) -> String {
    json!({ "type": "set-session-name", "client": client, "name": name }).to_string()
}
```

- [ ] **Step 2: Add tests for new builders**

Add to the existing `mod tests` block in `msg.rs`:

```rust
    #[test]
    fn test_follow_up() {
        let json = follow_up("c1", "then what?");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "follow-up");
        assert_eq!(parsed["message"], "then what?");
    }

    #[test]
    fn test_set_thinking_level() {
        let json = set_thinking_level("c1", "high");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "set-thinking-level");
        assert_eq!(parsed["level"], "high");
    }

    #[test]
    fn test_bash_cmd() {
        let json = bash_cmd("c1", "echo \"hello world\"");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "run-bash");
        assert_eq!(parsed["command"], "echo \"hello world\"");
    }

    #[test]
    fn test_switch_session() {
        let json = switch_session("c1", "/tmp/session.jsonl");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "switch-session");
        assert_eq!(parsed["session_path"], "/tmp/session.jsonl");
    }

    #[test]
    fn test_fork_msg() {
        let json = fork_msg("c1", "entry-abc");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "fork");
        assert_eq!(parsed["entry_id"], "entry-abc");
    }

    #[test]
    fn test_set_session_name() {
        let json = set_session_name("c1", "my project");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "set-session-name");
        assert_eq!(parsed["name"], "my project");
    }
```

- [ ] **Step 3: Add new MsgKind variants to main.rs**

Add after the existing `UiConfirm` variant in the `MsgKind` enum:

```rust
    /// Follow-up message (queued for after agent finishes)
    FollowUp {
        #[arg(long)] client: String,
        #[arg(long)] message: String,
    },
    /// Set thinking level
    SetThinkingLevel {
        #[arg(long)] client: String,
        #[arg(long)] level: String,
    },
    /// Run bash command via PI
    BashCmd {
        #[arg(long)] client: String,
        #[arg(long)] command: String,
    },
    /// Switch to different session
    SwitchSession {
        #[arg(long)] client: String,
        #[arg(long = "session-path")] session_path: String,
    },
    /// Fork conversation from entry
    ForkMsg {
        #[arg(long)] client: String,
        #[arg(long = "entry-id")] entry_id: String,
    },
    /// Set session display name
    SessionName {
        #[arg(long)] client: String,
        #[arg(long)] name: String,
    },
```

- [ ] **Step 4: Add handler arms in main.rs**

In the `Commands::Msg { kind }` match block, add after the `MsgKind::UiConfirm` arm:

```rust
                MsgKind::FollowUp { client, message } =>
                    msg::follow_up(&client, &message),
                MsgKind::SetThinkingLevel { client, level } =>
                    msg::set_thinking_level(&client, &level),
                MsgKind::BashCmd { client, command } =>
                    msg::bash_cmd(&client, &command),
                MsgKind::SwitchSession { client, session_path } =>
                    msg::switch_session(&client, &session_path),
                MsgKind::ForkMsg { client, entry_id } =>
                    msg::fork_msg(&client, &entry_id),
                MsgKind::SessionName { client, name } =>
                    msg::set_session_name(&client, &name),
```

- [ ] **Step 5: Run tests**

Run: `cargo test`
Expected: All pass (84 + 6 new = 90).

- [ ] **Step 6: Verify CLI works**

Run these commands and verify valid JSON output:

```bash
cargo run 2>/dev/null -- msg follow-up --client c1 --message "then what"
cargo run 2>/dev/null -- msg set-thinking-level --client c1 --level high
cargo run 2>/dev/null -- msg bash-cmd --client c1 --command "ls -la"
cargo run 2>/dev/null -- msg switch-session --client c1 --session-path /tmp/s.jsonl
cargo run 2>/dev/null -- msg fork-msg --client c1 --entry-id abc123
cargo run 2>/dev/null -- msg session-name --client c1 --name "my project"
cargo run 2>/dev/null -- msg simple --type cycle-model --client c1
cargo run 2>/dev/null -- msg simple --type get-available-models --client c1
cargo run 2>/dev/null -- msg simple --type get-commands --client c1
cargo run 2>/dev/null -- msg simple --type get-fork-messages --client c1
cargo run 2>/dev/null -- msg simple --type get-last-assistant-text --client c1
cargo run 2>/dev/null -- msg simple --type export-html --client c1
cargo run 2>/dev/null -- msg simple --type abort-retry --client c1
cargo run 2>/dev/null -- msg simple --type abort-bash --client c1
```

Expected: Each outputs a valid JSON line.

- [ ] **Step 7: Commit**

```bash
git add src/msg.rs src/main.rs
git commit -m "feat: add msg builders and CLI subcommands for all new PI commands"
```

---

### Task 4: Add new Kakoune commands to pi.kak

**Files:**
- Modify: `rc/pi.kak`

- [ ] **Step 1: Add declare-user-mode pi at top level**

After the `hook -always global KakEnd` block (line 98), add:

```kak
declare-user-mode pi
```

- [ ] **Step 2: Add new option for editor prefill**

After the existing `declare-option` block (line 11), add:

```kak
declare-option -hidden str pi_editor_prefill ""
```

- [ ] **Step 3: Add new commands inside pi-define-commands**

Inside `pi-define-commands`, after the existing `pi-reload` command (line 232) and before the state hooks, add all new commands:

```kak
  define-command pi-follow-up -docstring 'Queue follow-up message for after agent finishes' %{
    prompt "Follow-up: " %{
      nop %sh{
        kak-pi msg follow-up --client "$kak_client" --message "$kak_text" \
          | kak-pi send --session "$kak_session" --stdin &
      }
    }
  }

  define-command pi-cycle-model -docstring 'Cycle to next available model' %{
    nop %sh{
      kak-pi msg simple --type cycle-model --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-models -docstring 'Pick model from available models' %{
    nop %sh{
      kak-pi msg simple --type get-available-models --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-thinking-level -docstring 'Set thinking level' %{
    prompt "Level (off/minimal/low/medium/high/xhigh): " %{
      nop %sh{
        kak-pi msg set-thinking-level --client "$kak_client" --level "$kak_text" \
          | kak-pi send --session "$kak_session" --stdin &
      }
    }
  }

  define-command pi-auto-compaction -docstring 'Toggle auto-compaction' %{
    nop %sh{
      kak-pi msg simple --type toggle-auto-compaction --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-auto-retry -docstring 'Toggle auto-retry' %{
    nop %sh{
      kak-pi msg simple --type toggle-auto-retry --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  # Note: These send toggle-auto-compaction/toggle-auto-retry KakMessage types.
  # The daemon handles them by flipping its internal boolean and sending
  # PiCommand::SetAutoCompaction/SetAutoRetry with the new value to PI.

  define-command pi-abort-retry -docstring 'Abort current retry' %{
    nop %sh{
      kak-pi msg simple --type abort-retry --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-bash -docstring 'Run bash command via PI (tracked in session)' %{
    prompt "$ " %{
      nop %sh{
        kak-pi msg bash-cmd --client "$kak_client" --command "$kak_text" \
          | kak-pi send --session "$kak_session" --stdin &
      }
    }
  }

  define-command pi-abort-bash -docstring 'Abort running bash command' %{
    nop %sh{
      kak-pi msg simple --type abort-bash --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-export -docstring 'Export session to HTML' %{
    nop %sh{
      kak-pi msg simple --type export-html --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-session -docstring 'Show session info and stats' %{
    nop %sh{
      kak-pi msg simple --type get-stats --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-fork -docstring 'Fork conversation from previous message' %{
    nop %sh{
      kak-pi msg simple --type get-fork-messages --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-resume -docstring 'Resume a different session' %{
    prompt "Session path: " %{
      nop %sh{
        kak-pi msg switch-session --client "$kak_client" \
          --session-path "$kak_text" \
          | kak-pi send --session "$kak_session" --stdin &
      }
    }
  }

  define-command pi-copy -docstring 'Copy last PI response to register' %{
    nop %sh{
      kak-pi msg simple --type get-last-assistant-text --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-name -docstring 'Set session display name' %{
    prompt "Name: " %{
      nop %sh{
        kak-pi msg session-name --client "$kak_client" --name "$kak_text" \
          | kak-pi send --session "$kak_session" --stdin &
      }
    }
  }

  define-command pi-commands -docstring 'Pick and run a slash command' %{
    nop %sh{
      kak-pi msg simple --type get-commands --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-hotkeys -docstring 'Show PI key mappings' %{
    info -title "PI Hotkeys" "a  ask          m  pick model    /  slash commands
s  steer         M  cycle model   b  bash command
f  follow-up     t  cycle think   e  export HTML
c  compose       T  set think     y  copy response
o  open buffer   k  compact       i  session info
q  abort         n  new session   N  name session
F  fork          r  resume        S  refresh stats
x  stop          ?  this help"
  }
```

- [ ] **Step 4: Add hidden menu callback commands**

After the new commands, still inside `pi-define-commands`:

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
      kak-pi msg fork-msg --client "$kak_client" --entry-id "$1" \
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

- [ ] **Step 5: Add user mode mappings inside pi-define-commands**

After the hidden commands, still inside `pi-define-commands`:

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

- [ ] **Step 6: Update pi-remove-commands**

Add new commands to the cleanup block. After the existing `remove-hooks global pi-state` line, add before the existing `try %{ delete-command ... }` lines:

```kak
  evaluate-commands %sh{
    for key in a s f c o q n m M t T k / b e y i N F r S x ?; do
      printf "unmap global pi %s\n" "$key"
    done
  }
  try %{ delete-command pi-follow-up }
  try %{ delete-command pi-cycle-model }
  try %{ delete-command pi-models }
  try %{ delete-command pi-thinking-level }
  try %{ delete-command pi-auto-compaction }
  try %{ delete-command pi-auto-retry }
  try %{ delete-command pi-abort-retry }
  try %{ delete-command pi-bash }
  try %{ delete-command pi-abort-bash }
  try %{ delete-command pi-export }
  try %{ delete-command pi-session }
  try %{ delete-command pi-fork }
  try %{ delete-command pi-resume }
  try %{ delete-command pi-copy }
  try %{ delete-command pi-name }
  try %{ delete-command pi-commands }
  try %{ delete-command pi-hotkeys }
  try %{ delete-command pi-select-model }
  try %{ delete-command pi-select-fork }
  try %{ delete-command pi-select-command }
  try %{ delete-command pi-editor-submit }
```

- [ ] **Step 7: Verify command count**

Run: `cargo run 2>/dev/null -- init | grep -c 'define-command'`

Expected: Count should include all existing + 21 new commands (17 public + 4 hidden).

- [ ] **Step 8: Verify no printf JSON remains**

Run: `cargo run 2>/dev/null -- init | grep -c 'printf.*type'`
Expected: 0

- [ ] **Step 9: Run all tests**

Run: `cargo test`
Expected: All pass.

- [ ] **Step 10: Commit**

```bash
git add rc/pi.kak
git commit -m "feat: add all new pi-* commands, user mode, and key mappings"
```

---

### Task 5: Add build_set_register and build_terminal_title to session.rs

**Files:**
- Modify: `src/kakoune/session.rs`

- [ ] **Step 1: Add build_set_register method**

After the existing `build_prompt` method:

```rust
    /// Build a command to set a Kakoune register.
    pub fn build_set_register(&self, reg: &str, content: &str) -> String {
        let escaped_content = kak_escape(content);
        format!("evaluate-commands -no-hooks %{{ set-register {reg} {escaped_content} }}")
    }

    /// Build a command to set the terminal title via escape sequence.
    pub fn build_terminal_title(&self, title: &str) -> String {
        let escaped = title.replace('\\', "\\\\").replace('\'', "");
        format!("evaluate-commands -no-hooks %{{ nop %sh{{ printf '\\033]2;{escaped}\\a' }} }}")
    }
```

- [ ] **Step 2: Add tests**

Add to the existing `mod tests` block:

```rust
    #[test]
    fn test_set_register_command() {
        let session = KakSession::new("test-session");
        let cmd = session.build_set_register("dquote", "hello world");
        assert!(cmd.contains("set-register dquote"));
        assert!(cmd.contains("-no-hooks"));
    }

    #[test]
    fn test_terminal_title_command() {
        let session = KakSession::new("test-session");
        let cmd = session.build_terminal_title("PI - my session");
        assert!(cmd.contains("033]2;"));
        assert!(cmd.contains("PI - my session"));
    }
```

- [ ] **Step 3: Run tests**

Run: `cargo test`
Expected: All pass (90 + 2 = 92).

- [ ] **Step 4: Commit**

```bash
git add src/kakoune/session.rs
git commit -m "feat: add build_set_register and build_terminal_title helpers"
```

---

## What's Next

**Plan 2: Server Handlers** — Add `handle_kak_message_static` match arms for all new `KakMessage` variants, and response handlers in `handle_pi_event` for menu builders (`get_available_models`, `get_commands`, `get_fork_messages`), info displays (`export_html`, `bash`, `get_last_assistant_text`), and session changes (`switch_session`, `fork`).

**Plan 3: Extension UI** — Handle `editor`, `setWidget`, `setTitle`, `set_editor_text` UI methods. Fix `SetWidget.widget_lines` to be `Option<Vec<String>>`.
