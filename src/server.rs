use std::collections::HashMap;
use std::io::{self, Read};
use std::time::{Duration, Instant};

use mio::net::UnixListener;
use mio::{Events, Interest, Poll, Token};

use crate::kakoune::session::KakSession;
use crate::kakoune::socket::KakMessage;
use crate::kakoune::state::ClientStates;
use crate::pi::process::PiProcess;
use crate::pi::protocol::{AssistantMessageEvent, PiCommand, PiEvent, UiMethod};
use crate::pi::renderer::Renderer;

/// Extract text from PI's content array format: [{"type":"text","text":"..."}]
fn extract_text_content(value: &serde_json::Value) -> String {
    if let Some(arr) = value.get("content").and_then(|c| c.as_array()) {
        arr.iter()
            .filter_map(|item| {
                if item.get("type").and_then(|t| t.as_str()) == Some("text") {
                    item.get("text").and_then(|t| t.as_str())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("")
    } else {
        String::new()
    }
}

/// Try to detect a language from a bash command that reads file content.
/// Only triggers for cat/head/tail/bat — commands that dump file contents.
/// Other commands (ls, wc, find, grep) return "bash" even if they reference files.
fn lang_from_bash_cmd(cmd: &str) -> &'static str {
    let first_cmd = cmd.split_whitespace().next().unwrap_or("");
    // Only detect language for file-content-reading commands
    if !matches!(first_cmd, "cat" | "head" | "tail" | "bat" | "less") {
        return "bash";
    }
    for word in cmd.split_whitespace().skip(1) {
        if word.starts_with('-') {
            continue;
        }
        let lang = lang_from_path(word);
        if !lang.is_empty() {
            return lang;
        }
    }
    "bash"
}

/// Detect markdown code fence language from file extension
fn lang_from_path(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "rs" => "rust",
        "js" | "mjs" | "cjs" => "javascript",
        "ts" | "mts" | "cts" => "typescript",
        "jsx" => "jsx",
        "tsx" => "tsx",
        "py" => "python",
        "rb" => "ruby",
        "go" => "go",
        "java" => "java",
        "c" | "h" => "c",
        "cpp" | "cc" | "cxx" | "hpp" => "cpp",
        "cs" => "csharp",
        "sh" | "bash" | "zsh" => "bash",
        "lua" => "lua",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "json" => "json",
        "md" | "markdown" => "markdown",
        "html" | "htm" => "html",
        "css" => "css",
        "scss" | "sass" => "scss",
        "sql" => "sql",
        "swift" => "swift",
        "kt" | "kts" => "kotlin",
        "zig" => "zig",
        "nim" => "nim",
        "ex" | "exs" => "elixir",
        "hs" => "haskell",
        "ml" | "mli" => "ocaml",
        "kak" => "kak",
        "vim" => "vim",
        "el" => "lisp",
        "xml" => "xml",
        "dockerfile" | "Dockerfile" => "dockerfile",
        _ => "",
    }
}

const UNIX_LISTENER: Token = Token(0);
const PI_STDOUT: Token = Token(1);
const CLIENT_BASE: usize = 2;

/// Accumulates bytes and yields complete newline-terminated JSONL lines.
pub struct LineBuffer {
    buf: Vec<u8>,
}

impl LineBuffer {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn push(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    /// Finds `\n` positions, drains bytes up to and including `\n`,
    /// converts to String, and strips trailing `\r` for CRLF support.
    pub fn drain_lines(&mut self) -> impl Iterator<Item = String> + '_ {
        std::iter::from_fn(move || {
            let pos = self.buf.iter().position(|&b| b == b'\n')?;
            let line_bytes: Vec<u8> = self.buf.drain(..=pos).collect();
            let mut s = String::from_utf8_lossy(&line_bytes).into_owned();
            // Strip trailing \n
            if s.ends_with('\n') {
                s.pop();
            }
            // Strip trailing \r for CRLF
            if s.ends_with('\r') {
                s.pop();
            }
            Some(s)
        })
    }
}

/// A simple debounce timer that fires after an interval has elapsed since trigger.
pub struct DebounceTimer {
    interval: Duration,
    pub triggered_at: Option<Instant>,
}

impl DebounceTimer {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            triggered_at: None,
        }
    }

    /// Sets triggered_at if None.
    pub fn trigger(&mut self) {
        if self.triggered_at.is_none() {
            self.triggered_at = Some(Instant::now());
        }
    }

    pub fn is_pending(&self) -> bool {
        self.triggered_at.is_some()
    }

    /// Returns true if triggered_at has elapsed past the interval.
    pub fn should_fire(&self) -> bool {
        match self.triggered_at {
            Some(t) => t.elapsed() >= self.interval,
            None => false,
        }
    }

    /// Resets triggered_at to None.
    pub fn reset(&mut self) {
        self.triggered_at = None;
    }
}

pub struct Server {
    pub session_name: String,
    pub client_name: String,
    pub cwd: String,
    pub is_streaming: bool,
    pub running: bool,
    pub show_thinking: bool,
    pub context_window: u64, // model's context window size in tokens
    pub auto_compaction: bool,
    pub auto_retry: bool,
    pub last_prompt_was_slash: bool, // track if last prompt was a / command
    pub show_session_info: bool,     // show info popup on next get_session_stats response
    pub pending_fork_prompt: Option<String>, // message to send as prompt after fork completes
    pub fifo_writer: Option<std::fs::File>,
    pub fifo_path: std::path::PathBuf,
}

/// Write text to the FIFO. If the write fails (buffer closed by user), log and drop.
fn write_to_fifo(writer: &mut Option<std::fs::File>, text: &str) {
    if let Some(ref mut f) = writer {
        use std::io::Write;
        if f.write_all(text.as_bytes()).is_err() {
            eprintln!("FIFO write failed, buffer likely closed");
        }
    }
}

impl Server {
    pub fn new(session_name: String, client_name: String, cwd: String) -> Self {
        let tmp = std::env::temp_dir();
        let fifo_path = tmp.join("kak-pi").join(&session_name).join("fifo");
        Self {
            session_name,
            client_name,
            cwd,
            is_streaming: false,
            running: true,
            show_thinking: false,
            context_window: 0,
            auto_compaction: false,
            auto_retry: true,
            last_prompt_was_slash: false,
            show_session_info: false,
            pending_fork_prompt: None,
            fifo_writer: None,
            fifo_path,
        }
    }

    /// Create FIFO, tell Kakoune to open it, then open write end.
    fn open_fifo(&mut self, kak: &KakSession) {
        // Remove stale FIFO
        let _ = std::fs::remove_file(&self.fifo_path);

        // Create named pipe
        let c_path = std::ffi::CString::new(self.fifo_path.to_str().unwrap()).unwrap();
        unsafe {
            libc::mkfifo(c_path.as_ptr(), 0o644);
        }

        // Tell Kakoune to open the FIFO buffer (opens read end)
        let fifo_str = self.fifo_path.to_str().unwrap();
        let cmd = kak.build_edit_fifo(&self.client_name, fifo_str, "*pi*");
        let _ = kak.send(&cmd);

        // Small delay for Kakoune to open read end, then open write end
        std::thread::sleep(std::time::Duration::from_millis(200));
        self.fifo_writer = std::fs::OpenOptions::new()
            .write(true)
            .open(&self.fifo_path)
            .ok();
    }

    /// Close FIFO write end (buffer becomes scratch), delete old FIFO, create new one.
    fn reset_fifo(&mut self, kak: &KakSession) {
        // Close write end — Kakoune buffer becomes scratch
        self.fifo_writer = None;

        // Small delay for Kakoune to process BufCloseFifo
        std::thread::sleep(std::time::Duration::from_millis(100));

        // Delete the old buffer
        let del_cmd = "evaluate-commands -no-hooks %{ try %{ delete-buffer *pi* } }";
        let _ = kak.send(del_cmd);

        // Small delay for buffer deletion
        std::thread::sleep(std::time::Duration::from_millis(100));

        // Open new FIFO
        self.open_fifo(kak);
    }

    pub fn run(&mut self) -> io::Result<()> {
        // Session dir
        let tmp = std::env::temp_dir();
        let session_dir = tmp.join("kak-pi").join(&self.session_name);
        std::fs::create_dir_all(&session_dir)?;

        // PID file
        std::fs::write(session_dir.join("pid"), std::process::id().to_string())?;

        // Socket — remove stale
        let sock_path = session_dir.join("sock");
        let _ = std::fs::remove_file(&sock_path);

        // Bind unix listener
        let std_listener = std::os::unix::net::UnixListener::bind(&sock_path)?;
        std_listener.set_nonblocking(true)?;
        let mut listener = UnixListener::from_std(std_listener);

        // Spawn PI
        let log_file = std::fs::File::create(session_dir.join("pi.log")).ok();
        let mut pi = PiProcess::spawn_pi(&self.cwd, log_file)?;

        // Set PI stdout non-blocking
        let pi_fd = pi.stdout_fd();
        unsafe {
            let flags = libc::fcntl(pi_fd, libc::F_GETFL);
            libc::fcntl(pi_fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }

        // mio Poll setup
        let mut poll = Poll::new()?;
        let mut events = Events::with_capacity(64);

        poll.registry()
            .register(&mut listener, UNIX_LISTENER, Interest::READABLE)?;

        let mut pi_source = mio::unix::SourceFd(&pi_fd);
        poll.registry()
            .register(&mut pi_source, PI_STDOUT, Interest::READABLE)?;

        // Kakoune session helper
        let kak = KakSession::new(&self.session_name);
        let renderer = Renderer::new();
        let mut client_states = ClientStates::new();

        // Line buffers
        let mut pi_line_buf = LineBuffer::new();
        let mut client_buffers: HashMap<usize, (mio::net::UnixStream, LineBuffer)> = HashMap::new();
        let mut next_client_token: usize = CLIENT_BASE;

        // Pending text buffers
        let mut pending_text = String::new();
        let mut pending_bash = String::new();
        let mut in_bash_tool = false;
        let mut bash_cmd_str = String::new(); // saved command for deferred header writing
        let mut pending_tool_args: HashMap<String, serde_json::Value> = HashMap::new();

        // Debounce timer for buffer flushes
        let mut debounce = DebounceTimer::new(Duration::from_millis(30));

        eprintln!("server running for session={}", self.session_name);

        // Request initial state (model, thinking level)
        if let Ok(json) = serde_json::to_string(&PiCommand::GetState) {
            let _ = pi.write_command(&json);
        }

        while self.running {
            let timeout = if debounce.is_pending() {
                Duration::from_millis(50)
            } else {
                Duration::from_millis(500)
            };

            poll.poll(&mut events, Some(timeout))?;

            for event in events.iter() {
                match event.token() {
                    UNIX_LISTENER => {
                        // Accept all pending connections
                        loop {
                            match listener.accept() {
                                Ok((mut stream, _)) => {
                                    let tok = next_client_token;
                                    next_client_token += 1;
                                    poll.registry().register(
                                        &mut stream,
                                        Token(tok),
                                        Interest::READABLE,
                                    )?;
                                    client_buffers
                                        .insert(tok, (stream, LineBuffer::new()));
                                }
                                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => break,
                                Err(e) => {
                                    eprintln!("accept error: {e}");
                                    break;
                                }
                            }
                        }
                    }
                    PI_STDOUT => {
                        let mut buf = [0u8; 8192];
                        loop {
                            match pi.read_stdout(&mut buf) {
                                Ok(0) => {
                                    eprintln!("PI stdout closed");
                                    self.running = false;
                                    break;
                                }
                                Ok(n) => {
                                    pi_line_buf.push(&buf[..n]);
                                }
                                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => break,
                                Err(e) => {
                                    eprintln!("PI read error: {e}");
                                    self.running = false;
                                    break;
                                }
                            }
                        }
                        let lines: Vec<String> = pi_line_buf.drain_lines().collect();
                        for line in lines {
                            Self::handle_pi_event(
                                self,
                                &line,
                                &kak,
                                &renderer,
                                &mut pending_text,
                                &mut pending_bash,
                                &mut in_bash_tool,
                                &mut bash_cmd_str,
                                &mut debounce,
                                &mut pi,
                                &mut pending_tool_args,
                            );
                        }
                    }
                    token => {
                        let tok = token.0;
                        if let Some((stream, lb)) = client_buffers.get_mut(&tok) {
                            let mut buf = [0u8; 4096];
                            let closed = loop {
                                match stream.read(&mut buf) {
                                    Ok(0) => break true,
                                    Ok(n) => lb.push(&buf[..n]),
                                    Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                                        break false
                                    }
                                    Err(_) => break true,
                                }
                            };
                            let lines: Vec<String> = lb.drain_lines().collect();
                            for line in lines {
                                Self::handle_kak_message_static(
                                    self,
                                    &line,
                                    &kak,
                                    &renderer,
                                    &mut client_states,
                                    &mut pending_text,
                                    &mut pi,
                                );
                            }
                            if closed {
                                if let Some((mut s, _)) = client_buffers.remove(&tok) {
                                    let _ = poll.registry().deregister(&mut s);
                                }
                            }
                        }
                    }
                }
            }

            // Debounced buffer flush — write pending text to FIFO
            if debounce.should_fire() {
                if !pending_text.is_empty() {
                    let text = std::mem::take(&mut pending_text);
                    write_to_fifo(&mut self.fifo_writer, &text);
                }
                // pending_bash is NOT flushed here — only on ToolExecutionEnd
                // (so we can collapse the full output at the end)
                debounce.reset();
            }

            // Check for signal-requested shutdown (SIGTERM/SIGINT/SIGHUP)
            if crate::SHUTDOWN_REQUESTED.load(std::sync::atomic::Ordering::SeqCst) {
                eprintln!("shutdown signal received");
                self.running = false;
            }

            // Check if PI exited
            if let Ok(Some(_status)) = pi.try_wait() {
                eprintln!("PI process exited");
                self.running = false;
            }
        }

        // Cleanup
        pi.kill();
        self.fifo_writer = None; // close write end
        let _ = std::fs::remove_file(&self.fifo_path);
        let _ = std::fs::remove_file(&sock_path);
        let _ = std::fs::remove_file(session_dir.join("pid"));
        eprintln!("server shutdown complete");
        Ok(())
    }

    fn handle_pi_event(
        &mut self,
        line: &str,
        kak: &KakSession,
        renderer: &Renderer,
        pending_text: &mut String,
        pending_bash: &mut String,
        in_bash_tool: &mut bool,
        bash_cmd_str: &mut String,
        debounce: &mut DebounceTimer,
        pi: &mut PiProcess,
        pending_tool_args: &mut HashMap<String, serde_json::Value>,
    ) {
        let event: PiEvent = match serde_json::from_str(line) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("failed to parse PI event: {e}: {line}");
                return;
            }
        };

        match event {
            PiEvent::AgentStart => {
                self.is_streaming = true;
                self.last_prompt_was_slash = false; // agent started, slash command DID produce output
                let cmd = kak.build_set_option("pi_status", "[streaming]");
                let _ = kak.send(&cmd);
                // Ensure FIFO is open
                if self.fifo_writer.is_none() {
                    self.open_fifo(kak);
                }
                let header = renderer.format_pi_header();
                write_to_fifo(&mut self.fifo_writer, &header);
            }
            PiEvent::AgentEnd { .. } => {
                self.is_streaming = false;
                let cmd = kak.build_set_option("pi_status", "");
                let _ = kak.send(&cmd);
                // Flush pending text
                if !pending_text.is_empty() {
                    let text = std::mem::take(pending_text);
                    write_to_fifo(&mut self.fifo_writer, &text);
                }
                debounce.reset();
                write_to_fifo(&mut self.fifo_writer, "\n\n");
                // Update token/cost stats
                if let Ok(json) = serde_json::to_string(&PiCommand::GetSessionStats) {
                    let _ = pi.write_command(&json);
                }
            }
            PiEvent::MessageUpdate {
                assistant_message_event,
                ..
            } => match assistant_message_event {
                AssistantMessageEvent::TextDelta { delta } => {
                    pending_text.push_str(&delta);
                    debounce.trigger();
                }
                AssistantMessageEvent::ThinkingStart => {
                    if self.show_thinking {
                        // Flush any pending text first
                        if !pending_text.is_empty() {
                            let text = std::mem::take(pending_text);
                            write_to_fifo(&mut self.fifo_writer, &text);
                            debounce.reset();
                        }
                        write_to_fifo(&mut self.fifo_writer, "<thinking>\n");
                    }
                }
                AssistantMessageEvent::ThinkingDelta { delta } => {
                    if self.show_thinking {
                        pending_text.push_str(&delta);
                        debounce.trigger();
                    }
                }
                AssistantMessageEvent::ThinkingEnd => {
                    if self.show_thinking {
                        // Flush thinking text
                        if !pending_text.is_empty() {
                            let text = std::mem::take(pending_text);
                            write_to_fifo(&mut self.fifo_writer, &text);
                            debounce.reset();
                        }
                        write_to_fifo(&mut self.fifo_writer, "\n</thinking>\n");
                    }
                }
                _ => {}
            },
            PiEvent::ToolExecutionStart {
                tool_call_id, tool_name, args, ..
            } => {
                // Save args for use in ToolExecutionEnd
                if let Some(a) = &args {
                    pending_tool_args.insert(tool_call_id.clone(), a.clone());
                }
                if tool_name == "Bash" || tool_name == "bash" {
                    // Flush pending text first
                    if !pending_text.is_empty() {
                        let text = std::mem::take(pending_text);
                        write_to_fifo(&mut self.fifo_writer, &text);
                        debounce.reset();
                    }
                    *in_bash_tool = true;
                    // Save command string — header written at ToolExecutionEnd
                    *bash_cmd_str = args
                        .as_ref()
                        .and_then(|a| a.get("command"))
                        .and_then(|c| c.as_str())
                        .unwrap_or("")
                        .to_string();
                }
            }
            PiEvent::ToolExecutionUpdate {
                tool_name,
                partial_result,
                ..
            } => {
                if (tool_name == "Bash" || tool_name == "bash") && *in_bash_tool {
                    if let Some(pr) = partial_result {
                        // partialResult.content is an array: [{"type":"text","text":"..."}]
                        let content = extract_text_content(&pr);
                        if !content.is_empty() {
                            let truncated = renderer.truncate_output(&content, 50_000);
                            *pending_bash = truncated;
                            debounce.trigger();
                        }
                    }
                }
            }
            PiEvent::ToolExecutionEnd {
                tool_call_id, tool_name, result, is_error, ..
            } => {
                let saved_args = pending_tool_args.remove(&tool_call_id);
                if tool_name == "Bash" || tool_name == "bash" {
                    // Get output: streaming updates or result
                    let output = if !pending_bash.is_empty() {
                        std::mem::take(pending_bash)
                    } else if let Some(res) = result.as_ref() {
                        extract_text_content(res)
                    } else {
                        String::new()
                    };
                    // Write complete block: header + output + footer
                    let lang = lang_from_bash_cmd(bash_cmd_str);
                    let header = renderer.format_bash_start(bash_cmd_str, lang);
                    write_to_fifo(&mut self.fifo_writer, &header);
                    if output.is_empty() {
                        write_to_fifo(&mut self.fifo_writer, "(no output)\n");
                    } else {
                        let collapsed = renderer.collapse_output(&output, 10);
                        write_to_fifo(&mut self.fifo_writer, &collapsed);
                    }
                    let exit_code = if is_error { 1 } else { 0 };
                    let footer = renderer.format_bash_end(exit_code);
                    write_to_fifo(&mut self.fifo_writer, &footer);
                    *in_bash_tool = false;
                    pending_bash.clear();
                    debounce.reset();
                } else if tool_name == "edit" || tool_name == "Edit" {
                    // Path is in args (from ToolExecutionStart), not in result
                    let args = saved_args.as_ref();
                    let raw_path = args
                        .and_then(|a| a.get("file_path").or_else(|| a.get("filePath")).or_else(|| a.get("path")))
                        .and_then(|p| p.as_str())
                        .or_else(|| result.as_ref().and_then(|r| r.get("path")).and_then(|p| p.as_str()))
                        .unwrap_or("unknown");
                    // Resolve relative paths against daemon cwd
                    let path = if raw_path != "unknown" && !raw_path.starts_with('/') {
                        let full = std::path::Path::new(&self.cwd).join(raw_path);
                        full.to_string_lossy().to_string()
                    } else {
                        raw_path.to_string()
                    };
                    let line = renderer.format_file_edit(&path);
                    write_to_fifo(&mut self.fifo_writer, &line);
                } else if tool_name == "write" || tool_name == "Write" || tool_name == "create" || tool_name == "Create" {
                    let args = saved_args.as_ref();
                    let raw_path = args
                        .and_then(|a| a.get("file_path").or_else(|| a.get("filePath")).or_else(|| a.get("path")))
                        .and_then(|p| p.as_str())
                        .or_else(|| result.as_ref().and_then(|r| r.get("path")).and_then(|p| p.as_str()))
                        .unwrap_or("unknown");
                    let path = if raw_path != "unknown" && !raw_path.starts_with('/') {
                        let full = std::path::Path::new(&self.cwd).join(raw_path);
                        full.to_string_lossy().to_string()
                    } else {
                        raw_path.to_string()
                    };
                    let line = renderer.format_new_file(&path);
                    write_to_fifo(&mut self.fifo_writer, &line);
                    // Auto-reload buffer
                    let reload_cmd = kak.build_reload_buffer(&path);
                    let _ = kak.send(&reload_cmd);
                } else if tool_name == "read" || tool_name == "Read" {
                    // Get file path and line range from saved args (ToolExecutionStart)
                    let args = saved_args.as_ref();
                    let path = args
                        .and_then(|a| a.get("file_path").or_else(|| a.get("filePath")).or_else(|| a.get("path")))
                        .and_then(|p| p.as_str())
                        .unwrap_or("file");
                    let offset = args.and_then(|a| a.get("offset")).and_then(|v| v.as_u64());
                    let limit = args.and_then(|a| a.get("limit")).and_then(|v| v.as_u64());
                    // Build label with line range if present
                    let label = match (offset, limit) {
                        (Some(off), Some(lim)) => format!("{path}:{}-{}", off + 1, off + lim),
                        (Some(off), None) => format!("{path}:{}", off + 1),
                        _ => path.to_string(),
                    };
                    // Get content from result
                    let content = result.as_ref()
                        .map(|r| extract_text_content(r))
                        .unwrap_or_default();
                    if !content.is_empty() {
                        let lang = lang_from_path(path);
                        let section = renderer.format_read(&label, &content, lang, 10);
                        write_to_fifo(&mut self.fifo_writer, &section);
                    }
                }
                // glob, grep tools — silent (PI gathering context)
            }
            PiEvent::Response {
                success, error, command, data, ..
            } => {
                if !success {
                    let msg = error.as_deref().unwrap_or("unknown error");
                    let line = renderer.format_error(msg);
                    write_to_fifo(&mut self.fifo_writer, &line);
                    let _ = kak.send(&kak.build_info(&self.client_name, "PI Error", msg));
                } else {
                    // Extract useful info from successful responses
                    match command.as_str() {
                        "get_state" => {
                            if let Some(d) = data.as_ref() {
                                // Model name
                                if let Some(model_name) = d.get("model")
                                    .and_then(|m| m.get("name"))
                                    .and_then(|n| n.as_str())
                                {
                                    let _ = kak.send(&kak.build_set_option("pi_model", model_name));
                                }
                                // Provider
                                if let Some(provider) = d.get("model")
                                    .and_then(|m| m.get("provider"))
                                    .and_then(|p| p.as_str())
                                {
                                    let _ = kak.send(&kak.build_set_option("pi_provider", provider));
                                }
                                // Context window size — store for percentage calc
                                if let Some(ctx_window) = d.get("model")
                                    .and_then(|m| m.get("contextWindow"))
                                    .and_then(|c| c.as_u64())
                                {
                                    self.context_window = ctx_window;
                                }
                                // Thinking level
                                if let Some(level) = d.get("thinkingLevel").and_then(|l| l.as_str()) {
                                    let val = format!("think:{level}");
                                    let _ = kak.send(&kak.build_set_option("pi_thinking", &val));
                                }
                                // Auto compaction
                                let auto = d.get("autoCompactionEnabled")
                                    .and_then(|a| a.as_bool())
                                    .unwrap_or(false);
                                self.auto_compaction = auto;
                            }
                        }
                        "set_model" => {
                            if let Some(d) = data.as_ref() {
                                let model = d.get("model").unwrap_or(d);
                                let name = model.get("name")
                                    .and_then(|n| n.as_str())
                                    .unwrap_or("");
                                let _ = kak.send(&kak.build_set_option("pi_model", name));
                                if let Some(provider) = model.get("provider").and_then(|p| p.as_str()) {
                                    let _ = kak.send(&kak.build_set_option("pi_provider", provider));
                                }
                                if let Some(ctx) = model.get("contextWindow").and_then(|c| c.as_u64()) {
                                    self.context_window = ctx;
                                }
                            }
                        }
                        "cycle_model" => {
                            if let Some(d) = data.as_ref() {
                                let model = d.get("model").unwrap_or(d);
                                let name = model.get("name")
                                    .and_then(|n| n.as_str())
                                    .unwrap_or("");
                                if !name.is_empty() {
                                    let _ = kak.send(&kak.build_set_option("pi_model", name));
                                    if let Some(provider) = model.get("provider").and_then(|p| p.as_str()) {
                                        let _ = kak.send(&kak.build_set_option("pi_provider", provider));
                                    }
                                    if let Some(ctx) = model.get("contextWindow").and_then(|c| c.as_u64()) {
                                        self.context_window = ctx;
                                    }
                                } else {
                                    let _ = kak.send(&kak.build_info(&self.client_name, "PI", "only one model available"));
                                }
                            } else {
                                let _ = kak.send(&kak.build_info(&self.client_name, "PI", "only one model available"));
                            }
                        }
                        "cycle_thinking_level" => {
                            if let Some(d) = data.as_ref() {
                                if let Some(level) = d.get("level").and_then(|l| l.as_str()) {
                                    let val = format!("think:{level}");
                                    let _ = kak.send(&kak.build_set_option("pi_thinking", &val));
                                } else {
                                    let _ = kak.send(&kak.build_info(&self.client_name, "PI", "model doesn't support thinking levels"));
                                }
                            } else {
                                let _ = kak.send(&kak.build_info(&self.client_name, "PI", "model doesn't support thinking levels"));
                            }
                        }
                        "get_session_stats" => {
                            if let Some(d) = data.as_ref() {
                                let cost = d.get("cost").and_then(|c| c.as_f64()).unwrap_or(0.0);
                                let input = d.get("tokens")
                                    .and_then(|t| t.get("input"))
                                    .and_then(|t| t.as_u64())
                                    .unwrap_or(0);
                                let output = d.get("tokens")
                                    .and_then(|t| t.get("output"))
                                    .and_then(|t| t.as_u64())
                                    .unwrap_or(0);
                                let cache_read = d.get("tokens")
                                    .and_then(|t| t.get("cacheRead"))
                                    .and_then(|t| t.as_u64())
                                    .unwrap_or(0);
                                fn fmt_k(n: u64) -> String {
                                    if n >= 1000 { format!("{}k", n / 1000) } else { n.to_string() }
                                }
                                let val = format!("↑{} ↓{} R{} ${cost:.3}",
                                    fmt_k(input), fmt_k(output), fmt_k(cache_read));
                                let _ = kak.send(&kak.build_set_option("pi_tokens", &val));

                                // Context usage percentage
                                let total = d.get("tokens")
                                    .and_then(|t| t.get("total"))
                                    .and_then(|t| t.as_u64())
                                    .unwrap_or(0);
                                if self.context_window > 0 {
                                    let pct = (total as f64 / self.context_window as f64) * 100.0;
                                    let auto = if self.auto_compaction { " (auto)" } else { "" };
                                    let ctx_val = format!("{pct:.1}%/{}k{auto}", self.context_window / 1000);
                                    let _ = kak.send(&kak.build_set_option("pi_context", &ctx_val));
                                }

                                // Only show info popup when explicitly requested via pi-session
                                if self.show_session_info {
                                    self.show_session_info = false;
                                    let session_file = d.get("sessionFile").and_then(|s| s.as_str()).unwrap_or("in-memory");
                                    let session_id = d.get("sessionId").and_then(|s| s.as_str()).unwrap_or("unknown");
                                    let total_msgs = d.get("totalMessages").and_then(|t| t.as_u64()).unwrap_or(0);
                                    let user_msgs = d.get("userMessages").and_then(|t| t.as_u64()).unwrap_or(0);
                                    let asst_msgs = d.get("assistantMessages").and_then(|t| t.as_u64()).unwrap_or(0);
                                    let tool_calls = d.get("toolCalls").and_then(|t| t.as_u64()).unwrap_or(0);
                                    let info_text = format!(
                                        "Session: {session_id}\nFile: {session_file}\nMessages: {total_msgs} (up:{user_msgs} down:{asst_msgs})\nTools: {tool_calls}\nTokens: up:{} down:{} cache:{}\nCost: ${cost:.3}",
                                        fmt_k(input), fmt_k(output), fmt_k(cache_read)
                                    );
                                    let _ = kak.send(&kak.build_info(&self.client_name, "PI Session", &info_text));
                                }
                            }
                        }
                        "set_thinking_level" => {
                            if let Some(d) = data.as_ref() {
                                if let Some(level) = d.get("level").and_then(|l| l.as_str()) {
                                    let val = format!("think:{level}");
                                    let _ = kak.send(&kak.build_set_option("pi_thinking", &val));
                                } else {
                                    let _ = kak.send(&kak.build_info(&self.client_name, "PI", "model doesn't support thinking levels"));
                                }
                            } else {
                                let _ = kak.send(&kak.build_info(&self.client_name, "PI", "model doesn't support thinking levels"));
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
                                let lines: Vec<&str> = output.lines().take(20).collect();
                                let truncated = lines.join("\n");
                                let _ = kak.send(&kak.build_info(&self.client_name, "bash", &truncated));
                            }
                        }
                        "set_session_name" => {
                            let name = data.as_ref()
                                .and_then(|d| d.get("name"))
                                .and_then(|n| n.as_str())
                                .unwrap_or("updated");
                            let _ = kak.send(&kak.build_info(&self.client_name, "PI", &format!("session name: {name}")));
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
                            let cancelled = data.as_ref()
                                .and_then(|d| d.get("cancelled"))
                                .and_then(|c| c.as_bool())
                                .unwrap_or(false);
                            if !cancelled {
                                self.reset_fifo(kak);
                                if let Ok(json) = serde_json::to_string(&PiCommand::GetState) {
                                    let _ = pi.write_command(&json);
                                }
                                // Request messages to replay conversation in buffer
                                if let Ok(json) = serde_json::to_string(&PiCommand::GetMessages) {
                                    let _ = pi.write_command(&json);
                                }
                            }
                        }
                        "fork" => {
                            let cancelled = data.as_ref()
                                .and_then(|d| d.get("cancelled"))
                                .and_then(|c| c.as_bool())
                                .unwrap_or(false);
                            if !cancelled {
                                self.reset_fifo(kak);
                                if let Ok(json) = serde_json::to_string(&PiCommand::GetState) {
                                    let _ = pi.write_command(&json);
                                }
                                // Replay conversation in buffer
                                if let Ok(json) = serde_json::to_string(&PiCommand::GetMessages) {
                                    let _ = pi.write_command(&json);
                                }
                            } else {
                                let _ = kak.send(&kak.build_info(&self.client_name, "PI", "fork cancelled"));
                            }
                        }
                        "get_available_models" => {
                            if let Some(d) = data.as_ref() {
                                let models = d.as_array()
                                    .or_else(|| d.get("data").and_then(|a| a.as_array()))
                                    .or_else(|| d.get("models").and_then(|a| a.as_array()));
                                if let Some(models) = models {
                                    let menu_options: Vec<(String, String)> = models.iter()
                                        .filter_map(|m| {
                                            let name = m.get("name").and_then(|n| n.as_str())?;
                                            let provider = m.get("provider").and_then(|p| p.as_str())?;
                                            let id = m.get("id").and_then(|i| i.as_str())?;
                                            let label = format!("{name} ({provider})");
                                            let escaped_id = id.replace('\'', "''");
                                            let escaped_provider = provider.replace('\'', "''");
                                            let cmd = format!("pi-select-model {escaped_provider} {escaped_id}");
                                            Some((label, cmd))
                                        })
                                        .collect();
                                    if !menu_options.is_empty() {
                                        let cmd = kak.build_menu(&self.client_name, &menu_options);
                                        let _ = kak.send(&cmd);
                                    } else {
                                        eprintln!("kak-pi: get_available_models returned empty model list");
                                        let _ = kak.send(&kak.build_info(&self.client_name, "PI", "no models found"));
                                    }
                                } else {
                                    eprintln!("kak-pi: get_available_models unexpected data format: {d}");
                                    let _ = kak.send(&kak.build_info(&self.client_name, "PI", "no models found"));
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
                                            let source = c.get("source").and_then(|s| s.as_str()).unwrap_or("");
                                            let desc = c.get("description").and_then(|d| d.as_str()).unwrap_or("");
                                            let desc_clean: String = desc.replace('\n', " ").replace('\'', "").replace('"', "");
                                            let desc_short: String = desc_clean.chars().take(40).collect();
                                            let label = match source {
                                                "prompt" => format!("/{name} [prompt] {desc_short}"),
                                                "skill" => format!("/{name}"),
                                                _ => format!("/{name} [ext] {desc_short}"),
                                            };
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
                                            let raw = m.get("text").and_then(|t| t.as_str()).unwrap_or("");
                                            // Strip prepended context (File:/Language:/Selected code:)
                                            let text = if raw.starts_with("File:") || raw.starts_with("Language:") || raw.starts_with("Selected code:") {
                                                raw.rsplit_once("\n\n").map(|(_, msg)| msg).unwrap_or(raw)
                                            } else {
                                                raw
                                            };
                                            let sanitized: String = text.replace('\n', " ").replace('`', "").replace('\'', "");
                                            let truncated: String = sanitized.chars().take(50).collect();
                                            let label = if sanitized.chars().count() > 50 {
                                                format!("{truncated}...")
                                            } else {
                                                truncated
                                            };
                                            // Send fork with entry_id and message text directly
                                            let escaped_id = entry_id.replace('\'', "''");
                                            let escaped_text = text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ");
                                            let cmd = format!(
                                                "nop %sh{{ printf '{{\"type\":\"fork\",\"client\":\"%s\",\"entry_id\":\"{escaped_id}\",\"message\":\"{escaped_text}\"}}' \"$kak_client\" | kak-pi send --session \"$kak_session\" --stdin & }}"
                                            );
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
                        "get_messages" => {
                            // Replay conversation history into FIFO buffer
                            if let Some(d) = data.as_ref() {
                                if let Some(messages) = d.get("messages").and_then(|m| m.as_array()) {
                                    for msg in messages {
                                        let role = msg.get("role").and_then(|r| r.as_str()).unwrap_or("");
                                        match role {
                                            "user" => {
                                                let raw = msg.get("content")
                                                    .and_then(|c| {
                                                        if let Some(s) = c.as_str() {
                                                            Some(s.to_string())
                                                        } else if let Some(arr) = c.as_array() {
                                                            Some(arr.iter()
                                                                .filter_map(|item| {
                                                                    if item.get("type").and_then(|t| t.as_str()) == Some("text") {
                                                                        item.get("text").and_then(|t| t.as_str()).map(|s| s.to_string())
                                                                    } else { None }
                                                                })
                                                                .collect::<Vec<_>>()
                                                                .join(""))
                                                        } else { None }
                                                    })
                                                    .unwrap_or_default();
                                                // Strip prepended context (File:/Language:/Selected code:)
                                                // The actual user message is after the last \n\n
                                                let text = if raw.starts_with("File:") || raw.starts_with("Language:") || raw.starts_with("Selected code:") {
                                                    raw.rsplit_once("\n\n")
                                                        .map(|(_, msg)| msg.to_string())
                                                        .unwrap_or(raw)
                                                } else {
                                                    raw
                                                };
                                                if !text.is_empty() {
                                                    let section = renderer.format_user_section(&text);
                                                    write_to_fifo(&mut self.fifo_writer, &section);
                                                }
                                            }
                                            "assistant" => {
                                                // Only extract text content, skip tool calls
                                                let text = msg.get("content")
                                                    .and_then(|c| {
                                                        if let Some(s) = c.as_str() {
                                                            Some(s.to_string())
                                                        } else if let Some(arr) = c.as_array() {
                                                            let texts: Vec<String> = arr.iter()
                                                                .filter_map(|item| {
                                                                    if item.get("type").and_then(|t| t.as_str()) == Some("text") {
                                                                        item.get("text").and_then(|t| t.as_str()).map(|s| s.to_string())
                                                                    } else { None }
                                                                })
                                                                .collect();
                                                            if texts.is_empty() { None } else { Some(texts.join("")) }
                                                        } else { None }
                                                    });
                                                // Only show PI header if there's actual text (skip tool-call-only messages)
                                                if let Some(text) = text {
                                                    if !text.is_empty() {
                                                        let header = renderer.format_pi_header();
                                                        write_to_fifo(&mut self.fifo_writer, &header);
                                                        write_to_fifo(&mut self.fifo_writer, &text);
                                                        write_to_fifo(&mut self.fifo_writer, "\n\n");
                                                    }
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                            // After replaying, show prompt for pending fork message
                            if let Some(fork_msg) = self.pending_fork_prompt.take() {
                                let escaped_msg = crate::kakoune::session::kak_escape(&fork_msg);
                                let on_accept = "pi-select-fork";
                                let escaped_on_accept = crate::kakoune::session::kak_escape(on_accept);
                                let escaped_client = crate::kakoune::session::kak_escape(&self.client_name);
                                let prompt_cmd = format!(
                                    "evaluate-commands -client {escaped_client} %{{ prompt -init {escaped_msg} 'Fork: ' {escaped_on_accept} }}"
                                );
                                let _ = kak.send(&prompt_cmd);
                            }
                        }
                        "compact" => {
                            if let Some(d) = data.as_ref() {
                                let summary = d.get("summary").and_then(|s| s.as_str()).unwrap_or("context compacted");
                                let _ = kak.send(&kak.build_info(&self.client_name, "PI Compact", summary));
                            } else {
                                let _ = kak.send(&kak.build_info(&self.client_name, "PI", "context compacted"));
                            }
                            // Refresh stats after compaction
                            if let Ok(json) = serde_json::to_string(&PiCommand::GetSessionStats) {
                                let _ = pi.write_command(&json);
                            }
                        }
                        "prompt" => {
                            if self.last_prompt_was_slash {
                                self.last_prompt_was_slash = false;
                                // Extension commands with custom TUI are no-ops in RPC mode.
                                // If no agent_start event follows, the command had no effect.
                                let _ = kak.send(&kak.build_info(&self.client_name, "PI",
                                    "command ran but produced no output (interactive-only).\nUse pi-ask to ask PI about this feature instead."));
                            }
                        }
                        _ => {}
                    }
                }
            }
            PiEvent::AutoCompactionStart { .. } => {
                let _ = kak.send(&kak.build_set_option("pi_status", "[compacting...]"));
            }
            PiEvent::AutoCompactionEnd { .. } => {
                let status = if self.is_streaming { "[streaming]" } else { "" };
                let _ = kak.send(&kak.build_set_option("pi_status", status));
            }
            PiEvent::AutoRetryStart { attempt, max_attempts, .. } => {
                let val = format!("[retry {attempt}/{max_attempts}]");
                let _ = kak.send(&kak.build_set_option("pi_status", &val));
            }
            PiEvent::AutoRetryEnd { .. } => {
                let status = if self.is_streaming { "[streaming]" } else { "" };
                let _ = kak.send(&kak.build_set_option("pi_status", status));
            }
            PiEvent::ExtensionUiRequest(req) => {
                Self::handle_ui_request(&req.id, &req.method, kak, &self.client_name, pi);
            }
            PiEvent::ExtensionError => {
                let _ = kak.send(&kak.build_info(&self.client_name, "PI", "extension error occurred"));
            }
            _ => {}
        }
    }

    fn handle_kak_message_static(
        &mut self,
        line: &str,
        kak: &KakSession,
        renderer: &Renderer,
        client_states: &mut ClientStates,
        _pending_text: &mut String,
        pi: &mut PiProcess,
    ) {
        let msg: KakMessage = match serde_json::from_str(line) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("failed to parse kak message: {e}: {line}");
                return;
            }
        };

        match msg {
            KakMessage::Prompt {
                message,
                client,
                context,
            } => {
                // Slash commands (start with /) are sent as-is — no context prepend
                self.last_prompt_was_slash = message.starts_with('/');
                let full_message = if self.last_prompt_was_slash {
                    message.clone()
                } else {
                    let ctx_str = ClientStates::format_context(&context);
                    if ctx_str.is_empty() {
                        message.clone()
                    } else {
                        format!("{ctx_str}\n\n{message}")
                    }
                };

                // Ensure FIFO buffer is open
                if self.fifo_writer.is_none() {
                    self.client_name = client.clone();
                    self.open_fifo(kak);
                }

                // Write user section to FIFO
                let user_section = renderer.format_user_section(&message);
                write_to_fifo(&mut self.fifo_writer, &user_section);

                // Send to PI
                let pi_cmd = if self.is_streaming {
                    PiCommand::FollowUp {
                        message: full_message,
                    }
                } else {
                    PiCommand::Prompt {
                        id: None,
                        message: full_message,
                        streaming_behavior: None,
                    }
                };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::Steer { message, client } => {
                self.client_name = client;
                if self.is_streaming {
                    let pi_cmd = PiCommand::Steer { message };
                    if let Ok(json) = serde_json::to_string(&pi_cmd) {
                        let _ = pi.write_command(&json);
                    }
                } else {
                    // Not streaming — treat as a regular prompt so agent starts
                    if self.fifo_writer.is_none() {
                        self.open_fifo(kak);
                    }
                    let user_section = renderer.format_user_section(&message);
                    write_to_fifo(&mut self.fifo_writer, &user_section);
                    let pi_cmd = PiCommand::Prompt {
                        id: None,
                        message,
                        streaming_behavior: None,
                    };
                    if let Ok(json) = serde_json::to_string(&pi_cmd) {
                        let _ = pi.write_command(&json);
                    }
                }
            }
            KakMessage::Abort { .. } => {
                let pi_cmd = PiCommand::Abort;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
            }
            KakMessage::NewSession { client } => {
                let pi_cmd = PiCommand::NewSession;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
                // Close current FIFO, delete buffer, create new FIFO
                self.reset_fifo(kak);
            }
            KakMessage::CycleThinking { .. } => {
                let pi_cmd = PiCommand::CycleThinkingLevel;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
            }
            KakMessage::Compact { .. } => {
                let pi_cmd = PiCommand::Compact {
                    custom_instructions: None,
                };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
            }
            KakMessage::SetModel {
                provider,
                model_id,
                client,
            } => {
                let pi_cmd = PiCommand::SetModel {
                    provider,
                    model_id,
                };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::State(state) => {
                client_states.update(state);
            }
            KakMessage::UiResponse {
                id,
                value,
                confirmed,
                cancelled,
                ..
            } => {
                let pi_cmd = PiCommand::ExtensionUiResponse {
                    id,
                    value,
                    confirmed,
                    cancelled,
                };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
            }
            KakMessage::ToggleThinking { .. } => {
                self.show_thinking = !self.show_thinking;
                let status = if self.show_thinking { "thinking: on" } else { "thinking: off" };
                let _ = kak.send(&kak.build_set_option("pi_status", status));
            }
            KakMessage::GetStats { .. } => {
                if let Ok(json) = serde_json::to_string(&PiCommand::GetSessionStats) {
                    let _ = pi.write_command(&json);
                }
            }
            KakMessage::GetSessionInfo { .. } => {
                self.show_session_info = true;
                if let Ok(json) = serde_json::to_string(&PiCommand::GetSessionStats) {
                    let _ = pi.write_command(&json);
                }
            }
            KakMessage::Shutdown { .. } => {
                self.running = false;
            }
            KakMessage::FollowUp { message, client } => {
                self.client_name = client;
                if self.is_streaming {
                    // Streaming — queue for after agent finishes
                    let pi_cmd = PiCommand::FollowUp { message };
                    if let Ok(json) = serde_json::to_string(&pi_cmd) {
                        let _ = pi.write_command(&json);
                    }
                } else {
                    // Not streaming — treat as a regular prompt so agent starts
                    if self.fifo_writer.is_none() {
                        self.open_fifo(kak);
                    }
                    let user_section = renderer.format_user_section(&message);
                    write_to_fifo(&mut self.fifo_writer, &user_section);
                    let pi_cmd = PiCommand::Prompt {
                        id: None,
                        message,
                        streaming_behavior: None,
                    };
                    if let Ok(json) = serde_json::to_string(&pi_cmd) {
                        let _ = pi.write_command(&json);
                    }
                }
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
            KakMessage::ForkConversation { client, entry_id, message } => {
                // Store the prompt message to send AFTER fork completes
                if !message.is_empty() {
                    self.pending_fork_prompt = Some(message);
                }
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
        }
    }

    fn handle_ui_request(
        id: &str,
        method: &UiMethod,
        kak: &KakSession,
        client: &str,
        _pi: &mut PiProcess,
    ) {
        match method {
            UiMethod::Select {
                title: _,
                options,
                ..
            } => {
                let menu_options: Vec<(String, String)> = options
                    .iter()
                    .map(|opt| {
                        let cmd = format!("pi-ui-respond {id} {opt}");
                        (opt.clone(), cmd)
                    })
                    .collect();
                let cmd = kak.build_menu(client, &menu_options);
                let _ = kak.send(&cmd);
            }
            UiMethod::Confirm { title, .. } => {
                let on_accept =
                    format!("pi-ui-respond-confirm {id} %val{{text}}");
                let prompt = format!("{title} (y/n): ");
                let cmd = kak.build_prompt(client, &prompt, &on_accept);
                let _ = kak.send(&cmd);
            }
            UiMethod::Input { title, placeholder, .. } => {
                let on_accept = format!("pi-ui-respond {id} %val{{text}}");
                let prompt_label = format!("{title}: ");
                if let Some(init) = placeholder {
                    let cmd = kak.build_prompt_with_init(client, &prompt_label, &init, &on_accept);
                    let _ = kak.send(&cmd);
                } else {
                    let cmd = kak.build_prompt(client, &prompt_label, &on_accept);
                    let _ = kak.send(&cmd);
                }
            }
            UiMethod::Notify { message, .. } => {
                let cmd = kak.build_info(client, "PI", message);
                let _ = kak.send(&cmd);
            }
            UiMethod::SetStatus { status_text, .. } => {
                let text = status_text.as_deref().unwrap_or("");
                let cmd = kak.build_set_option("pi_status", text);
                let _ = kak.send(&cmd);
            }
            UiMethod::Editor { title, prefill } => {
                // Open scratch buffer for multi-line editing
                let escaped_client = crate::kakoune::session::kak_escape(client);
                let escaped_title = crate::kakoune::session::kak_escape(&title);
                if let Some(text) = &prefill {
                    let escaped_text = crate::kakoune::session::kak_escape(text);
                    let cmd = format!(
                        "evaluate-commands -client {escaped_client} %{{ edit -scratch *pi-editor*; set-register '\"' {escaped_text}; execute-keys '%di<esc>P'; info -title {escaped_title} 'Press <ret> to submit' }}"
                    );
                    let _ = kak.send(&cmd);
                } else {
                    let cmd = format!(
                        "evaluate-commands -client {escaped_client} %{{ edit -scratch *pi-editor*; info -title {escaped_title} 'Press <ret> to submit' }}"
                    );
                    let _ = kak.send(&cmd);
                }
                // Map <ret> to submit with this request's id
                let escaped_id = crate::kakoune::session::kak_escape(id);
                let map_cmd = format!(
                    "evaluate-commands -buffer '*pi-editor*' %{{ map buffer normal <ret> ': pi-editor-submit {escaped_id}<ret>' }}"
                );
                let _ = kak.send(&map_cmd);
            }
            UiMethod::SetWidget { widget_key, widget_lines, .. } => {
                let buffer_name = format!("*pi-widget-{widget_key}*");
                let escaped_buffer = crate::kakoune::session::kak_escape(&buffer_name);
                match widget_lines {
                    Some(ref lines) if !lines.is_empty() => {
                        let escaped_client = crate::kakoune::session::kak_escape(client);
                        let escaped_content = crate::kakoune::session::kak_escape(&lines.join("\n"));
                        // Single kak -p call: create buffer + update content
                        // Uses ; to sequence commands in one batch
                        let cmd = format!(
                            "evaluate-commands -try-client {escaped_client} %{{ try %{{ evaluate-commands -buffer {escaped_buffer} nop }} catch %{{ edit -scratch {escaped_buffer}; execute-keys ga }} }}; evaluate-commands -no-hooks -buffer {escaped_buffer} %{{ set-register dquote {escaped_content}; execute-keys '%R' }}"
                        );
                        let _ = kak.send(&cmd);
                    }
                    _ => {
                        let cmd = kak.build_delete_buffer(&buffer_name);
                        let _ = kak.send(&cmd);
                    }
                }
            }
            UiMethod::SetTitle { .. } => {
                // Not useful in Kakoune — editor has its own title.
            }
            UiMethod::SetEditorText { text } => {
                let _ = kak.send(&kak.build_set_option("pi_editor_prefill", &text));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn test_line_buffer_single_line() {
        let mut lb = LineBuffer::new();
        lb.push(b"{\"type\":\"agent_start\"}\n");
        let lines: Vec<String> = lb.drain_lines().collect();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0], "{\"type\":\"agent_start\"}");
    }

    #[test]
    fn test_line_buffer_partial_then_complete() {
        let mut lb = LineBuffer::new();
        lb.push(b"{\"partial\":");
        let lines: Vec<String> = lb.drain_lines().collect();
        assert_eq!(lines.len(), 0);

        lb.push(b"true}\n");
        let lines: Vec<String> = lb.drain_lines().collect();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0], "{\"partial\":true}");
    }

    #[test]
    fn test_line_buffer_multiple_lines() {
        let mut lb = LineBuffer::new();
        lb.push(b"line1\nline2\nline3\n");
        let lines: Vec<String> = lb.drain_lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "line1");
        assert_eq!(lines[1], "line2");
        assert_eq!(lines[2], "line3");
    }

    #[test]
    fn test_line_buffer_crlf() {
        let mut lb = LineBuffer::new();
        lb.push(b"line1\r\nline2\r\n");
        let lines: Vec<String> = lb.drain_lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "line1");
        assert_eq!(lines[1], "line2");
    }

    #[test]
    fn test_debounce_timer() {
        let mut timer = DebounceTimer::new(Duration::from_millis(50));
        assert!(!timer.is_pending());
        assert!(!timer.should_fire());

        timer.trigger();
        assert!(timer.is_pending());

        // Manually set triggered_at to the past so should_fire returns true
        timer.triggered_at = Some(Instant::now() - Duration::from_millis(100));
        assert!(timer.should_fire());

        timer.reset();
        assert!(!timer.is_pending());
        assert!(!timer.should_fire());
    }
}
