# KakScript Hygiene & Integration Fixes

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix 6 issues found during audit against kak-tree-sitter and kakoune-lsp patterns: hook hygiene, `-no-hooks` wrapping, JSON escaping safety, and graceful shutdown robustness.

**Architecture:** All daemon→Kakoune commands wrapped in `evaluate-commands -no-hooks` (added inside each `build_*` method). State hooks moved behind daemon lifecycle. JSON construction moved from shell `sed` to Rust binary via new `kak-pi msg` subcommands. KakEnd hook gets `-always` flag.

**Tech Stack:** Rust (clap, serde_json), KakScript

---

### Task 1: Add `-always` to KakEnd hook

**Files:**
- Modify: `rc/pi.kak:91`

- [ ] **Step 1: Fix the KakEnd hook**

Change line 91 from:
```kak
hook global KakEnd .* %{
```
to:
```kak
hook -always global KakEnd .* %{
```

- [ ] **Step 2: Verify syntax**

Run: `cargo run -- init | grep -A3 'KakEnd'`
Expected: Shows `-always` flag in output.

- [ ] **Step 3: Commit**

```bash
git add rc/pi.kak
git commit -m "fix: add -always to KakEnd hook to prevent orphaned daemons"
```

---

### Task 2: Group hooks + move state hooks into daemon lifecycle

State hooks (NormalIdle, InsertIdle, FocusIn) currently run always, spawning `kak-pi send` even without a daemon. Buffer hooks (BufCreate, WinDisplay) are ungrouped. Fix both.

This task only restructures hook locations and adds groups. The hook *content* (JSON construction) will be rewritten in Task 5.

**Files:**
- Modify: `rc/pi.kak`

- [ ] **Step 1: Group buffer setup hooks**

Add `-group pi` to the BufCreate and both WinDisplay hooks (lines 29, 37, 49):
```kak
hook -group pi global BufCreate \*pi\* %{
```
```kak
hook -group pi global WinDisplay \*pi\* %{
```
```kak
hook -group pi global WinDisplay (?!\*pi\*).* %{
```

- [ ] **Step 2: Move state hooks into pi-define-commands**

Delete the three hooks at lines 368-400 (NormalIdle, InsertIdle, FocusIn) from the global scope. Re-add them inside `pi-define-commands` after the last `define-command`, with `-group pi-state`. Keep the existing sed-based JSON for now (Task 5 rewrites them):

```kak
  hook -group pi-state global NormalIdle .* %{
    evaluate-commands %sh{
      escaped_sel=$(printf '%s' "$kak_selection" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
      escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
      printf '{"type":"state","client":"%s","file":"%s","selection":"%s","cursor":{"line":%s,"col":%s},"language":"%s"}' \
        "$kak_client" "$escaped_file" "$escaped_sel" \
        "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  hook -group pi-state global InsertIdle .* %{
    evaluate-commands %sh{
      escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
      printf '{"type":"state","client":"%s","file":"%s","selection":"","cursor":{"line":%s,"col":%s},"language":"%s"}' \
        "$kak_client" "$escaped_file" \
        "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  hook -group pi-state global FocusIn .* %{
    evaluate-commands %sh{
      escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
      printf '{"type":"state","client":"%s","file":"%s","selection":"","cursor":{"line":%s,"col":%s},"language":"%s"}' \
        "$kak_client" "$escaped_file" \
        "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
```

- [ ] **Step 3: Add hook cleanup to pi-remove-commands**

Add at the start of `pi-remove-commands`:
```kak
  remove-hooks global pi-state
```

- [ ] **Step 4: Verify**

Run: `cargo run -- init | grep -c 'pi-state'`
Expected: 4 (3 registrations + 1 remove)

- [ ] **Step 5: Commit**

```bash
git add rc/pi.kak
git commit -m "fix: group hooks, move state hooks behind daemon lifecycle"
```

---

### Task 3: Wrap daemon→Kakoune commands in `-no-hooks`

All commands sent via `kak -p` should use `evaluate-commands -no-hooks` to prevent hook recursion. Instead of wrapping in `send()` (which has delimiter issues), add `-no-hooks` inside each `build_*` method.

**Files:**
- Modify: `src/kakoune/session.rs`

- [ ] **Step 1: Add -no-hooks to all build_ methods**

Every `build_*` method that uses `evaluate-commands` should use `evaluate-commands -no-hooks`. Update:

`build_edit_fifo`:
```rust
format!(
    "evaluate-commands -no-hooks -client {escaped_client} %{{ edit -fifo {escaped_fifo} -scroll {escaped_buffer}; set-option buffer filetype markdown }}"
)
```

`build_info`:
```rust
format!(
    "evaluate-commands -no-hooks -client {escaped_client} %{{ info -title {escaped_title} {escaped_message} }}"
)
```

`build_set_option` — this one doesn't use `evaluate-commands`, so wrap it:
```rust
format!("evaluate-commands -no-hooks %{{ set-option global {name} {escaped_value} }}")
```

`build_edit_scratch`:
```rust
format!(
    "evaluate-commands -no-hooks -client {escaped_client} %{{ edit -scratch {escaped_buffer} }}"
)
```

`build_edit_scratch_with_filetype`:
```rust
format!(
    "evaluate-commands -no-hooks -client {escaped_client} %{{ edit -scratch {escaped_buffer}; set-option buffer filetype {filetype} }}"
)
```

`build_edit_file`:
```rust
format!(
    "evaluate-commands -no-hooks -client {escaped_client} %{{ edit {escaped_path} }}"
)
```

`build_reload_buffer`:
```rust
format!(
    "evaluate-commands -no-hooks -buffer {escaped_path} %{{ edit! %val{{buffile}} }}"
)
```

`build_menu`:
```rust
format!(
    "evaluate-commands -no-hooks -client {escaped_client} %{{ menu {menu_items} }}"
)
```

`build_prompt`:
```rust
format!(
    "evaluate-commands -no-hooks -client {escaped_client} %{{ prompt {escaped_prompt} {escaped_on_accept} }}"
)
```

- [ ] **Step 2: Update tests**

Update test assertions that check for `evaluate-commands -client` to check for `evaluate-commands -no-hooks -client` instead. The existing test assertions use `contains("info")`, `contains("set-option")` etc. which should still pass.

- [ ] **Step 3: Run tests**

Run: `cargo test`
Expected: All pass.

- [ ] **Step 4: Also handle bare commands sent via kak.send()**

Check `server.rs` for any `kak.send()` calls that pass raw commands not built by `build_*` methods:

Line 246-247: `kak.send("try %{ delete-buffer *pi* }")` — wrap this:
```rust
let del_cmd = "evaluate-commands -no-hooks %{ try %{ delete-buffer *pi* } }";
```

- [ ] **Step 5: Commit**

```bash
git add src/kakoune/session.rs src/server.rs
git commit -m "fix: wrap all daemon commands in evaluate-commands -no-hooks"
```

---

### Task 4: Add `kak-pi msg` subcommands for safe JSON construction

The shell-based `sed` JSON escaping is fragile — backslash-quote sequences in selections can break JSON. Add `kak-pi msg` subcommands that take arguments and emit proper JSON via `serde_json`.

Shell passes values to `kak-pi msg` via command-line args (`"$kak_selection"` in double quotes preserves newlines, tabs, etc.). For very large selections that could exceed `ARG_MAX`, this is unlikely in practice since state hooks send at most a few lines of selection context.

**Files:**
- Create: `src/msg.rs`
- Modify: `src/main.rs`

- [ ] **Step 1: Create src/msg.rs with message builders**

```rust
use serde_json::json;

pub fn prompt(client: &str, message: &str, file: &str, selection: &str, line: &str, col: &str, language: &str) -> String {
    json!({
        "type": "prompt",
        "message": message,
        "client": client,
        "context": {
            "file": file,
            "selection": selection,
            "cursor": {
                "line": line.parse::<usize>().unwrap_or(0),
                "col": col.parse::<usize>().unwrap_or(0),
            },
            "language": language,
        }
    }).to_string()
}

pub fn steer(client: &str, message: &str) -> String {
    json!({ "type": "steer", "message": message, "client": client }).to_string()
}

pub fn simple(msg_type: &str, client: &str) -> String {
    json!({ "type": msg_type, "client": client }).to_string()
}

pub fn state(client: &str, file: &str, selection: &str, line: &str, col: &str, language: &str) -> String {
    json!({
        "type": "state",
        "client": client,
        "file": file,
        "selection": selection,
        "cursor": {
            "line": line.parse::<usize>().unwrap_or(0),
            "col": col.parse::<usize>().unwrap_or(0),
        },
        "language": language,
    }).to_string()
}

pub fn set_model(client: &str, provider: &str, model_id: &str) -> String {
    json!({
        "type": "set-model",
        "client": client,
        "provider": provider,
        "model_id": model_id,
    }).to_string()
}

pub fn ui_response(id: &str, client: &str, value: &str) -> String {
    json!({ "type": "ui-response", "id": id, "value": value, "client": client }).to_string()
}

pub fn ui_response_confirm(id: &str, client: &str, confirmed: bool) -> String {
    json!({ "type": "ui-response", "id": id, "confirmed": confirmed, "client": client }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prompt_json_with_special_chars() {
        let json = prompt("c1", "fix \"this\" code", "main.rs", "let x = \"hello\\nworld\";", "5", "3", "rust");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "prompt");
        assert_eq!(parsed["message"], "fix \"this\" code");
        assert_eq!(parsed["context"]["selection"], "let x = \"hello\\nworld\";");
    }

    #[test]
    fn test_state_json() {
        let json = state("c1", "lib.rs", "", "10", "3", "rust");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "state");
        assert_eq!(parsed["cursor"]["line"], 10);
    }

    #[test]
    fn test_simple_json() {
        let json = simple("abort", "c1");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "abort");
    }

    #[test]
    fn test_ui_response_confirm() {
        let json = ui_response_confirm("abc", "c1", true);
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["confirmed"], true);
    }
}
```

- [ ] **Step 2: Add Msg subcommand to main.rs**

Add `mod msg;` at the top.

Add to the `Commands` enum:
```rust
/// Build a JSON message and print to stdout
Msg {
    #[command(subcommand)]
    kind: MsgKind,
},
```

Add `MsgKind` enum:
```rust
#[derive(Subcommand)]
enum MsgKind {
    /// Prompt message with context
    Prompt {
        #[arg(long)] client: String,
        #[arg(long)] message: String,
        #[arg(long, default_value = "")] file: String,
        #[arg(long, default_value = "")] selection: String,
        #[arg(long, default_value = "0")] line: String,
        #[arg(long, default_value = "0")] col: String,
        #[arg(long, default_value = "")] language: String,
    },
    /// Steer message
    Steer {
        #[arg(long)] client: String,
        #[arg(long)] message: String,
    },
    /// Simple message (abort, shutdown, new-session, etc.)
    Simple {
        #[arg(long, name = "type")] msg_type: String,
        #[arg(long)] client: String,
    },
    /// Editor state update
    State {
        #[arg(long)] client: String,
        #[arg(long, default_value = "")] file: String,
        #[arg(long, default_value = "")] selection: String,
        #[arg(long, default_value = "0")] line: String,
        #[arg(long, default_value = "0")] col: String,
        #[arg(long, default_value = "")] language: String,
    },
    /// Set model
    SetModel {
        #[arg(long)] client: String,
        #[arg(long)] provider: String,
        #[arg(long)] model_id: String,
    },
    /// UI response with value
    UiResponse {
        #[arg(long)] id: String,
        #[arg(long)] client: String,
        #[arg(long)] value: String,
    },
    /// UI response with confirmation
    UiConfirm {
        #[arg(long)] id: String,
        #[arg(long)] client: String,
        #[arg(long, action = clap::ArgAction::Set)] confirmed: bool,
    },
}
```

Handle in main:
```rust
Commands::Msg { kind } => {
    let json = match kind {
        MsgKind::Prompt { client, message, file, selection, line, col, language } =>
            msg::prompt(&client, &message, &file, &selection, &line, &col, &language),
        MsgKind::Steer { client, message } =>
            msg::steer(&client, &message),
        MsgKind::Simple { msg_type, client } =>
            msg::simple(&msg_type, &client),
        MsgKind::State { client, file, selection, line, col, language } =>
            msg::state(&client, &file, &selection, &line, &col, &language),
        MsgKind::SetModel { client, provider, model_id } =>
            msg::set_model(&client, &provider, &model_id),
        MsgKind::UiResponse { id, client, value } =>
            msg::ui_response(&id, &client, &value),
        MsgKind::UiConfirm { id, client, confirmed } =>
            msg::ui_response_confirm(&id, &client, confirmed),
    };
    println!("{json}");
}
```

Note: `UiConfirm.confirmed` uses `action = clap::ArgAction::Set` so it accepts `--confirmed true` and `--confirmed false` as values (not just a flag).

- [ ] **Step 3: Run tests**

Run: `cargo test`
Expected: All pass.

- [ ] **Step 4: Commit**

```bash
git add src/msg.rs src/main.rs
git commit -m "feat: add kak-pi msg subcommands for safe JSON construction"
```

---

### Task 5: Update pi.kak to use `kak-pi msg` instead of shell JSON

Replace all `printf '{"type":...}' | sed | kak-pi send` patterns with `kak-pi msg ... | kak-pi send`. Also switch commands that don't need shell output executed to `nop %sh{}`.

**Files:**
- Modify: `rc/pi.kak`

- [ ] **Step 1: Update pi-stop**

```kak
  define-command pi-stop -docstring 'Stop PI daemon' %{
    nop %sh{
      kak-pi msg simple --type shutdown --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
    pi-remove-commands
    echo 'pi: stopped'
  }
```

- [ ] **Step 2: Update pi-ask**

```kak
  define-command pi-ask -docstring 'Prompt for a message and send to PI' %{
    prompt "PI: " %{
      nop %sh{
        kak-pi msg prompt --client "$kak_client" --message "$kak_text" \
          --file "$kak_buffile" --selection "$kak_selection" \
          --line "$kak_cursor_line" --col "$kak_cursor_column" \
          --language "$kak_opt_filetype" \
          | kak-pi send --session "$kak_session" --stdin &
      }
    }
  }
```

- [ ] **Step 3: Update pi-steer**

```kak
  define-command pi-steer -docstring 'Send a steering message to PI' %{
    prompt "Steer: " %{
      nop %sh{
        kak-pi msg steer --client "$kak_client" --message "$kak_text" \
          | kak-pi send --session "$kak_session" --stdin &
      }
    }
  }
```

- [ ] **Step 4: Update pi-abort**

```kak
  define-command pi-abort -docstring 'Abort current PI operation' %{
    nop %sh{
      kak-pi msg simple --type abort --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
```

- [ ] **Step 5: Update pi-new-session, pi-thinking, pi-compact, pi-stats, pi-toggle-thinking**

All follow the `simple` pattern:
```kak
  define-command pi-new-session -docstring 'Start a new PI conversation session' %{
    nop %sh{
      kak-pi msg simple --type new-session --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-thinking -docstring 'Cycle PI thinking level' %{
    nop %sh{
      kak-pi msg simple --type cycle-thinking --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-compact -docstring 'Compact PI conversation context' %{
    nop %sh{
      kak-pi msg simple --type compact --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-stats -docstring 'Refresh token usage and cost in statusline' %{
    nop %sh{
      kak-pi msg simple --type get-stats --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  define-command pi-toggle-thinking -docstring 'Toggle display of PI thinking blocks' %{
    nop %sh{
      kak-pi msg simple --type toggle-thinking --client "$kak_client" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
```

- [ ] **Step 6: Update pi-model**

Replace the fragile nested prompt escaping:
```kak
  define-command pi-model -docstring 'Set PI model (provider + model ID)' %{
    prompt "Provider: " %{
      evaluate-commands -save-regs p %{
        set-register p %val{text}
        prompt "Model ID: " %{
          nop %sh{
            kak-pi msg set-model --client "$kak_client" \
              --provider "$kak_reg_p" --model_id "$kak_text" \
              | kak-pi send --session "$kak_session" --stdin &
          }
        }
      }
    }
  }
```

- [ ] **Step 7: Update pi-send-compose**

```kak
define-command -hidden pi-send-compose %{
  execute-keys '%"ty'
  nop %sh{
    kak-pi msg prompt --client "$kak_client" --message "$kak_reg_t" \
      --file "$kak_buffile" --selection "$kak_selection" \
      --line "$kak_cursor_line" --col "$kak_cursor_column" \
      --language "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
  delete-buffer *pi-input*
}
```

- [ ] **Step 8: Update pi-send-with-action**

```kak
define-command -hidden pi-send-with-action -params 1 %{
  nop %sh{
    kak-pi msg prompt --client "$kak_client" --message "$1" \
      --file "$kak_buffile" --selection "$kak_selection" \
      --line "$kak_cursor_line" --col "$kak_cursor_column" \
      --language "$kak_opt_filetype" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}
```

- [ ] **Step 9: Update pi-ui-respond and pi-ui-respond-confirm**

```kak
define-command -hidden pi-ui-respond -params 2 %{
  nop %sh{
    kak-pi msg ui-response --id "$1" --value "$2" --client "$kak_client" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}

define-command -hidden pi-ui-respond-confirm -params 2 %{
  nop %sh{
    case "$2" in
      y|Y|yes|Yes|YES) confirmed=true ;;
      *) confirmed=false ;;
    esac
    kak-pi msg ui-confirm --id "$1" --client "$kak_client" --confirmed "$confirmed" \
      | kak-pi send --session "$kak_session" --stdin &
  }
}
```

- [ ] **Step 10: Update state hooks** (the ones moved in Task 2)

```kak
  hook -group pi-state global NormalIdle .* %{
    nop %sh{
      kak-pi msg state --client "$kak_client" --file "$kak_buffile" \
        --selection "$kak_selection" --line "$kak_cursor_line" \
        --col "$kak_cursor_column" --language "$kak_opt_filetype" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  hook -group pi-state global InsertIdle .* %{
    nop %sh{
      kak-pi msg state --client "$kak_client" --file "$kak_buffile" \
        --line "$kak_cursor_line" --col "$kak_cursor_column" \
        --language "$kak_opt_filetype" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }

  hook -group pi-state global FocusIn .* %{
    nop %sh{
      kak-pi msg state --client "$kak_client" --file "$kak_buffile" \
        --line "$kak_cursor_line" --col "$kak_cursor_column" \
        --language "$kak_opt_filetype" \
        | kak-pi send --session "$kak_session" --stdin &
    }
  }
```

- [ ] **Step 11: Verify no sed-based JSON patterns remain**

Run: `cargo run -- init | grep -c 'printf.*type'`
Expected: 0

- [ ] **Step 12: Audit remaining evaluate-commands %sh{} usage**

Run: `cargo run -- init | grep -n 'evaluate-commands %sh'`

Only 3 should remain:
- `pi-start` (needs to execute `pi-define-commands` / `fail`)
- `pi-navigate` (needs to execute `edit` commands)
- `pi-open` (needs to execute `try %{ buffer }`)

- [ ] **Step 13: Run all Rust tests**

Run: `cargo test`
Expected: All pass.

- [ ] **Step 14: Commit**

```bash
git add rc/pi.kak
git commit -m "refactor: use kak-pi msg for safe JSON construction in kakscript"
```

---

## Unresolved Questions

None — all fixes are straightforward with clear patterns from kak-tree-sitter and kakoune-lsp.
