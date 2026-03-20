# kak-pi Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Rust daemon that deeply integrates PI coding agent with Kakoune, rendering PI's streaming output in Kakoune buffers and translating PI's UI requests into native Kakoune dialogs.

**Architecture:** Single-threaded mio event loop daemon (`kak-pi`) spawns `pi --mode rpc` as a child process, communicates via stdin/stdout JSONL. Kakoune communicates with the daemon via unix socket. Daemon drives Kakoune via `kak -p` fire-and-forget commands. Follows kak-claude's proven patterns adapted for PI's client-driven protocol.

**Tech Stack:** Rust (edition 2021), mio 1.0, serde/serde_json, clap 4, uuid, libc

**Spec:** `docs/superpowers/specs/2026-03-20-kak-pi-integration-design.md`

**Reference codebase:** `/Users/saiful/Sites/rust/kak-claude` — same architecture pattern, study `src/server.rs`, `src/kakoune/`, `src/main.rs`, `rc/claude.kak` for Kakoune integration patterns.

---

## File Structure

```
kak-pi/
├── Cargo.toml
├── Makefile
├── rc/
│   └── pi.kak                    # Kakoune RC script (all :pi-* commands, hooks)
└── src/
    ├── main.rs                    # CLI entry point: init, start, send subcommands
    ├── server.rs                  # Event loop, message routing, state machine
    ├── pi/
    │   ├── mod.rs                 # Re-exports
    │   ├── process.rs             # Spawn/kill PI child process, stdin/stdout pipes
    │   ├── protocol.rs            # PI RPC types: commands, events, extension UI
    │   └── renderer.rs            # Translate PI events → buffer content sections
    ├── kakoune/
    │   ├── mod.rs                 # Re-exports
    │   ├── session.rs             # KakSession: kak -p command execution, escaping
    │   ├── socket.rs              # KakMessage enum, unix socket message parsing
    │   └── state.rs               # EditorState: file, selection, cursor, language
    └── client.rs                  # kak-pi send: unix socket client for RC scripts
```

**Key decomposition decisions:**
- `pi/process.rs` owns the child process lifecycle (spawn, pipes, kill) — separated from protocol parsing
- `pi/protocol.rs` is pure data types (serde structs) — no I/O logic
- `pi/renderer.rs` translates PI events into buffer content strings — decoupled from Kakoune command execution
- `server.rs` is the hub: reads events from both sides, routes messages, tracks state
- `kakoune/session.rs` handles all `kak -p` command generation including escaping

---

## Task 1: Project Scaffold & CLI

**Files:**
- Create: `Cargo.toml`
- Create: `Makefile`
- Create: `src/main.rs`

- [ ] **Step 1: Create Cargo.toml**

```toml
[package]
name = "kak-pi"
version = "0.1.0"
edition = "2021"
license = "MIT"

[dependencies]
mio = { version = "1", features = ["net", "os-poll", "os-ext"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
clap = { version = "4", features = ["derive"] }
uuid = { version = "1", features = ["v4"] }
libc = "0.2"

[dev-dependencies]
tempfile = "3"
```

- [ ] **Step 2: Create Makefile**

```makefile
PREFIX ?= $(HOME)/.local

.PHONY: build install clean

build:
	cargo build --release
	# macOS code signing for local builds
	codesign --force --sign - target/release/kak-pi 2>/dev/null || true

install: build
	install -d $(PREFIX)/bin
	install -m 755 target/release/kak-pi $(PREFIX)/bin/kak-pi

clean:
	cargo clean
```

- [ ] **Step 3: Create src/main.rs with CLI parsing**

```rust
use clap::{Parser, Subcommand};
use std::process;

#[derive(Parser)]
#[command(name = "kak-pi", about = "PI agent integration for Kakoune")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Print Kakoune RC script to stdout
    Init,
    /// Start the daemon
    Start {
        #[arg(long)]
        session: String,
        #[arg(long)]
        client: String,
        #[arg(long)]
        cwd: String,
    },
    /// Send a message to the daemon
    Send {
        #[arg(long)]
        session: String,
        /// Read message from stdin instead of argument
        #[arg(long)]
        stdin: bool,
        /// Message JSON (when not using --stdin)
        message: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Init => {
            print!("{}", include_str!("../rc/pi.kak"));
        }
        Commands::Start { session, client, cwd } => {
            eprintln!("start: session={session} client={client} cwd={cwd}");
            // TODO: implement in Task 3
            process::exit(1);
        }
        Commands::Send { session, stdin, message } => {
            eprintln!("send: session={session} stdin={stdin}");
            // TODO: implement in Task 6
            process::exit(1);
        }
    }
}
```

- [ ] **Step 4: Create minimal rc/pi.kak placeholder**

```kak
# kak-pi: PI agent integration for Kakoune
# Loaded via: eval %sh{ kak-pi init }

declare-option str pi_status ""
```

- [ ] **Step 5: Verify it builds**

Run: `cd /Users/saiful/Sites/rust/kak-pi && cargo build`
Expected: compiles successfully

- [ ] **Step 6: Verify init subcommand**

Run: `cargo run -- init`
Expected: prints the pi.kak content

- [ ] **Step 7: Commit**

```bash
git add Cargo.toml Cargo.lock Makefile src/main.rs rc/pi.kak
git commit -m "feat: project scaffold with CLI parsing and init subcommand"
```

---

## Task 2: PI RPC Protocol Types

**Files:**
- Create: `src/pi/mod.rs`
- Create: `src/pi/protocol.rs`

- [ ] **Step 1: Write tests for PI protocol deserialization**

```rust
// In src/pi/protocol.rs

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_response_success() {
        let json = r#"{"type":"response","command":"prompt","success":true}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        assert!(matches!(event, PiEvent::Response { success: true, .. }));
    }

    #[test]
    fn test_parse_response_error() {
        let json = r#"{"type":"response","command":"set_model","success":false,"error":"Model not found"}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        if let PiEvent::Response { success, error, .. } = event {
            assert!(!success);
            assert_eq!(error.unwrap(), "Model not found");
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_parse_agent_start() {
        let json = r#"{"type":"agent_start"}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        assert!(matches!(event, PiEvent::AgentStart));
    }

    #[test]
    fn test_parse_agent_end() {
        let json = r#"{"type":"agent_end","messages":[]}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        assert!(matches!(event, PiEvent::AgentEnd { .. }));
    }

    #[test]
    fn test_parse_message_update_text_delta() {
        let json = r#"{"type":"message_update","message":{},"assistantMessageEvent":{"type":"text_delta","contentIndex":0,"delta":"Hello ","partial":{}}}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        if let PiEvent::MessageUpdate { assistant_message_event, .. } = event {
            assert!(matches!(assistant_message_event, AssistantMessageEvent::TextDelta { .. }));
            if let AssistantMessageEvent::TextDelta { delta, .. } = assistant_message_event {
                assert_eq!(delta, "Hello ");
            }
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_parse_message_update_thinking_delta() {
        let json = r#"{"type":"message_update","message":{},"assistantMessageEvent":{"type":"thinking_delta","contentIndex":0,"delta":"reasoning...","partial":{}}}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        if let PiEvent::MessageUpdate { assistant_message_event, .. } = event {
            assert!(matches!(assistant_message_event, AssistantMessageEvent::ThinkingDelta { .. }));
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_parse_tool_execution_start() {
        let json = r#"{"type":"tool_execution_start","toolCallId":"call_1","toolName":"bash","args":{"command":"ls"}}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        if let PiEvent::ToolExecutionStart { tool_name, args, .. } = event {
            assert_eq!(tool_name, "bash");
            assert_eq!(args["command"], "ls");
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_parse_tool_execution_end() {
        let json = r#"{"type":"tool_execution_end","toolCallId":"call_1","toolName":"bash","result":{"content":[{"type":"text","text":"output"}],"details":{}},"isError":false}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        if let PiEvent::ToolExecutionEnd { tool_name, is_error, .. } = event {
            assert_eq!(tool_name, "bash");
            assert!(!is_error);
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_parse_extension_ui_select() {
        let json = r#"{"type":"extension_ui_request","id":"uuid-1","method":"select","title":"Choose","options":["A","B"]}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        if let PiEvent::ExtensionUiRequest(req) = event {
            assert_eq!(req.id, "uuid-1");
            assert!(matches!(req.method, UiMethod::Select { .. }));
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_parse_extension_ui_confirm() {
        let json = r#"{"type":"extension_ui_request","id":"uuid-2","method":"confirm","title":"Sure?","message":"Really?"}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        if let PiEvent::ExtensionUiRequest(req) = event {
            assert!(matches!(req.method, UiMethod::Confirm { .. }));
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_parse_extension_ui_notify() {
        let json = r#"{"type":"extension_ui_request","id":"uuid-3","method":"notify","message":"Done","notifyType":"info"}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        if let PiEvent::ExtensionUiRequest(req) = event {
            assert!(matches!(req.method, UiMethod::Notify { .. }));
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_parse_done_event() {
        let json = r#"{"type":"message_update","message":{},"assistantMessageEvent":{"type":"done","reason":"stop"}}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        if let PiEvent::MessageUpdate { assistant_message_event, .. } = event {
            assert!(matches!(assistant_message_event, AssistantMessageEvent::Done { .. }));
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_serialize_prompt_command() {
        let cmd = PiCommand::Prompt {
            id: Some("req-1".to_string()),
            message: "Hello".to_string(),
            streaming_behavior: None,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains(r#""type":"prompt"#));
        assert!(json.contains(r#""message":"Hello"#));
        assert!(json.contains(r#""id":"req-1"#));
    }

    #[test]
    fn test_serialize_steer_command() {
        let cmd = PiCommand::Steer { message: "stop".to_string() };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains(r#""type":"steer"#));
    }

    #[test]
    fn test_serialize_abort_command() {
        let cmd = PiCommand::Abort;
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains(r#""type":"abort"#));
    }

    #[test]
    fn test_serialize_follow_up_command() {
        let cmd = PiCommand::FollowUp { message: "also do this".to_string() };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains(r#""type":"follow_up"#));
    }

    #[test]
    fn test_serialize_extension_ui_response() {
        let resp = PiCommand::ExtensionUiResponse {
            id: "uuid-1".to_string(),
            value: Some("Allow".to_string()),
            confirmed: None,
            cancelled: None,
        };
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains(r#""type":"extension_ui_response"#));
        assert!(json.contains(r#""value":"Allow"#));
    }

    #[test]
    fn test_parse_unknown_event_as_unknown() {
        let json = r#"{"type":"some_future_event","data":123}"#;
        let event: PiEvent = serde_json::from_str(json).unwrap();
        assert!(matches!(event, PiEvent::Unknown { .. }));
    }
}
```

- [ ] **Step 2: Run tests — verify they fail**

Run: `cargo test --lib pi::protocol`
Expected: FAIL — module doesn't exist yet

- [ ] **Step 3: Create src/pi/mod.rs**

```rust
pub mod process;
pub mod protocol;
pub mod renderer;
```

- [ ] **Step 4: Implement PI protocol types**

```rust
// src/pi/protocol.rs
use serde::{Deserialize, Serialize};
use serde_json::Value;

// === Commands (sent TO PI via stdin) ===

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PiCommand {
    Prompt {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        message: String,
        #[serde(rename = "streamingBehavior", skip_serializing_if = "Option::is_none")]
        streaming_behavior: Option<String>,
    },
    Steer {
        message: String,
    },
    FollowUp {
        message: String,
    },
    Abort,
    NewSession,
    GetState,
    SetModel {
        provider: String,
        #[serde(rename = "modelId")]
        model_id: String,
    },
    CycleThinkingLevel,
    Compact {
        #[serde(rename = "customInstructions", skip_serializing_if = "Option::is_none")]
        custom_instructions: Option<String>,
    },
    #[serde(rename = "extension_ui_response")]
    ExtensionUiResponse {
        id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        value: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        confirmed: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        cancelled: Option<bool>,
    },
}

// === Events (received FROM PI via stdout) ===

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PiEvent {
    Response {
        #[serde(default)]
        id: Option<String>,
        command: String,
        success: bool,
        #[serde(default)]
        error: Option<String>,
        #[serde(default)]
        data: Option<Value>,
    },
    AgentStart,
    AgentEnd {
        #[serde(default)]
        messages: Vec<Value>,
    },
    TurnStart,
    TurnEnd {
        #[serde(default)]
        message: Option<Value>,
        #[serde(rename = "toolResults", default)]
        tool_results: Vec<Value>,
    },
    MessageStart {
        #[serde(default)]
        message: Option<Value>,
    },
    MessageUpdate {
        #[serde(default)]
        message: Option<Value>,
        #[serde(rename = "assistantMessageEvent")]
        assistant_message_event: AssistantMessageEvent,
    },
    MessageEnd {
        #[serde(default)]
        message: Option<Value>,
    },
    ToolExecutionStart {
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        #[serde(rename = "toolName")]
        tool_name: String,
        #[serde(default)]
        args: Value,
    },
    ToolExecutionUpdate {
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        #[serde(rename = "toolName")]
        tool_name: String,
        #[serde(default)]
        args: Value,
        #[serde(rename = "partialResult", default)]
        partial_result: Option<Value>,
    },
    ToolExecutionEnd {
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        #[serde(rename = "toolName")]
        tool_name: String,
        #[serde(default)]
        result: Option<Value>,
        #[serde(rename = "isError", default)]
        is_error: bool,
    },
    AutoCompactionStart {
        #[serde(default)]
        reason: Option<String>,
    },
    AutoCompactionEnd {
        #[serde(default)]
        result: Option<Value>,
        #[serde(default)]
        aborted: bool,
    },
    #[serde(rename = "extension_ui_request")]
    ExtensionUiRequest(ExtensionUiRequest),
    ExtensionError {
        #[serde(rename = "extensionPath", default)]
        extension_path: Option<String>,
        #[serde(default)]
        event: Option<String>,
        #[serde(default)]
        error: Option<String>,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AssistantMessageEvent {
    Start,
    TextStart {
        #[serde(rename = "contentIndex", default)]
        content_index: usize,
        #[serde(default)]
        partial: Option<Value>,
    },
    TextDelta {
        #[serde(rename = "contentIndex", default)]
        content_index: usize,
        delta: String,
        #[serde(default)]
        partial: Option<Value>,
    },
    TextEnd {
        #[serde(rename = "contentIndex", default)]
        content_index: usize,
        #[serde(default)]
        content: Option<String>,
        #[serde(default)]
        partial: Option<Value>,
    },
    ThinkingStart {
        #[serde(rename = "contentIndex", default)]
        content_index: usize,
        #[serde(default)]
        partial: Option<Value>,
    },
    ThinkingDelta {
        #[serde(rename = "contentIndex", default)]
        content_index: usize,
        delta: String,
        #[serde(default)]
        partial: Option<Value>,
    },
    ThinkingEnd {
        #[serde(rename = "contentIndex", default)]
        content_index: usize,
        #[serde(default)]
        partial: Option<Value>,
    },
    ToolcallStart {
        #[serde(rename = "contentIndex", default)]
        content_index: usize,
        #[serde(default)]
        partial: Option<Value>,
    },
    ToolcallDelta {
        #[serde(rename = "contentIndex", default)]
        content_index: usize,
        #[serde(default)]
        delta: Option<String>,
        #[serde(default)]
        partial: Option<Value>,
    },
    ToolcallEnd {
        #[serde(rename = "contentIndex", default)]
        content_index: usize,
        #[serde(rename = "toolCall", default)]
        tool_call: Option<Value>,
        #[serde(default)]
        partial: Option<Value>,
    },
    Done {
        #[serde(default)]
        reason: Option<String>,
    },
    Error {
        #[serde(default)]
        reason: Option<String>,
    },
    #[serde(other)]
    Unknown,
}

// === Extension UI ===

#[derive(Debug, Deserialize)]
pub struct ExtensionUiRequest {
    pub id: String,
    #[serde(flatten)]
    pub method: UiMethod,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "method", rename_all = "camelCase")]
pub enum UiMethod {
    Select {
        title: String,
        options: Vec<String>,
        #[serde(default)]
        timeout: Option<u64>,
    },
    Confirm {
        title: String,
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        timeout: Option<u64>,
    },
    Input {
        title: String,
        #[serde(default)]
        placeholder: Option<String>,
        #[serde(default)]
        timeout: Option<u64>,
    },
    Editor {
        title: String,
        #[serde(default)]
        prefill: Option<String>,
    },
    Notify {
        message: String,
        #[serde(rename = "notifyType", default)]
        notify_type: Option<String>,
    },
    SetStatus {
        #[serde(rename = "statusKey")]
        status_key: String,
        #[serde(rename = "statusText", default)]
        status_text: Option<String>,
    },
    SetTitle {
        title: String,
    },
    #[serde(rename = "set_editor_text")]
    SetEditorText {
        text: String,
    },
    SetWidget {
        #[serde(rename = "widgetKey")]
        widget_key: String,
        #[serde(rename = "widgetLines", default)]
        widget_lines: Option<Vec<String>>,
        #[serde(rename = "widgetPlacement", default)]
        widget_placement: Option<String>,
    },
    #[serde(other)]
    Unknown,
}
```

- [ ] **Step 5: Run tests — verify they pass**

Run: `cargo test --lib pi::protocol`
Expected: all 17 tests PASS

- [ ] **Step 6: Commit**

```bash
git add src/pi/
git commit -m "feat: PI RPC protocol types with serde deserialization"
```

---

## Task 3: PI Process Management

**Files:**
- Create: `src/pi/process.rs`

- [ ] **Step 1: Write tests for PI process wrapper**

```rust
// In src/pi/process.rs

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pi_process_spawns_and_writes() {
        // Use 'cat' as a stand-in for PI — it echoes stdin to stdout
        let mut proc = PiProcess::spawn("cat", &[], "/tmp", Stdio::null()).unwrap();
        proc.write_command(r#"{"type":"prompt","message":"hi"}"#).unwrap();
        // cat echoes it back
        let mut buf = [0u8; 256];
        let n = proc.read_stdout(&mut buf).unwrap();
        let line = std::str::from_utf8(&buf[..n]).unwrap();
        assert!(line.contains("prompt"));
        proc.kill();
    }

    #[test]
    fn test_pi_process_stdout_fd() {
        let proc = PiProcess::spawn("cat", &[], "/tmp", Stdio::null()).unwrap();
        let fd = proc.stdout_fd();
        assert!(fd >= 0);
    }
}
```

- [ ] **Step 2: Run tests — verify they fail**

Run: `cargo test --lib pi::process`
Expected: FAIL

- [ ] **Step 3: Implement PiProcess**

```rust
// src/pi/process.rs
use std::io::{self, Read, Write};
use std::os::unix::io::{AsRawFd, RawFd};
use std::process::{Child, Command, Stdio};

pub struct PiProcess {
    child: Child,
    stdin: std::process::ChildStdin,
    stdout: std::process::ChildStdout,
}

impl PiProcess {
    pub fn spawn(program: &str, args: &[&str], cwd: &str, stderr: Stdio) -> io::Result<Self> {
        let mut child = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()?;

        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();

        Ok(PiProcess { child, stdin, stdout })
    }

    /// Spawn PI process. `log_file` receives PI's stderr output.
    pub fn spawn_pi(cwd: &str, log_file: Option<std::fs::File>) -> io::Result<Self> {
        let stderr = match log_file {
            Some(f) => Stdio::from(f),
            None => Stdio::null(),
        };
        Self::spawn("pi", &["--mode", "rpc", "--no-session"], cwd, stderr)
    }

    pub fn write_command(&mut self, json_line: &str) -> io::Result<()> {
        self.stdin.write_all(json_line.as_bytes())?;
        if !json_line.ends_with('\n') {
            self.stdin.write_all(b"\n")?;
        }
        self.stdin.flush()
    }

    pub fn read_stdout(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.stdout.read(buf)
    }

    pub fn stdout_fd(&self) -> RawFd {
        self.stdout.as_raw_fd()
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    pub fn try_wait(&mut self) -> io::Result<Option<std::process::ExitStatus>> {
        self.child.try_wait()
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for PiProcess {
    fn drop(&mut self) {
        self.kill();
    }
}
```

- [ ] **Step 4: Run tests — verify they pass**

Run: `cargo test --lib pi::process`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/pi/process.rs
git commit -m "feat: PI process lifecycle management (spawn, stdin/stdout, kill)"
```

---

## Task 4: Kakoune Session & String Escaping

**Files:**
- Create: `src/kakoune/mod.rs`
- Create: `src/kakoune/session.rs`

- [ ] **Step 1: Write tests for Kakoune escaping and command generation**

```rust
// In src/kakoune/session.rs

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_for_kakoune_simple() {
        assert_eq!(kak_escape("hello"), "'hello'");
    }

    #[test]
    fn test_escape_for_kakoune_single_quotes() {
        assert_eq!(kak_escape("it's"), "'it''s'");
    }

    #[test]
    fn test_escape_for_kakoune_empty() {
        assert_eq!(kak_escape(""), "''");
    }

    #[test]
    fn test_escape_for_kakoune_percent_braces() {
        // Percent and braces are fine inside single quotes
        assert_eq!(kak_escape("%{foo}"), "'%{foo}'");
    }

    #[test]
    fn test_append_to_buffer_command() {
        let session = KakSession::new("test-session");
        let cmd = session.build_append_to_buffer("*pi*", "hello world");
        assert!(cmd.contains("-buffer '*pi*'"));
        assert!(cmd.contains("-draft"));
    }

    #[test]
    fn test_info_command() {
        let session = KakSession::new("test-session");
        let cmd = session.build_info("client0", "PI", "something happened");
        assert!(cmd.contains("info"));
        assert!(cmd.contains("-title"));
    }

    #[test]
    fn test_set_option_command() {
        let session = KakSession::new("test-session");
        let cmd = session.build_set_option("pi_status", "[streaming]");
        assert!(cmd.contains("set-option global pi_status"));
    }

    #[test]
    fn test_edit_scratch_command() {
        let session = KakSession::new("test-session");
        let cmd = session.build_edit_scratch("client0", "*pi*");
        assert!(cmd.contains("edit -scratch"));
        assert!(cmd.contains("*pi*"));
    }
}
```

- [ ] **Step 2: Run tests — verify they fail**

Run: `cargo test --lib kakoune::session`
Expected: FAIL

- [ ] **Step 3: Implement KakSession**

```rust
// src/kakoune/session.rs
use std::io;
use std::process::Command;

pub struct KakSession {
    session_name: String,
}

/// Escape a string for safe use inside Kakoune single-quoted strings.
/// Kakoune escapes single quotes by doubling them: ' → ''
pub fn kak_escape(s: &str) -> String {
    let escaped = s.replace('\'', "''");
    format!("'{escaped}'")
}

impl KakSession {
    pub fn new(session_name: &str) -> Self {
        KakSession {
            session_name: session_name.to_string(),
        }
    }

    /// Send a command to the Kakoune session via `kak -p`. Fire-and-forget.
    pub fn send(&self, command: &str) -> io::Result<()> {
        let mut child = Command::new("kak")
            .arg("-p")
            .arg(&self.session_name)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()?;

        if let Some(ref mut stdin) = child.stdin {
            use std::io::Write;
            let _ = stdin.write_all(command.as_bytes());
        }
        // Fire-and-forget: don't wait
        Ok(())
    }

    /// Append text to a buffer safely using a temp file.
    /// This avoids execute-keys injection (Kakoune key names like <esc>, <ret>
    /// in AI output would be interpreted as keypresses if passed via execute-keys).
    pub fn build_append_to_buffer(&self, buffer: &str, text: &str) -> String {
        // Write text to a temp file, then read it into the buffer
        let tmp_path = format!("/tmp/kak-pi-{}", uuid::Uuid::new_v4());
        // Caller must write `text` to `tmp_path` before sending this command.
        // We store the path so the caller can write the file.
        // Alternative: use reg-based approach below.
        //
        // Safe approach using set-register + execute-keys -draft with paste:
        // 1. Set register 'p' to the text content
        // 2. Go to end of buffer, open new line, paste from register
        let escaped = kak_escape(text);
        format!(
            "evaluate-commands -buffer '{buf}' %{{ set-register p {escaped}; execute-keys -draft gjop<esc> }}",
            buf = buffer,
            escaped = escaped,
        )
    }

    /// Write text to a temp file and return a command that reads it into the buffer.
    /// Use this for large payloads. Caller must ensure the file is written first.
    pub fn build_append_to_buffer_via_file(&self, buffer: &str, tmp_path: &str) -> String {
        format!(
            "evaluate-commands -buffer '{buf}' %{{ execute-keys -draft 'gjo<esc>!cat {path}<ret>' }}",
            buf = buffer,
            path = tmp_path,
        )
    }

    pub fn build_info(&self, client: &str, title: &str, message: &str) -> String {
        format!(
            "evaluate-commands -client {client} %{{ info -title {title} {msg} }}",
            client = client,
            title = kak_escape(title),
            msg = kak_escape(message),
        )
    }

    pub fn build_set_option(&self, name: &str, value: &str) -> String {
        format!("set-option global {name} {value}", name = name, value = kak_escape(value))
    }

    pub fn build_edit_scratch(&self, client: &str, buffer: &str) -> String {
        format!(
            "evaluate-commands -client {client} %{{ edit -scratch {buf} }}",
            client = client,
            buf = buffer,
        )
    }

    pub fn build_edit_file(&self, client: &str, path: &str) -> String {
        format!(
            "evaluate-commands -client {client} %{{ edit {path} }}",
            client = client,
            path = kak_escape(path),
        )
    }

    pub fn build_reload_buffer(&self, path: &str) -> String {
        format!(
            "evaluate-commands -buffer {path} %{{ edit! %val{{buffile}} }}",
            path = kak_escape(path),
        )
    }

    pub fn build_menu(&self, client: &str, options: &[(String, String)]) -> String {
        let items: Vec<String> = options
            .iter()
            .map(|(label, cmd)| format!("{} {}", kak_escape(label), kak_escape(cmd)))
            .collect();
        format!(
            "evaluate-commands -client {client} %{{ menu {items} }}",
            client = client,
            items = items.join(" "),
        )
    }

    pub fn build_prompt(&self, client: &str, prompt_text: &str, on_accept: &str) -> String {
        format!(
            "evaluate-commands -client {client} %{{ prompt {prompt} {cmd} }}",
            client = client,
            prompt = kak_escape(prompt_text),
            cmd = on_accept,
        )
    }
}
```

- [ ] **Step 4: Create src/kakoune/mod.rs**

```rust
pub mod session;
pub mod socket;
pub mod state;
```

- [ ] **Step 5: Run tests — verify they pass**

Run: `cargo test --lib kakoune::session`
Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add src/kakoune/
git commit -m "feat: Kakoune session commands and string escaping"
```

---

## Task 5: Kakoune Message Types & Editor State

**Files:**
- Create: `src/kakoune/socket.rs`
- Create: `src/kakoune/state.rs`

- [ ] **Step 1: Write tests for message parsing**

```rust
// In src/kakoune/socket.rs

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_prompt_message() {
        let json = r#"{"type":"prompt","message":"hello","client":"client0","context":{"file":"src/main.rs","selection":"fn main()","cursor":{"line":1,"col":1},"language":"rust"}}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        if let KakMessage::Prompt { message, client, context } = msg {
            assert_eq!(message, "hello");
            assert_eq!(client, "client0");
            assert_eq!(context.file, "src/main.rs");
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_parse_steer_message() {
        let json = r#"{"type":"steer","message":"stop","client":"client0"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        assert!(matches!(msg, KakMessage::Steer { .. }));
    }

    #[test]
    fn test_parse_abort_message() {
        let json = r#"{"type":"abort","client":"client0"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        assert!(matches!(msg, KakMessage::Abort { .. }));
    }

    #[test]
    fn test_parse_state_message() {
        let json = r#"{"type":"state","client":"client0","file":"src/lib.rs","selection":"let x = 1;","cursor":{"line":10,"col":5},"language":"rust"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        if let KakMessage::State(state) = msg {
            assert_eq!(state.file, "src/lib.rs");
            assert_eq!(state.cursor.line, 10);
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_parse_ui_response_value() {
        let json = r#"{"type":"ui-response","id":"uuid-1","value":"Allow","client":"client0"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        if let KakMessage::UiResponse { id, value, .. } = msg {
            assert_eq!(id, "uuid-1");
            assert_eq!(value.unwrap(), "Allow");
        } else {
            panic!("wrong variant");
        }
    }

    #[test]
    fn test_parse_shutdown_message() {
        let json = r#"{"type":"shutdown","client":"client0"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        assert!(matches!(msg, KakMessage::Shutdown { .. }));
    }

    #[test]
    fn test_parse_new_session_message() {
        let json = r#"{"type":"new-session","client":"client0"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        assert!(matches!(msg, KakMessage::NewSession { .. }));
    }
}
```

- [ ] **Step 2: Run tests — verify they fail**

Run: `cargo test --lib kakoune::socket`
Expected: FAIL

- [ ] **Step 3: Implement KakMessage and EditorState**

```rust
// src/kakoune/socket.rs
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum KakMessage {
    Prompt {
        message: String,
        client: String,
        #[serde(default)]
        context: EditorContext,
    },
    Steer {
        message: String,
        client: String,
    },
    Abort {
        client: String,
    },
    State(EditorState),
    #[serde(rename = "ui-response")]
    UiResponse {
        id: String,
        client: String,
        #[serde(default)]
        value: Option<String>,
        #[serde(default)]
        confirmed: Option<bool>,
        #[serde(default)]
        cancelled: Option<bool>,
    },
    NewSession {
        client: String,
    },
    #[serde(rename = "cycle-thinking")]
    CycleThinking {
        client: String,
    },
    Compact {
        client: String,
    },
    #[serde(rename = "set-model")]
    SetModel {
        client: String,
        provider: String,
        model_id: String,
    },
    #[serde(rename = "toggle-thinking")]
    ToggleThinking {
        client: String,
    },
    Shutdown {
        client: String,
    },
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct EditorContext {
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub selection: String,
    #[serde(default)]
    pub cursor: CursorPosition,
    #[serde(default)]
    pub language: String,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct CursorPosition {
    #[serde(default)]
    pub line: usize,
    #[serde(default)]
    pub col: usize,
}

#[derive(Debug, Deserialize, Clone)]
pub struct EditorState {
    pub client: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub selection: String,
    #[serde(default)]
    pub cursor: CursorPosition,
    #[serde(default)]
    pub language: String,
}
```

```rust
// src/kakoune/state.rs
use super::socket::{EditorContext, EditorState};

/// Tracks the latest editor state per client
pub struct ClientStates {
    states: Vec<(String, EditorState)>,
}

impl ClientStates {
    pub fn new() -> Self {
        ClientStates { states: Vec::new() }
    }

    pub fn update(&mut self, state: EditorState) {
        for (client, s) in &mut self.states {
            if *client == state.client {
                *s = state;
                return;
            }
        }
        let client = state.client.clone();
        self.states.push((client, state));
    }

    pub fn get(&self, client: &str) -> Option<&EditorState> {
        self.states.iter().find(|(c, _)| c == client).map(|(_, s)| s)
    }

    /// Build context string for injection into PI prompts
    pub fn format_context(ctx: &EditorContext) -> String {
        let mut parts = Vec::new();
        if !ctx.file.is_empty() {
            parts.push(format!("File: {}", ctx.file));
        }
        if !ctx.language.is_empty() {
            parts.push(format!("Language: {}", ctx.language));
        }
        if !ctx.selection.is_empty() {
            let lang = if ctx.language.is_empty() { "" } else { &ctx.language };
            parts.push(format!("Selected code:\n```{lang}\n{}\n```", ctx.selection));
        }
        parts.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kakoune::socket::CursorPosition;

    #[test]
    fn test_client_states_update_and_get() {
        let mut states = ClientStates::new();
        states.update(EditorState {
            client: "c0".to_string(),
            file: "a.rs".to_string(),
            selection: String::new(),
            cursor: CursorPosition::default(),
            language: "rust".to_string(),
        });
        assert_eq!(states.get("c0").unwrap().file, "a.rs");
        assert!(states.get("c1").is_none());
    }

    #[test]
    fn test_format_context_full() {
        let ctx = EditorContext {
            file: "src/main.rs".to_string(),
            selection: "fn main() {}".to_string(),
            cursor: CursorPosition { line: 1, col: 1 },
            language: "rust".to_string(),
        };
        let formatted = ClientStates::format_context(&ctx);
        assert!(formatted.contains("File: src/main.rs"));
        assert!(formatted.contains("```rust"));
        assert!(formatted.contains("fn main() {}"));
    }

    #[test]
    fn test_format_context_no_selection() {
        let ctx = EditorContext {
            file: "a.py".to_string(),
            selection: String::new(),
            cursor: CursorPosition::default(),
            language: "python".to_string(),
        };
        let formatted = ClientStates::format_context(&ctx);
        assert!(formatted.contains("File: a.py"));
        assert!(!formatted.contains("```"));
    }
}
```

- [ ] **Step 4: Run tests — verify they pass**

Run: `cargo test --lib kakoune`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/kakoune/socket.rs src/kakoune/state.rs
git commit -m "feat: Kakoune message types, editor state, and context formatting"
```

---

## Task 6: Unix Socket Client (`kak-pi send`)

**Files:**
- Create: `src/client.rs`
- Modify: `src/main.rs`

- [ ] **Step 1: Write tests for client**

```rust
// In src/client.rs

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::io::Read;

    #[test]
    fn test_send_message_to_socket() {
        let dir = tempfile::tempdir().unwrap();
        let sock_path = dir.path().join("sock");
        let listener = UnixListener::bind(&sock_path).unwrap();

        send_message(&sock_path, r#"{"type":"abort","client":"c0"}"#).unwrap();

        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = String::new();
        stream.read_to_string(&mut buf).unwrap();
        assert!(buf.contains("abort"));
    }
}
```

- [ ] **Step 2: Run tests — verify they fail**

Run: `cargo test --lib client`
Expected: FAIL

- [ ] **Step 3: Implement client**

```rust
// src/client.rs
use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

pub fn send_message(socket_path: &Path, message: &str) -> io::Result<()> {
    let mut stream = UnixStream::connect(socket_path)?;
    stream.write_all(message.as_bytes())?;
    if !message.ends_with('\n') {
        stream.write_all(b"\n")?;
    }
    stream.flush()?;
    Ok(())
}

pub fn socket_path(session: &str) -> std::path::PathBuf {
    let tmp = std::env::temp_dir();
    tmp.join("kak-pi").join(session).join("sock")
}
```

- [ ] **Step 4: Wire up Send subcommand in main.rs**

Update `Commands::Send` handler in `main.rs`:

```rust
Commands::Send { session, stdin, message } => {
    let msg = if stdin {
        let mut buf = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut buf)
            .expect("failed to read stdin");
        buf
    } else {
        message.expect("message required when not using --stdin")
    };
    let path = client::socket_path(&session);
    if let Err(e) = client::send_message(&path, &msg) {
        eprintln!("failed to send: {e}");
        process::exit(1);
    }
}
```

- [ ] **Step 5: Run tests — verify they pass**

Run: `cargo test --lib client`
Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add src/client.rs src/main.rs
git commit -m "feat: unix socket client for kak-pi send subcommand"
```

---

## Task 7: PI Event Renderer

**Files:**
- Create: `src/pi/renderer.rs`

- [ ] **Step 1: Write tests for renderer**

```rust
// In src/pi/renderer.rs

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_user_section() {
        let r = Renderer::new();
        let section = r.format_user_section("explain this code");
        assert!(section.starts_with("── You ──"));
        assert!(section.contains("explain this code"));
    }

    #[test]
    fn test_render_pi_header() {
        let r = Renderer::new();
        let header = r.format_pi_header();
        assert!(header.starts_with("── PI ──"));
    }

    #[test]
    fn test_render_bash_start() {
        let r = Renderer::new();
        let header = r.format_bash_start("cargo test");
        assert!(header.contains("── bash: cargo test ──"));
    }

    #[test]
    fn test_render_bash_end() {
        let r = Renderer::new();
        let footer = r.format_bash_end(0);
        assert!(footer.contains("── exit 0 ──"));
    }

    #[test]
    fn test_render_bash_end_error() {
        let r = Renderer::new();
        let footer = r.format_bash_end(1);
        assert!(footer.contains("── exit 1 ──"));
    }

    #[test]
    fn test_render_file_edit() {
        let r = Renderer::new();
        let line = r.format_file_edit("src/main.rs");
        assert!(line.contains("── edit: src/main.rs ──"));
    }

    #[test]
    fn test_render_new_file() {
        let line = Renderer::new().format_new_file("src/foo.rs");
        assert!(line.contains("── new: src/foo.rs ──"));
    }

    #[test]
    fn test_render_error() {
        let line = Renderer::new().format_error("Model not found");
        assert!(line.contains("── error: Model not found ──"));
    }

    #[test]
    fn test_render_separator() {
        let sep = Renderer::new().format_separator();
        assert!(sep.contains("──"));
    }

    #[test]
    fn test_conversation_cache() {
        let mut cache = ConversationCache::new();
        cache.append("── You ──\nhello\n");
        cache.append("── PI ──\nworld\n");
        let full = cache.full_content();
        assert!(full.contains("hello"));
        assert!(full.contains("world"));
    }

    #[test]
    fn test_conversation_cache_clear() {
        let mut cache = ConversationCache::new();
        cache.append("something");
        cache.clear();
        assert!(cache.full_content().is_empty());
    }

    #[test]
    fn test_output_truncation() {
        let r = Renderer::new();
        let long_output = "x".repeat(60_000);
        let truncated = r.truncate_output(&long_output, 50_000);
        assert!(truncated.len() <= 50_100); // some slack for the truncation message
        assert!(truncated.contains("── output truncated ──"));
    }
}
```

- [ ] **Step 2: Run tests — verify they fail**

Run: `cargo test --lib pi::renderer`
Expected: FAIL

- [ ] **Step 3: Implement Renderer and ConversationCache**

```rust
// src/pi/renderer.rs

const SECTION_WIDTH: usize = 40;

pub struct Renderer {}

impl Renderer {
    pub fn new() -> Self {
        Renderer {}
    }

    fn section_line(&self, label: &str) -> String {
        let pad = SECTION_WIDTH.saturating_sub(label.len() + 4); // 4 = "── " + " "
        format!("── {label} {}", "─".repeat(pad))
    }

    pub fn format_user_section(&self, message: &str) -> String {
        format!("{}\n{message}", self.section_line("You"))
    }

    pub fn format_pi_header(&self) -> String {
        self.section_line("PI")
    }

    pub fn format_bash_start(&self, command: &str) -> String {
        self.section_line(&format!("bash: {command}"))
    }

    pub fn format_bash_end(&self, exit_code: i32) -> String {
        self.section_line(&format!("exit {exit_code}"))
    }

    pub fn format_file_edit(&self, path: &str) -> String {
        self.section_line(&format!("edit: {path}"))
    }

    pub fn format_new_file(&self, path: &str) -> String {
        self.section_line(&format!("new: {path}"))
    }

    pub fn format_error(&self, message: &str) -> String {
        self.section_line(&format!("error: {message}"))
    }

    pub fn format_separator(&self) -> String {
        "─".repeat(SECTION_WIDTH)
    }

    pub fn truncate_output(&self, output: &str, max_bytes: usize) -> String {
        if output.len() <= max_bytes {
            return output.to_string();
        }
        let truncated = &output[..max_bytes];
        // Find last newline to avoid cutting mid-line
        let end = truncated.rfind('\n').unwrap_or(max_bytes);
        format!("{}\n{}", &output[..end], self.section_line("output truncated"))
    }
}

/// In-memory cache of all rendered buffer content for re-rendering on :pi-open
pub struct ConversationCache {
    sections: Vec<String>,
    thinking_blocks: Vec<String>,
    current_thinking: String,
    show_thinking: bool,
}

impl ConversationCache {
    pub fn new() -> Self {
        ConversationCache {
            sections: Vec::new(),
            thinking_blocks: Vec::new(),
            current_thinking: String::new(),
            show_thinking: false,
        }
    }

    pub fn append(&mut self, content: &str) {
        // If there was accumulated thinking, finalize it
        if !self.current_thinking.is_empty() {
            self.thinking_blocks.push(std::mem::take(&mut self.current_thinking));
        }
        self.sections.push(content.to_string());
    }

    pub fn append_thinking(&mut self, delta: &str) {
        self.current_thinking.push_str(delta);
    }

    pub fn toggle_thinking(&mut self) -> bool {
        self.show_thinking = !self.show_thinking;
        self.show_thinking
    }

    /// Full content for buffer re-render. If show_thinking is true,
    /// thinking blocks are interleaved at their original positions.
    pub fn full_content(&self) -> String {
        // Simplified: just join sections. Thinking interleaving is
        // tracked by section index but for now, append thinking at end
        // if enabled.
        let mut content = self.sections.join("");
        if self.show_thinking && !self.thinking_blocks.is_empty() {
            content.push_str("\n── thinking ──────────────────────\n");
            for block in &self.thinking_blocks {
                content.push_str(block);
                content.push('\n');
            }
            content.push_str("── end thinking ──────────────────\n");
        }
        content
    }

    pub fn clear(&mut self) {
        self.sections.clear();
        self.thinking_blocks.clear();
        self.current_thinking.clear();
    }
}
```

- [ ] **Step 4: Run tests — verify they pass**

Run: `cargo test --lib pi::renderer`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/pi/renderer.rs
git commit -m "feat: PI event renderer and conversation cache"
```

---

## Task 8: Server Event Loop (Core)

**Files:**
- Create: `src/server.rs`
- Modify: `src/main.rs`

This is the largest task — the central event loop that multiplexes PI stdout and the unix socket.

- [ ] **Step 1: Write test for JSONL line buffer**

```rust
// In src/server.rs

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_line_buffer_single_line() {
        let mut buf = LineBuffer::new();
        buf.push(b"{\"type\":\"agent_start\"}\n");
        let lines: Vec<_> = buf.drain_lines().collect();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0], "{\"type\":\"agent_start\"}");
    }

    #[test]
    fn test_line_buffer_partial_then_complete() {
        let mut buf = LineBuffer::new();
        buf.push(b"{\"type\":");
        assert_eq!(buf.drain_lines().count(), 0);
        buf.push(b"\"agent_start\"}\n");
        let lines: Vec<_> = buf.drain_lines().collect();
        assert_eq!(lines.len(), 1);
    }

    #[test]
    fn test_line_buffer_multiple_lines() {
        let mut buf = LineBuffer::new();
        buf.push(b"line1\nline2\nline3\n");
        let lines: Vec<_> = buf.drain_lines().collect();
        assert_eq!(lines.len(), 3);
    }

    #[test]
    fn test_line_buffer_crlf() {
        let mut buf = LineBuffer::new();
        buf.push(b"line1\r\nline2\r\n");
        let lines: Vec<_> = buf.drain_lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "line1");
    }

    #[test]
    fn test_debounce_timer() {
        let mut timer = DebounceTimer::new(std::time::Duration::from_millis(100));
        timer.trigger();
        assert!(timer.is_pending());
        // Simulate time passing by setting triggered_at to the past
        timer.triggered_at = Some(std::time::Instant::now() - std::time::Duration::from_millis(200));
        assert!(timer.should_fire());
        timer.reset();
        assert!(!timer.is_pending());
    }
}
```

- [ ] **Step 2: Run tests — verify they fail**

Run: `cargo test --lib server`
Expected: FAIL

- [ ] **Step 3: Implement LineBuffer, DebounceTimer, and server skeleton**

```rust
// src/server.rs
use std::time::{Duration, Instant};

/// Accumulates bytes and yields complete newline-terminated lines (JSONL)
pub struct LineBuffer {
    buf: Vec<u8>,
}

impl LineBuffer {
    pub fn new() -> Self {
        LineBuffer { buf: Vec::with_capacity(4096) }
    }

    pub fn push(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    pub fn drain_lines(&mut self) -> impl Iterator<Item = String> + '_ {
        DrainLines { buf: &mut self.buf }
    }
}

struct DrainLines<'a> {
    buf: &'a mut Vec<u8>,
}

impl<'a> Iterator for DrainLines<'a> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        let pos = self.buf.iter().position(|&b| b == b'\n')?;
        let line_bytes: Vec<u8> = self.buf.drain(..=pos).collect();
        let mut line = String::from_utf8_lossy(&line_bytes[..line_bytes.len() - 1]).into_owned();
        // Strip trailing \r for CRLF
        if line.ends_with('\r') {
            line.pop();
        }
        Some(line)
    }
}

pub struct DebounceTimer {
    interval: Duration,
    pub triggered_at: Option<Instant>,
}

impl DebounceTimer {
    pub fn new(interval: Duration) -> Self {
        DebounceTimer { interval, triggered_at: None }
    }

    pub fn trigger(&mut self) {
        if self.triggered_at.is_none() {
            self.triggered_at = Some(Instant::now());
        }
    }

    pub fn is_pending(&self) -> bool {
        self.triggered_at.is_some()
    }

    pub fn should_fire(&self) -> bool {
        match self.triggered_at {
            Some(t) => t.elapsed() >= self.interval,
            None => false,
        }
    }

    pub fn reset(&mut self) {
        self.triggered_at = None;
    }
}

// Server struct and run() will be built in the next steps
pub struct Server {
    pub session_name: String,
    pub client_name: String,
    pub cwd: String,
    pub is_streaming: bool,
    pub running: bool,
}

impl Server {
    pub fn new(session_name: String, client_name: String, cwd: String) -> Self {
        Server {
            session_name,
            client_name,
            cwd,
            is_streaming: false,
            running: true,
        }
    }
}
```

- [ ] **Step 4: Run tests — verify they pass**

Run: `cargo test --lib server`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/server.rs src/main.rs
git commit -m "feat: server event loop primitives (LineBuffer, DebounceTimer)"
```

---

## Task 9: Server Event Loop (mio Integration)

**Files:**
- Modify: `src/server.rs`
- Modify: `src/main.rs`

- [ ] **Step 1: Implement the mio event loop in Server::run()**

Add to `src/server.rs`:

```rust
use mio::{Events, Interest, Poll, Token};
use mio::net::UnixListener;
use std::os::unix::io::{AsRawFd, FromRawFd};
use std::os::unix::net::UnixStream as StdUnixStream;
use std::collections::HashMap;
use std::io::Read;
use std::fs;
use std::path::PathBuf;

use crate::pi::process::PiProcess;
use crate::pi::protocol::{PiCommand, PiEvent, AssistantMessageEvent, UiMethod};
use crate::pi::renderer::{Renderer, ConversationCache};
use crate::kakoune::session::KakSession;
use crate::kakoune::socket::KakMessage;
use crate::kakoune::state::ClientStates;

const UNIX_LISTENER: Token = Token(0);
const PI_STDOUT: Token = Token(1);
const CLIENT_BASE: usize = 2;

impl Server {
    pub fn run(&mut self) -> std::io::Result<()> {
        let tmp = std::env::temp_dir();
        let session_dir = tmp.join("kak-pi").join(&self.session_name);
        fs::create_dir_all(&session_dir)?;

        // Write PID file
        fs::write(session_dir.join("pid"), std::process::id().to_string())?;

        // Open log file
        let log_path = session_dir.join("log");
        let _log_file = fs::File::create(&log_path)?;

        // Create unix socket
        let sock_path = session_dir.join("sock");
        let _ = fs::remove_file(&sock_path);
        let mut listener = UnixListener::bind(&sock_path)?;

        // Spawn PI
        let mut pi = PiProcess::spawn_pi(&self.cwd)?;

        // Set up mio
        let mut poll = Poll::new()?;
        let mut events = Events::with_capacity(64);

        poll.registry().register(&mut listener, UNIX_LISTENER, Interest::READABLE)?;

        // Register PI stdout
        let pi_fd = pi.stdout_fd();
        let mut source = mio::unix::SourceFd(&pi_fd);
        poll.registry().register(&mut source, PI_STDOUT, Interest::READABLE)?;

        let kak = KakSession::new(&self.session_name);
        let renderer = Renderer::new();
        let mut cache = ConversationCache::new();
        let mut client_states = ClientStates::new();
        let mut pi_line_buf = LineBuffer::new();
        let mut kak_line_bufs: HashMap<usize, (StdUnixStream, LineBuffer)> = HashMap::new();
        let mut next_token = CLIENT_BASE;
        let mut debounce = DebounceTimer::new(Duration::from_millis(100));
        let mut pending_text = String::new();       // message text deltas
        let mut pending_bash = String::new();       // bash output (separate to avoid clobbering)
        let mut in_bash_tool: bool = false;         // track if we're inside a bash tool execution
        let mut active_client = self.client_name.clone();

        // Create *pi* buffer
        let _ = kak.send(&kak.build_edit_scratch(&self.client_name, "*pi*"));

        while self.running {
            let timeout = if debounce.is_pending() {
                Some(Duration::from_millis(50))
            } else {
                Some(Duration::from_millis(500))
            };

            poll.poll(&mut events, timeout)?;

            for event in events.iter() {
                match event.token() {
                    UNIX_LISTENER => {
                        loop {
                            match listener.accept() {
                                Ok((stream, _)) => {
                                    let token_id = next_token;
                                    next_token += 1;
                                    let raw_fd = stream.as_raw_fd();
                                    let std_stream = unsafe { StdUnixStream::from_raw_fd(raw_fd) };
                                    std::mem::forget(stream); // avoid double close
                                    let mut mio_stream = mio::net::UnixStream::from_std(
                                        std_stream.try_clone()?
                                    );
                                    poll.registry().register(
                                        &mut mio_stream,
                                        Token(token_id),
                                        Interest::READABLE,
                                    )?;
                                    kak_line_bufs.insert(token_id, (std_stream, LineBuffer::new()));
                                }
                                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                                Err(e) => return Err(e),
                            }
                        }
                    }
                    PI_STDOUT => {
                        let mut buf = [0u8; 8192];
                        match pi.read_stdout(&mut buf) {
                            Ok(0) => {
                                // PI process exited
                                let _ = kak.send(&kak.build_set_option("pi_status", "[dead]"));
                                let msg = renderer.format_error("PI process exited unexpectedly");
                                cache.append(&msg);
                                let _ = kak.send(&kak.build_append_to_buffer("*pi*", &msg));
                                self.running = false;
                            }
                            Ok(n) => {
                                pi_line_buf.push(&buf[..n]);
                                for line in pi_line_buf.drain_lines() {
                                    self.handle_pi_event(
                                        &line, &kak, &renderer, &mut cache,
                                        &mut pending_text, &mut pending_bash,
                                        &mut in_bash_tool, &mut debounce,
                                        &active_client,
                                    );
                                }
                            }
                            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                            Err(e) => return Err(e),
                        }
                    }
                    Token(id) => {
                        if let Some((stream, line_buf)) = kak_line_bufs.get_mut(&id) {
                            let mut buf = [0u8; 4096];
                            match stream.read(&mut buf) {
                                Ok(0) => {
                                    kak_line_bufs.remove(&id);
                                }
                                Ok(n) => {
                                    line_buf.push(&buf[..n]);
                                    for line in line_buf.drain_lines() {
                                        self.handle_kak_message(
                                            &line, &kak, &renderer, &mut cache,
                                            &mut pi, &mut client_states,
                                            &mut active_client,
                                        );
                                    }
                                }
                                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                                Err(_) => { kak_line_bufs.remove(&id); }
                            }
                        }
                    }
                }
            }

            // Debounced buffer flush — flush whichever buffer has content
            if debounce.should_fire() {
                let text = if in_bash_tool { &mut pending_bash } else { &mut pending_text };
                if !text.is_empty() {
                    cache.append(text);
                    let _ = kak.send(&kak.build_append_to_buffer("*pi*", text));
                    text.clear();
                }
                debounce.reset();
            }
        }

        // Cleanup
        pi.kill();
        let _ = fs::remove_file(&sock_path);
        let _ = fs::remove_file(session_dir.join("pid"));

        Ok(())
    }

    fn handle_pi_event(
        &mut self,
        line: &str,
        kak: &KakSession,
        renderer: &Renderer,
        cache: &mut ConversationCache,
        pending_text: &mut String,
        pending_bash: &mut String,
        in_bash_tool: &mut bool,
        debounce: &mut DebounceTimer,
        active_client: &str,
    ) {
        let event: PiEvent = match serde_json::from_str(line) {
            Ok(e) => e,
            Err(_) => return, // skip unparseable lines
        };

        match event {
            PiEvent::AgentStart => {
                self.is_streaming = true;
                let _ = kak.send(&kak.build_set_option("pi_status", "[streaming]"));
                let header = renderer.format_pi_header();
                cache.append(&format!("{header}\n"));
                let _ = kak.send(&kak.build_append_to_buffer("*pi*", &format!("{header}\n")));
            }
            PiEvent::AgentEnd { .. } => {
                self.is_streaming = false;
                let _ = kak.send(&kak.build_set_option("pi_status", ""));
                // Flush any pending text
                if !pending_text.is_empty() {
                    cache.append(pending_text);
                    let _ = kak.send(&kak.build_append_to_buffer("*pi*", pending_text));
                    pending_text.clear();
                }
                debounce.reset();
                let sep = renderer.format_separator();
                cache.append(&format!("{sep}\n"));
                let _ = kak.send(&kak.build_append_to_buffer("*pi*", &format!("{sep}\n")));
            }
            PiEvent::MessageUpdate { assistant_message_event, .. } => {
                match assistant_message_event {
                    AssistantMessageEvent::TextDelta { delta, .. } => {
                        pending_text.push_str(&delta);
                        debounce.trigger();
                    }
                    AssistantMessageEvent::ThinkingDelta { delta, .. } => {
                        // Thinking tracked in cache but not rendered by default.
                        // Store for :pi-toggle-thinking re-render.
                        cache.append_thinking(&delta);
                    }
                    _ => {}
                }
            }
            PiEvent::ToolExecutionStart { tool_name, args, .. } => {
                // Flush any pending message text before starting tool output
                if !pending_text.is_empty() {
                    cache.append(pending_text);
                    let _ = kak.send(&kak.build_append_to_buffer("*pi*", pending_text));
                    pending_text.clear();
                    debounce.reset();
                }
                if tool_name == "bash" {
                    *in_bash_tool = true;
                    let cmd = args.get("command")
                        .and_then(|v| v.as_str())
                        .unwrap_or("...");
                    let header = renderer.format_bash_start(cmd);
                    cache.append(&format!("{header}\n"));
                    let _ = kak.send(&kak.build_append_to_buffer("*pi*", &format!("{header}\n")));
                }
            }
            PiEvent::ToolExecutionUpdate { tool_name, partial_result, .. } => {
                if tool_name == "bash" {
                    if let Some(result) = partial_result {
                        if let Some(content) = result.get("content")
                            .and_then(|c| c.as_array())
                            .and_then(|a| a.first())
                            .and_then(|c| c.get("text"))
                            .and_then(|t| t.as_str())
                        {
                            // partialResult is accumulated, not delta — replace pending_bash
                            pending_bash.clear();
                            let truncated = renderer.truncate_output(content, 50_000);
                            pending_bash.push_str(&truncated);
                            debounce.trigger();
                        }
                    }
                }
            }
            PiEvent::ToolExecutionEnd { tool_name, result, is_error, .. } => {
                // Flush pending bash output
                if !pending_bash.is_empty() {
                    cache.append(pending_bash);
                    let _ = kak.send(&kak.build_append_to_buffer("*pi*", pending_bash));
                    pending_bash.clear();
                    debounce.reset();
                }
                *in_bash_tool = false;

                if tool_name == "bash" {
                    let exit_code = if is_error { 1 } else { 0 };
                    let footer = renderer.format_bash_end(exit_code);
                    cache.append(&format!("{footer}\n"));
                    let _ = kak.send(&kak.build_append_to_buffer("*pi*", &format!("{footer}\n")));
                } else {
                    // File edit tools — extract path from result or args
                    let path = result.as_ref()
                        .and_then(|r| r.get("path"))
                        .and_then(|p| p.as_str())
                        .unwrap_or("unknown");
                    let line = renderer.format_file_edit(path);
                    cache.append(&format!("{line}\n"));
                    let _ = kak.send(&kak.build_append_to_buffer("*pi*", &format!("{line}\n")));
                    // Auto-reload if buffer is open.
                    // Note: build_reload_buffer uses edit! which fails silently
                    // if buffer has unsaved changes. In that case Kakoune just
                    // ignores the reload. We show an info warning for the user.
                    // TODO: query dirty status before reloading for proper warning
                    let _ = kak.send(&kak.build_reload_buffer(path));
                }
            }
            PiEvent::Response { success: false, error, command, .. } => {
                let msg = error.unwrap_or_else(|| format!("{command} failed"));
                let line = renderer.format_error(&msg);
                cache.append(&format!("{line}\n"));
                let _ = kak.send(&kak.build_append_to_buffer("*pi*", &format!("{line}\n")));
            }
            PiEvent::ExtensionUiRequest(req) => {
                self.handle_ui_request(req, kak, active_client);
            }
            _ => {} // Ignore other events
        }
    }

    fn handle_kak_message(
        &mut self,
        line: &str,
        kak: &KakSession,
        renderer: &Renderer,
        cache: &mut ConversationCache,
        pi: &mut PiProcess,
        client_states: &mut ClientStates,
        active_client: &mut String,
    ) {
        let msg: KakMessage = match serde_json::from_str(line) {
            Ok(m) => m,
            Err(_) => return,
        };

        match msg {
            KakMessage::Prompt { message, client, context } => {
                *active_client = client;

                // Build context-enriched prompt
                let ctx_str = ClientStates::format_context(&context);
                let full_message = if ctx_str.is_empty() {
                    message.clone()
                } else {
                    format!("{ctx_str}\n\n{message}")
                };

                // Render user section
                let section = renderer.format_user_section(&message);
                cache.append(&format!("{section}\n"));
                let _ = kak.send(&kak.build_append_to_buffer("*pi*", &format!("{section}\n")));

                // Send to PI
                let cmd = if self.is_streaming {
                    PiCommand::FollowUp { message: full_message }
                } else {
                    PiCommand::Prompt {
                        id: None,
                        message: full_message,
                        streaming_behavior: None,
                    }
                };

                if self.is_streaming {
                    let _ = kak.send(&kak.build_info(
                        active_client, "PI", "Queued — PI is still working",
                    ));
                }

                let json = serde_json::to_string(&cmd).unwrap();
                let _ = pi.write_command(&json);
            }
            KakMessage::Steer { message, client } => {
                *active_client = client;
                let cmd = if self.is_streaming {
                    PiCommand::Steer { message }
                } else {
                    PiCommand::FollowUp { message }
                };
                let json = serde_json::to_string(&cmd).unwrap();
                let _ = pi.write_command(&json);
            }
            KakMessage::Abort { client } => {
                *active_client = client;
                let json = serde_json::to_string(&PiCommand::Abort).unwrap();
                let _ = pi.write_command(&json);
            }
            KakMessage::NewSession { client } => {
                *active_client = client;
                cache.clear();
                let json = serde_json::to_string(&PiCommand::NewSession).unwrap();
                let _ = pi.write_command(&json);
                // Clear buffer: delete-buffer then recreate
                // (edit -scratch on existing buffer doesn't clear content)
                let _ = kak.send("delete-buffer *pi*");
                let _ = kak.send(&kak.build_edit_scratch(&client, "*pi*"));
            }
            KakMessage::CycleThinking { client } => {
                *active_client = client;
                let json = serde_json::to_string(&PiCommand::CycleThinkingLevel).unwrap();
                let _ = pi.write_command(&json);
            }
            KakMessage::Compact { client } => {
                *active_client = client;
                let json = serde_json::to_string(&PiCommand::Compact {
                    custom_instructions: None,
                }).unwrap();
                let _ = pi.write_command(&json);
            }
            KakMessage::SetModel { client, provider, model_id } => {
                *active_client = client;
                let json = serde_json::to_string(&PiCommand::SetModel {
                    provider,
                    model_id,
                }).unwrap();
                let _ = pi.write_command(&json);
            }
            KakMessage::State(state) => {
                client_states.update(state);
            }
            KakMessage::UiResponse { id, value, confirmed, cancelled, client } => {
                *active_client = client;
                let cmd = PiCommand::ExtensionUiResponse {
                    id,
                    value,
                    confirmed,
                    cancelled,
                };
                let json = serde_json::to_string(&cmd).unwrap();
                let _ = pi.write_command(&json);
            }
            KakMessage::ToggleThinking { client } => {
                *active_client = client;
                let showing = cache.toggle_thinking();
                // Re-render entire buffer from cache
                let content = cache.full_content();
                let _ = kak.send("delete-buffer *pi*");
                let _ = kak.send(&kak.build_edit_scratch(&client, "*pi*"));
                if !content.is_empty() {
                    let _ = kak.send(&kak.build_append_to_buffer("*pi*", &content));
                }
                let msg = if showing { "Thinking: visible" } else { "Thinking: hidden" };
                let _ = kak.send(&kak.build_info(&client, "PI", msg));
            }
            KakMessage::Shutdown { .. } => {
                self.running = false;
            }
        }
    }

    fn handle_ui_request(
        &self,
        req: crate::pi::protocol::ExtensionUiRequest,
        kak: &KakSession,
        client: &str,
    ) {
        use crate::pi::protocol::UiMethod;

        match req.method {
            UiMethod::Select { title, options, .. } => {
                let menu_items: Vec<(String, String)> = options.iter().map(|opt| {
                    let cmd = format!("pi-ui-respond {} {}", req.id, opt);
                    (opt.clone(), cmd)
                }).collect();
                let _ = kak.send(&kak.build_menu(client, &menu_items));
            }
            UiMethod::Confirm { title, message, .. } => {
                let prompt_text = if let Some(msg) = message {
                    format!("{title}: {msg} [y/n]: ")
                } else {
                    format!("{title} [y/n]: ")
                };
                let on_accept = format!(
                    "%{{ pi-ui-respond-confirm {} %val{{text}} }}",
                    req.id
                );
                let _ = kak.send(&kak.build_prompt(client, &prompt_text, &on_accept));
            }
            UiMethod::Input { title, placeholder, .. } => {
                let prompt_text = format!("{title}: ");
                let on_accept = format!(
                    "%{{ pi-ui-respond {} %val{{text}} }}",
                    req.id
                );
                let _ = kak.send(&kak.build_prompt(client, &prompt_text, &on_accept));
            }
            UiMethod::Notify { message, notify_type, .. } => {
                let _ = kak.send(&kak.build_info(client, "PI", &message));
            }
            UiMethod::SetStatus { status_text, .. } => {
                let value = status_text.unwrap_or_default();
                let _ = kak.send(&kak.build_set_option("pi_status", &value));
            }
            // Editor, SetTitle, SetWidget, SetEditorText — ignored or TODO
            _ => {}
        }
    }
}
```

- [ ] **Step 2: Wire up Start subcommand in main.rs**

Update the `Commands::Start` handler:

```rust
Commands::Start { session, client, cwd } => {
    // Daemonize: fork, setsid, redirect stdio
    unsafe {
        let pid = libc::fork();
        if pid < 0 {
            eprintln!("fork failed");
            process::exit(1);
        }
        if pid > 0 {
            // Parent exits immediately
            process::exit(0);
        }
        // Child: new session
        libc::setsid();
    }

    // Redirect stdout/stderr to log
    let tmp = std::env::temp_dir();
    let session_dir = tmp.join("kak-pi").join(&session);
    let _ = std::fs::create_dir_all(&session_dir);
    let log_path = session_dir.join("log");
    if let Ok(log_file) = std::fs::File::create(&log_path) {
        unsafe {
            let fd = std::os::unix::io::AsRawFd::as_raw_fd(&log_file);
            libc::dup2(fd, 1); // stdout
            libc::dup2(fd, 2); // stderr
        }
    }

    // Install signal handlers
    unsafe {
        libc::signal(libc::SIGTERM, libc::SIG_DFL);
        libc::signal(libc::SIGINT, libc::SIG_DFL);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }

    let mut server = server::Server::new(session, client, cwd);
    if let Err(e) = server.run() {
        eprintln!("server error: {e}");
        process::exit(1);
    }
}
```

Add to top of `main.rs`:
```rust
mod server;
mod client;
mod pi;
mod kakoune;
```

- [ ] **Step 3: Verify it compiles**

Run: `cargo build`
Expected: compiles (may have warnings)

- [ ] **Step 4: Commit**

```bash
git add src/server.rs src/main.rs
git commit -m "feat: mio event loop with PI stdout and unix socket multiplexing"
```

---

## Task 10: Kakoune RC Script

**Files:**
- Modify: `rc/pi.kak`

- [ ] **Step 1: Implement the full RC script**

```kak
# kak-pi: PI agent integration for Kakoune
# Load via: eval %sh{ kak-pi init }

require-module menu

declare-option str pi_status ""

# Helper: escape a string for safe embedding in JSON.
# Handles backslash, double-quote, newline, tab.
define-command -hidden pi-json-escape -params 1 %{
    evaluate-commands %sh{
        printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' '
    }
}

# Helper: build and send a JSON message via temp file.
# Usage: pi-send-json '{"type":"abort",...}'
# Using temp file + --stdin avoids shell argument length limits and
# ensures JSON with special characters is transmitted intact.
define-command -hidden pi-send-json -params 1 %{
    nop %sh{
        printf '%s\n' "$1" | kak-pi send --session "$kak_session" --stdin &
    }
}

# ── Core ──

define-command pi-start -docstring "Start PI agent daemon" %{
    evaluate-commands %sh{
        if [ -S "$TMPDIR/kak-pi/$kak_session/sock" ]; then
            echo 'echo -markup {Error}PI daemon already running'
            exit
        fi
        kak-pi start --session "$kak_session" --client "$kak_client" --cwd "$(pwd)" &
        sleep 0.3
        if [ -S "$TMPDIR/kak-pi/$kak_session/sock" ]; then
            echo 'echo -markup {Information}PI started'
        else
            echo 'echo -markup {Error}PI failed to start — check log'
        fi
    }
}

define-command pi-stop -docstring "Stop PI agent daemon" %{
    pi-send-json %sh{ printf '{"type":"shutdown","client":"%s"}' "$kak_client" }
}

define-command pi-open -docstring "Open/focus *pi* buffer" %{
    evaluate-commands %sh{
        if [ -S "$TMPDIR/kak-pi/$kak_session/sock" ]; then
            echo "edit -scratch *pi*"
        else
            echo 'echo -markup {Error}PI not running. Use :pi-start'
        fi
    }
}

# ── Prompting ──

define-command pi-ask -docstring "Send a prompt to PI" %{
    prompt "PI: " %{
        evaluate-commands %sh{
            # Escape user input and selection for JSON safety
            escaped_text=$(printf '%s' "$kak_text" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
            escaped_sel=$(printf '%s' "$kak_selection" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' '\\n')
            escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
            printf '{"type":"prompt","message":"%s","client":"%s","context":{"file":"%s","selection":"%s","cursor":{"line":%s,"col":%s},"language":"%s"}}\n' \
                "$escaped_text" "$kak_client" "$escaped_file" "$escaped_sel" \
                "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
                | kak-pi send --session "$kak_session" --stdin &
        }
    }
}

define-command pi-compose -docstring "Open multi-line prompt buffer" %{
    edit -scratch *pi-input*
    map buffer normal <ret> ': pi-send-compose<ret>'
    echo -markup "{Information}Type your prompt, press <ret> in normal mode to send"
}

define-command -hidden pi-send-compose %{
    evaluate-commands -save-regs t %{
        execute-keys '%"ty'
        evaluate-commands %sh{
            escaped_text=$(printf '%s' "$kak_reg_t" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' '\\n')
            printf '{"type":"prompt","message":"%s","client":"%s","context":{"file":"","selection":"","cursor":{"line":0,"col":0},"language":""}}\n' \
                "$escaped_text" "$kak_client" \
                | kak-pi send --session "$kak_session" --stdin &
        }
        delete-buffer *pi-input*
    }
}

define-command pi-steer -docstring "Send a steering message to redirect PI" %{
    prompt "Steer: " %{
        evaluate-commands %sh{
            escaped_text=$(printf '%s' "$kak_text" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' ' ')
            printf '{"type":"steer","message":"%s","client":"%s"}\n' \
                "$escaped_text" "$kak_client" \
                | kak-pi send --session "$kak_session" --stdin &
        }
    }
}

define-command pi-abort -docstring "Abort current PI operation" %{
    pi-send-json %sh{ printf '{"type":"abort","client":"%s"}' "$kak_client" }
}

# ── Selection-driven shortcuts ──

define-command pi-explain -docstring "Explain selected code" %{
    pi-send-with-action "Explain this code"
}

define-command pi-fix -docstring "Fix selected code" %{
    pi-send-with-action "Fix this code"
}

define-command pi-refactor -docstring "Refactor selected code" %{
    pi-send-with-action "Refactor this code"
}

define-command pi-test -docstring "Write tests for selected code" %{
    pi-send-with-action "Write tests for this code"
}

define-command pi-doc -docstring "Document selected code" %{
    pi-send-with-action "Document this code"
}

define-command -hidden pi-send-with-action -params 1 %{
    evaluate-commands %sh{
        action="$1"
        escaped_sel=$(printf '%s' "$kak_selection" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' '\\n')
        escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
        printf '{"type":"prompt","message":"%s","client":"%s","context":{"file":"%s","selection":"%s","cursor":{"line":%s,"col":%s},"language":"%s"}}\n' \
            "$action" "$kak_client" "$escaped_file" "$escaped_sel" \
            "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
            | kak-pi send --session "$kak_session" --stdin &
    }
}

# ── Session & Model ──

define-command pi-new-session -docstring "Clear conversation and start fresh" %{
    pi-send-json %sh{ printf '{"type":"new-session","client":"%s"}' "$kak_client" }
}

define-command pi-model -docstring "Switch PI model" %{
    prompt "Provider (e.g. anthropic, openai): " %{
        evaluate-commands -save-regs p %{
            set-register p %val{text}
            prompt "Model ID: " %{
                evaluate-commands %sh{
                    provider="$kak_reg_p"
                    model_id="$kak_text"
                    printf '{"type":"set-model","client":"%s","provider":"%s","model_id":"%s"}\n' \
                        "$kak_client" "$provider" "$model_id" \
                        | kak-pi send --session "$kak_session" --stdin &
                }
            }
        }
    }
}

define-command pi-thinking -docstring "Cycle PI thinking level" %{
    pi-send-json %sh{ printf '{"type":"cycle-thinking","client":"%s"}' "$kak_client" }
}

define-command pi-compact -docstring "Compact PI conversation context" %{
    pi-send-json %sh{ printf '{"type":"compact","client":"%s"}' "$kak_client" }
}

define-command pi-toggle-thinking -docstring "Show/hide thinking blocks in *pi* buffer" %{
    pi-send-json %sh{ printf '{"type":"toggle-thinking","client":"%s"}' "$kak_client" }
}

define-command pi-reload -params 1 -docstring "pi-reload <file>: reload buffer from disk (accept PI's version)" %{
    evaluate-commands -buffer %arg{1} %{ edit! %val{buffile} }
}

# ── Navigation in *pi* buffer ──

hook global BufCreate \*pi\* %{
    map buffer normal <ret> ': pi-navigate<ret>'
}

define-command -hidden pi-navigate %{
    evaluate-commands %sh{
        line="$kak_selection"
        # Match "── edit: <path> ──" or "── new: <path> ──"
        path=$(printf '%s' "$line" | sed -n 's/^── \(edit\|new\): \(.*\) ─*$/\2/p')
        if [ -n "$path" ] && [ -f "$path" ]; then
            echo "edit '$path'"
        fi
    }
}

# ── UI Response helpers (called by daemon-generated kak -p commands) ──

define-command pi-ui-respond -params 2 -docstring "Respond to PI UI request" %{
    evaluate-commands %sh{
        id="$1"
        value=$(printf '%s' "$2" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
        printf '{"type":"ui-response","id":"%s","value":"%s","client":"%s"}\n' \
            "$id" "$value" "$kak_client" \
            | kak-pi send --session "$kak_session" --stdin &
    }
}

define-command pi-ui-respond-confirm -params 2 -docstring "Respond to PI confirm request" %{
    evaluate-commands %sh{
        id="$1"
        answer="$2"
        case "$answer" in
            y|Y|yes|Yes|YES) confirmed="true" ;;
            *) confirmed="false" ;;
        esac
        printf '{"type":"ui-response","id":"%s","confirmed":%s,"client":"%s"}\n' \
            "$id" "$confirmed" "$kak_client" \
            | kak-pi send --session "$kak_session" --stdin &
    }
}

# ── Hooks ──
# State pushes use daemon-side debouncing (100ms).

hook global NormalIdle .* %{
    evaluate-commands %sh{
        [ -S "$TMPDIR/kak-pi/$kak_session/sock" ] || exit
        escaped_sel=$(printf '%s' "$kak_selection" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/	/\\t/g' | tr '\n' '\\n')
        escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
        printf '{"type":"state","client":"%s","file":"%s","selection":"%s","cursor":{"line":%s,"col":%s},"language":"%s"}\n' \
            "$kak_client" "$escaped_file" "$escaped_sel" \
            "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
            | kak-pi send --session "$kak_session" --stdin &
    }
}

hook global InsertIdle .* %{
    evaluate-commands %sh{
        [ -S "$TMPDIR/kak-pi/$kak_session/sock" ] || exit
        escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
        printf '{"type":"state","client":"%s","file":"%s","selection":"","cursor":{"line":%s,"col":%s},"language":"%s"}\n' \
            "$kak_client" "$escaped_file" \
            "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
            | kak-pi send --session "$kak_session" --stdin &
    }
}

hook global FocusIn .* %{
    evaluate-commands %sh{
        [ -S "$TMPDIR/kak-pi/$kak_session/sock" ] || exit
        escaped_file=$(printf '%s' "$kak_buffile" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')
        printf '{"type":"state","client":"%s","file":"%s","selection":"","cursor":{"line":%s,"col":%s},"language":"%s"}\n' \
            "$kak_client" "$escaped_file" \
            "$kak_cursor_line" "$kak_cursor_column" "$kak_opt_filetype" \
            | kak-pi send --session "$kak_session" --stdin &
    }
}
```

- [ ] **Step 2: Verify init outputs the RC script**

Run: `cargo run -- init | head -5`
Expected: starts with `# kak-pi: PI agent integration`

- [ ] **Step 3: Commit**

```bash
git add rc/pi.kak
git commit -m "feat: Kakoune RC script with all pi-* commands and hooks"
```

---

## Task 11: Integration Smoke Test

**Files:** None (manual testing)

- [ ] **Step 1: Build release**

Run: `cd /Users/saiful/Sites/rust/kak-pi && make build`
Expected: compiles, binary at `target/release/kak-pi`

- [ ] **Step 2: Install**

Run: `make install`
Expected: `kak-pi` in `~/.local/bin/`

- [ ] **Step 3: Verify `kak-pi init` in Kakoune**

In a Kakoune session:
```
:eval %sh{ kak-pi init }
```
Expected: no errors, `:pi-` commands available via tab completion

- [ ] **Step 4: Test daemon start/stop (requires `pi` installed)**

```
:pi-start
:pi-open
:pi-ask
```
Type "hello" — should see output in `*pi*` buffer.
`:pi-stop` should shut down cleanly.

- [ ] **Step 5: Run all unit tests**

Run: `cargo test`
Expected: all tests pass

- [ ] **Step 6: Final commit with any fixes**

```bash
git add -A
git commit -m "fix: integration test fixes"
```

---

## Task 12: Polish & Edge Cases

**Files:**
- Modify: `src/server.rs`
- Modify: `src/pi/process.rs`
- Modify: `src/kakoune/session.rs`
- Modify: `src/main.rs`

- [ ] **Step 1: Add kak -p failure counter**

In `KakSession::send()`, track consecutive `kak -p` spawn failures. In `Server`, if `kak.send()` fails 3+ times consecutively, set `self.running = false` (Kakoune session is gone).

- [ ] **Step 2: Wire PI stderr to log file**

In `Server::run()`, open the log file and pass it to `PiProcess::spawn_pi()` (the `log_file` parameter already added in Task 3).

- [ ] **Step 3: Add stale PID file cleanup in start**

Before creating the unix socket, check for existing PID file. If the PID is stale (process not running via `kill(pid, 0)`), clean up and proceed.

- [ ] **Step 4: Add UI request timeout support**

In `Server`, maintain a `HashMap<String, (Instant, Duration)>` for pending UI requests with timeouts. In the event loop, check for expired timeouts and send default/cancel responses to PI. Skip `editor` method requests (no auto-cancel).

- [ ] **Step 5: Add `--session-dir` CLI option**

Add optional `--session-dir <path>` to `Commands::Start`. Pass to `PiProcess::spawn_pi()` as `--session-dir` arg instead of `--no-session`.

- [ ] **Step 6: Run all tests**

Run: `cargo test`
Expected: PASS

- [ ] **Step 7: Final commit**

```bash
git add -A
git commit -m "feat: edge case handling (kak-p failures, stale PID, UI timeouts, session-dir)"
```
