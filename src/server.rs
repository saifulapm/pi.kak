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
use crate::pi::renderer::{ConversationCache, Renderer};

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

/// Try to detect a language from a bash command by scanning for file paths
/// with known extensions (e.g. `cat src/main.rs` → "rust")
fn lang_from_bash_cmd(cmd: &str) -> &'static str {
    for word in cmd.split_whitespace() {
        // Skip flags, operators, shell builtins
        if word.starts_with('-') || word.starts_with('|') || word.starts_with('>')
            || word.starts_with('&') || word.starts_with(';')
            || matches!(word, "cat" | "head" | "tail" | "sed" | "awk" | "grep"
                | "echo" | "&&" | "||" | "2>/dev/null" | "true" | "false" | "wc")
        {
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

/// Server skeleton — full event loop implementation comes in Task 9.
pub struct Server {
    pub session_name: String,
    pub client_name: String,
    pub cwd: String,
    pub is_streaming: bool,
    pub running: bool,
    pub buffer_created: bool,
    pub buffer_dirty: bool, // true when cache has changed since last flush
    pub context_window: u64, // model's context window size in tokens
    pub auto_compaction: bool,
}

impl Server {
    pub fn new(session_name: String, client_name: String, cwd: String) -> Self {
        Self {
            session_name,
            client_name,
            cwd,
            is_streaming: false,
            running: true,
            buffer_created: false,
            buffer_dirty: false,
            context_window: 0,
            auto_compaction: false,
        }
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
        let mut cache = ConversationCache::new();
        let mut client_states = ClientStates::new();

        // Line buffers
        let mut pi_line_buf = LineBuffer::new();
        let mut client_buffers: HashMap<usize, (mio::net::UnixStream, LineBuffer)> = HashMap::new();
        let mut next_client_token: usize = CLIENT_BASE;

        // Pending text buffers
        let mut pending_text = String::new();
        let mut pending_bash = String::new();
        let mut in_bash_tool = false;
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
                                &mut cache,
                                &mut pending_text,
                                &mut pending_bash,
                                &mut in_bash_tool,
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
                                    &mut cache,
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

            // Debounced buffer flush
            if debounce.should_fire() {
                if !pending_text.is_empty() {
                    let text = std::mem::take(&mut pending_text);
                    cache.append(&text);
                    self.buffer_dirty = true;
                }
                if !pending_bash.is_empty() {
                    let text = std::mem::take(&mut pending_bash);
                    cache.append(&text);
                    self.buffer_dirty = true;
                }
                debounce.reset();
            }

            // Write full buffer content if dirty
            if self.buffer_dirty {
                if !self.buffer_created {
                    let cmd = kak.build_edit_scratch(&self.client_name, "*pi*");
                    let _ = kak.send(&cmd);
                    self.buffer_created = true;
                }
                let content = cache.full_content();
                let _ = kak.set_buffer_content("*pi*", &content);
                self.buffer_dirty = false;
            }

            // Check if PI exited
            if let Ok(Some(_status)) = pi.try_wait() {
                eprintln!("PI process exited");
                self.running = false;
            }
        }

        // Cleanup
        pi.kill();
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
        cache: &mut ConversationCache,
        pending_text: &mut String,
        pending_bash: &mut String,
        in_bash_tool: &mut bool,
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
                let cmd = kak.build_set_option("pi_status", "[streaming]");
                let _ = kak.send(&cmd);
                let header = renderer.format_pi_header();
                cache.append(&header);
                self.buffer_dirty = true; // was: kak.append_to_buffer("*pi*", &header);
            }
            PiEvent::AgentEnd { .. } => {
                self.is_streaming = false;
                let cmd = kak.build_set_option("pi_status", "");
                let _ = kak.send(&cmd);
                // Flush pending text
                if !pending_text.is_empty() {
                    let text = std::mem::take(pending_text);
                    cache.append(&text);
                    self.buffer_dirty = true;
                }
                debounce.reset();
                cache.append("\n\n");
                self.buffer_dirty = true;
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
                AssistantMessageEvent::ThinkingDelta { delta } => {
                    cache.append_thinking(&delta);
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
                        cache.append(&text);
                        self.buffer_dirty = true; // was: kak.append_to_buffer("*pi*", &text);
                        debounce.reset();
                    }
                    *in_bash_tool = true;
                    let command_str = args
                        .as_ref()
                        .and_then(|a| a.get("command"))
                        .and_then(|c| c.as_str())
                        .unwrap_or("");
                    let lang = lang_from_bash_cmd(command_str);
                    let header = renderer.format_bash_start(command_str, lang);
                    cache.append(&header);
                    self.buffer_dirty = true; // was: kak.append_to_buffer("*pi*", &header);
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
                    // Flush pending bash
                    if !pending_bash.is_empty() {
                        let text = std::mem::take(pending_bash);
                        cache.append(&text);
                        self.buffer_dirty = true;
                    }
                    *in_bash_tool = false;
                    let exit_code = if is_error { 1 } else { 0 };
                    let footer = renderer.format_bash_end(exit_code);
                    cache.append(&footer);
                    self.buffer_dirty = true;
                    debounce.reset();
                } else if tool_name == "edit" || tool_name == "write" {
                    // Show file edit/write operations
                    let path = result
                        .as_ref()
                        .and_then(|r| r.get("path").or_else(|| r.get("filePath")))
                        .and_then(|p| p.as_str())
                        .unwrap_or("unknown");
                    let line = renderer.format_file_edit(path);
                    cache.append(&line);
                    self.buffer_dirty = true;
                    // Auto-reload buffer
                    let reload_cmd = kak.build_reload_buffer(path);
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
                        let section = renderer.format_read(&label, &content, lang);
                        cache.append(&section);
                        self.buffer_dirty = true;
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
                    cache.append(&line);
                    self.buffer_dirty = true;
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
                        "set_model" | "cycle_model" => {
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
                        "cycle_thinking_level" => {
                            if let Some(d) = data.as_ref() {
                                if let Some(level) = d.get("level").and_then(|l| l.as_str()) {
                                    let val = format!("think:{level}");
                                    let _ = kak.send(&kak.build_set_option("pi_thinking", &val));
                                }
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
            _ => {}
        }
    }

    fn handle_kak_message_static(
        &mut self,
        line: &str,
        kak: &KakSession,
        renderer: &Renderer,
        cache: &mut ConversationCache,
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
                let ctx_str = ClientStates::format_context(&context);
                let full_message = if ctx_str.is_empty() {
                    message.clone()
                } else {
                    format!("{ctx_str}\n\n{message}")
                };

                // Ensure *pi* buffer exists
                if !self.buffer_created {
                    let edit_cmd = kak.build_edit_scratch(&client, "*pi*");
                    let _ = kak.send(&edit_cmd);
                    self.buffer_created = true;
                }

                // Append user section to buffer
                let user_section = renderer.format_user_section(&message);
                cache.append(&user_section);
                self.buffer_dirty = true; // was: kak.append_to_buffer("*pi*", &user_section);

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
                let pi_cmd = if self.is_streaming {
                    PiCommand::Steer { message }
                } else {
                    PiCommand::FollowUp { message }
                };
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                self.client_name = client;
            }
            KakMessage::Abort { .. } => {
                let pi_cmd = PiCommand::Abort;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
            }
            KakMessage::NewSession { client } => {
                cache.clear();
                let pi_cmd = PiCommand::NewSession;
                if let Ok(json) = serde_json::to_string(&pi_cmd) {
                    let _ = pi.write_command(&json);
                }
                // Delete and recreate *pi* buffer
                let del_cmd = format!(
                    "try %{{ delete-buffer *pi* }}; {}",
                    kak.build_edit_scratch(&client, "*pi*")
                );
                let _ = kak.send(&del_cmd);
                self.client_name = client;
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
                let _showing = cache.toggle_thinking();
                self.buffer_dirty = true;
            }
            KakMessage::GetStats { .. } => {
                if let Ok(json) = serde_json::to_string(&PiCommand::GetSessionStats) {
                    let _ = pi.write_command(&json);
                }
            }
            KakMessage::Shutdown { .. } => {
                self.running = false;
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
            UiMethod::Input { title, .. } => {
                let on_accept = format!("pi-ui-respond {id} %val{{text}}");
                let cmd = kak.build_prompt(client, title, &on_accept);
                let _ = kak.send(&cmd);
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
