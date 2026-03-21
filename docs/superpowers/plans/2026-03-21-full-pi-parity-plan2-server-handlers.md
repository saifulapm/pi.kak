# Full PI Parity — Plan 2: Server Handlers

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Wire up server.rs to handle all new KakMessage variants and PI response types, making every new pi-* command functional.

**Architecture:** Add match arms in `handle_kak_message_static` (KakMessage → PiCommand dispatch) and response handlers in `handle_pi_event` (PI response → Kakoune menu/info/register). Add `auto_retry` field to Server struct.

**Tech Stack:** Rust (serde_json, mio), KakScript (menu, info, set-register)

**Spec:** `docs/superpowers/specs/2026-03-21-full-pi-parity-design.md`
**Depends on:** Plan 1 (all types, msg builders, and KakScript commands are in place)

---

### Task 1: Add auto_retry field and handle simple KakMessage dispatch

All new KakMessage variants that just forward to PI without special logic.

**Files:**
- Modify: `src/server.rs:172-210` (Server struct + new())
- Modify: `src/server.rs:804-934` (handle_kak_message_static)

- [ ] **Step 1: Add `auto_retry` field to Server struct**

In the `Server` struct (line 172), add after `auto_compaction`:

```rust
    pub auto_retry: bool,
```

In `Server::new()` (line 196), add after `auto_compaction: false,`:

```rust
            auto_retry: true, // default on
```

- [ ] **Step 2: Replace the `_ => {}` wildcard with explicit match arms**

Replace the `_ => { // New variants not yet implemented in server }` block (lines 931-933) with all new handlers. Each follows the same pattern: extract fields, build PiCommand, serialize, write to PI stdin.

```rust
            KakMessage::FollowUp { message, client } => {
                let pi_cmd = PiCommand::FollowUp { message };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::CycleModel { client } => {
                let pi_cmd = PiCommand::CycleModel;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::GetAvailableModels { client } => {
                let pi_cmd = PiCommand::GetAvailableModels;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::SetThinkingLevel { client, level } => {
                let pi_cmd = PiCommand::SetThinkingLevel { level };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::ToggleAutoCompaction { client } => {
                self.auto_compaction = !self.auto_compaction;
                let pi_cmd = PiCommand::SetAutoCompaction { enabled: self.auto_compaction };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                let msg = if self.auto_compaction { "auto-compaction: on" } else { "auto-compaction: off" };
                let _ = kak.send(&kak.build_info(&client, "PI", msg));
                self.client_name = client;
            }
            KakMessage::ToggleAutoRetry { client } => {
                self.auto_retry = !self.auto_retry;
                let pi_cmd = PiCommand::SetAutoRetry { enabled: self.auto_retry };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                let msg = if self.auto_retry { "auto-retry: on" } else { "auto-retry: off" };
                let _ = kak.send(&kak.build_info(&client, "PI", msg));
                self.client_name = client;
            }
            KakMessage::AbortRetry { .. } => {
                let pi_cmd = PiCommand::AbortRetry;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
            }
            KakMessage::RunBash { client, command } => {
                let pi_cmd = PiCommand::Bash { command };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::AbortBash { .. } => {
                let pi_cmd = PiCommand::AbortBash;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
            }
            KakMessage::ExportHtml { client } => {
                let pi_cmd = PiCommand::ExportHtml { output_path: None };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::SwitchSession { client, session_path } => {
                let pi_cmd = PiCommand::SwitchSession { session_path };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::ForkConversation { client, entry_id } => {
                let pi_cmd = PiCommand::Fork { entry_id };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::GetForkMessages { client } => {
                let pi_cmd = PiCommand::GetForkMessages;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::GetLastAssistantText { client } => {
                let pi_cmd = PiCommand::GetLastAssistantText;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::SetSessionName { client, name } => {
                let pi_cmd = PiCommand::SetSessionName { name };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::GetCommands { client } => {
                let pi_cmd = PiCommand::GetCommands;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
```

- [ ] **Step 3: Run tests**

Run: `cargo test`
Expected: All 92 pass.

- [ ] **Step 4: Commit**

```bash
git add src/server.rs
git commit -m "feat: handle all new KakMessage variants in server dispatch"
```

---

### Task 2: Add response handlers for info-display commands

Handle PI responses that display info to the user or update state.

**Files:**
- Modify: `src/server.rs:658-764` (handle_pi_event Response match block)

- [ ] **Step 1: Add response handlers**

In the `match command.as_str()` block inside the `PiEvent::Response` handler, after the existing `"get_session_stats"` arm and before the `_ => {}`, add:

```rust
                        "set_thinking_level" => {
                            if let Some(d) = data.as_ref() {
                                if let Some(level) = d.get("level").and_then(|l| l.as_str()) {
                                    let val = format!("think:{level}");
                                    let _ = kak.send(&kak.build_set_option("pi_thinking", &val));
                                }
                            }
                        }
                        "set_auto_compaction" => {
                            if let Some(d) = data.as_ref() {
                                let enabled = d.get("enabled").and_then(|e| e.as_bool()).unwrap_or(false);
                                self.auto_compaction = enabled;
                            }
                        }
                        "set_auto_retry" => {
                            if let Some(d) = data.as_ref() {
                                let enabled = d.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true);
                                self.auto_retry = enabled;
                            }
                        }
                        "export_html" => {
                            if let Some(d) = data.as_ref() {
                                let path = d.get("path").and_then(|p| p.as_str()).unwrap_or("unknown");
                                let _ = kak.send(&kak.build_info(&self.client_name, "PI Export", path));
                            }
                        }
                        "bash" => {
                            if let Some(d) = data.as_ref() {
                                let output = d.get("output").and_then(|o| o.as_str()).unwrap_or("");
                                // Truncate to first 20 lines for info display
                                let lines: Vec<&str> = output.lines().take(20).collect();
                                let truncated = lines.join("\n");
                                let _ = kak.send(&kak.build_info(&self.client_name, "bash", &truncated));
                            }
                        }
                        "set_session_name" => {
                            if let Some(d) = data.as_ref() {
                                if let Some(name) = d.get("name").and_then(|n| n.as_str()) {
                                    let _ = kak.send(&kak.build_info(&self.client_name, "PI", &format!("session: {name}")));
                                }
                            }
                        }
                        "get_last_assistant_text" => {
                            if let Some(d) = data.as_ref() {
                                if let Some(text) = d.get("text").and_then(|t| t.as_str()) {
                                    let _ = kak.send(&kak.build_set_register("dquote", text));
                                    let _ = kak.send(&kak.build_info(&self.client_name, "PI", "copied to \" register"));
                                }
                            }
                        }
                        "switch_session" => {
                            self.reset_fifo(kak);
                            // Refresh state after session switch
                            if let Ok(json) = serde_json::to_string(&PiCommand::GetState) {
                                let _ = pi.write_command(&json);
                            }
                        }
                        "fork" => {
                            self.reset_fifo(kak);
                            // Refresh state after fork
                            if let Ok(json) = serde_json::to_string(&PiCommand::GetState) {
                                let _ = pi.write_command(&json);
                            }
                        }
```

- [ ] **Step 2: Run tests**

Run: `cargo test`
Expected: All 92 pass.

- [ ] **Step 3: Commit**

```bash
git add src/server.rs
git commit -m "feat: handle PI responses for info display, state updates, and session changes"
```

---

### Task 3: Add menu-building response handlers

Handle PI responses that need to build Kakoune `menu` commands: model picker, command picker, fork picker.

**Files:**
- Modify: `src/server.rs:658-764` (handle_pi_event Response match block)
- Modify: `src/kakoune/session.rs` (need kak_escape for menu item escaping)

- [ ] **Step 1: Add menu-building response handlers**

In the same `match command.as_str()` block, add after the handlers from Task 2:

```rust
                        "get_available_models" => {
                            if let Some(d) = data.as_ref() {
                                if let Some(models) = d.as_array() {
                                    let menu_options: Vec<(String, String)> = models.iter()
                                        .filter_map(|m| {
                                            let name = m.get("name").and_then(|n| n.as_str())?;
                                            let provider = m.get("provider").and_then(|p| p.as_str())?;
                                            let id = m.get("id").and_then(|i| i.as_str())?;
                                            let label = format!("{name} ({provider})");
                                            let cmd = format!("pi-select-model {provider} {id}");
                                            Some((label, cmd))
                                        })
                                        .collect();
                                    if !menu_options.is_empty() {
                                        let cmd = kak.build_menu(&self.client_name, &menu_options);
                                        let _ = kak.send(&cmd);
                                    }
                                }
                            }
                        }
                        "get_commands" => {
                            if let Some(d) = data.as_ref() {
                                if let Some(commands) = d.get("commands").and_then(|c| c.as_array())
                                    .or_else(|| d.as_array())
                                {
                                    let menu_options: Vec<(String, String)> = commands.iter()
                                        .filter_map(|c| {
                                            let name = c.get("name").and_then(|n| n.as_str())?;
                                            let desc = c.get("description").and_then(|d| d.as_str()).unwrap_or("");
                                            let source = c.get("source").and_then(|s| s.as_str()).unwrap_or("");
                                            let label = format!("/{name} [{source}] {desc}");
                                            let cmd = format!("pi-select-command {name}");
                                            Some((label, cmd))
                                        })
                                        .collect();
                                    if !menu_options.is_empty() {
                                        let cmd = kak.build_menu(&self.client_name, &menu_options);
                                        let _ = kak.send(&cmd);
                                    }
                                }
                            }
                        }
                        "get_fork_messages" => {
                            if let Some(d) = data.as_ref() {
                                if let Some(messages) = d.get("messages").and_then(|m| m.as_array())
                                    .or_else(|| d.as_array())
                                {
                                    let menu_options: Vec<(String, String)> = messages.iter()
                                        .filter_map(|m| {
                                            let entry_id = m.get("entryId").and_then(|e| e.as_str())?;
                                            let text = m.get("text").and_then(|t| t.as_str()).unwrap_or("");
                                            // Truncate to 60 chars for menu display
                                            let truncated: String = text.chars().take(60).collect();
                                            let label = if text.len() > 60 {
                                                format!("{truncated}...")
                                            } else {
                                                truncated
                                            };
                                            let cmd = format!("pi-select-fork {entry_id}");
                                            Some((label, cmd))
                                        })
                                        .collect();
                                    if !menu_options.is_empty() {
                                        let cmd = kak.build_menu(&self.client_name, &menu_options);
                                        let _ = kak.send(&cmd);
                                    }
                                }
                            }
                        }
```

- [ ] **Step 2: Run tests**

Run: `cargo test`
Expected: All 92 pass.

- [ ] **Step 3: Commit**

```bash
git add src/server.rs
git commit -m "feat: add menu-building response handlers for models, commands, and fork"
```

---

### Task 4: Handle editor UI method for extensions

When PI sends `extension_ui_request` with `method: "editor"`, open a scratch buffer in Kakoune.

**Files:**
- Modify: `src/server.rs:934-980` (handle_ui_request)
- Modify: `src/pi/protocol.rs` (fix SetWidget widget_lines to Option)

- [ ] **Step 1: Fix SetWidget widget_lines in protocol.rs**

In `src/pi/protocol.rs`, change the `SetWidget` variant:

```rust
    SetWidget {
        #[serde(rename = "widgetKey")]
        widget_key: String,
        #[serde(rename = "widgetLines", default)]
        widget_lines: Option<Vec<String>>,
        #[serde(rename = "widgetPlacement")]
        widget_placement: String,
    },
```

- [ ] **Step 2: Add Editor and SetWidget handling to handle_ui_request**

In `handle_ui_request` (around line 934), add new match arms for `Editor`, `SetWidget`, and `SetTitle`:

```rust
            UiMethod::Editor { title, prefill } => {
                // Open scratch buffer for multi-line editing
                let escaped_client = crate::kakoune::session::kak_escape(client);
                let escaped_title = crate::kakoune::session::kak_escape(&title);
                let mut cmd = format!(
                    "evaluate-commands -client {escaped_client} %{{ edit -scratch *pi-editor*; info -title {escaped_title} 'Press <ret> to submit' }}"
                );
                // If prefill, insert content
                if let Some(text) = prefill {
                    let escaped_text = crate::kakoune::session::kak_escape(&text);
                    cmd.push_str(&format!(
                        "\nevaluate-commands -buffer '*pi-editor*' %{{ execute-keys '%di{}<esc>' }}",
                        // Can't easily insert via execute-keys; use set-register + paste
                    ));
                    // Simpler: use set-register then paste
                    cmd = format!(
                        "evaluate-commands -client {escaped_client} %{{ edit -scratch *pi-editor*; execute-keys '%d'; set-register '\"' {escaped_text}; execute-keys 'P'; info -title {escaped_title} 'Press <ret> to submit' }}"
                    );
                }
                // Map <ret> to submit
                let submit_cmd = format!(
                    "evaluate-commands -buffer '*pi-editor*' %{{ map buffer normal <ret> ': pi-editor-submit {id}<ret>' }}"
                );
                let _ = kak.send(&cmd);
                let _ = kak.send(&submit_cmd);
            }
            UiMethod::SetWidget { widget_key, widget_lines, widget_placement: _ } => {
                match widget_lines {
                    Some(lines) if !lines.is_empty() => {
                        let content = lines.join("\n");
                        let _ = kak.send(&kak.build_info(client, &widget_key, &content));
                    }
                    _ => {
                        // Dismiss widget — no-op (info auto-dismisses on next action)
                    }
                }
            }
            UiMethod::SetTitle { title } => {
                let _ = kak.send(&kak.build_terminal_title(&title));
            }
            UiMethod::SetEditorText { text } => {
                // Store for next pi-ask prompt prefill
                let _ = kak.send(&kak.build_set_option("pi_editor_prefill", &text));
            }
```

- [ ] **Step 3: Run tests**

Run: `cargo test`
Expected: All pass.

- [ ] **Step 4: Commit**

```bash
git add src/server.rs src/pi/protocol.rs
git commit -m "feat: handle editor, widget, title, and editor-text UI methods"
```

---

## What's Next

After Plan 2, all commands are fully functional end-to-end:
- KakScript command → daemon → PI → response → Kakoune (menu/info/register)
- Extension UI requests → Kakoune (editor buffer, info widget, terminal title)

Plan 3 (Extension UI) is now folded into Task 4 above. The implementation is complete after this plan.
