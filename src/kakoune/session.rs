use std::io::{self, Write};
use std::process::{Command, Stdio};

/// Escape a string for Kakoune single-quoted strings.
/// Replaces `'` with `''` and wraps in single quotes.
pub fn kak_escape(s: &str) -> String {
    let escaped = s.replace('\'', "''");
    format!("'{escaped}'")
}

pub struct KakSession {
    session_name: String,
}

impl KakSession {
    pub fn new(session_name: &str) -> Self {
        Self {
            session_name: session_name.to_string(),
        }
    }

    /// Send a command to the Kakoune session via `kak -p`, fire-and-forget.
    pub fn send(&self, command: &str) -> io::Result<()> {
        let mut child = Command::new("kak")
            .args(["-p", &self.session_name])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;

        if let Some(ref mut stdin) = child.stdin {
            stdin.write_all(command.as_bytes())?;
        }

        // Fire-and-forget: drop child without waiting
        drop(child);
        Ok(())
    }

    /// Append text to a buffer safely.
    ///
    /// Strategy: set register `p` to the text content, then paste it at end of buffer.
    /// We send the two commands (`set-register` and `evaluate-commands -buffer`)
    /// in a single `kak -p` invocation to guarantee ordering and atomicity.
    ///
    /// Key insight: `set-register` is a top-level command that takes a single-quoted
    /// string argument. Single-quoted strings in Kakoune only need `'` escaped as `''`.
    /// Braces, percent signs, angle brackets — all safe inside single quotes.
    /// The `evaluate-commands -buffer ... -draft` block uses `"pP` (paste from register p)
    /// which is a normal-mode operation, not literal text insertion.
    pub fn append_to_buffer(&self, buffer: &str, text: &str) -> io::Result<()> {
        let escaped_text = kak_escape(text);
        let escaped_buffer = buffer.replace('\'', "''");
        // Two commands in one kak -p invocation:
        // 1. Set register p to the text
        // 2. In the target buffer, go to end, paste from register p
        let cmd = format!(
            "set-register p {escaped_text}\nevaluate-commands -buffer '{escaped_buffer}' %{{execute-keys -draft gj\"pp}}"
        );
        self.send(&cmd)
    }

    /// Build an info command for a specific client.
    pub fn build_info(&self, client: &str, title: &str, message: &str) -> String {
        let escaped_client = kak_escape(client);
        let escaped_title = kak_escape(title);
        let escaped_message = kak_escape(message);
        format!(
            "evaluate-commands -client {escaped_client} %{{ info -title {escaped_title} {escaped_message} }}"
        )
    }

    /// Build a set-option global command.
    pub fn build_set_option(&self, name: &str, value: &str) -> String {
        let escaped_value = kak_escape(value);
        format!("set-option global {name} {escaped_value}")
    }

    /// Build an edit -scratch command for a specific client.
    pub fn build_edit_scratch(&self, client: &str, buffer: &str) -> String {
        let escaped_client = kak_escape(client);
        let escaped_buffer = kak_escape(buffer);
        format!(
            "evaluate-commands -client {escaped_client} %{{ edit -scratch {escaped_buffer} }}"
        )
    }

    /// Build an edit command to open a file in a specific client.
    pub fn build_edit_file(&self, client: &str, path: &str) -> String {
        let escaped_client = kak_escape(client);
        let escaped_path = kak_escape(path);
        format!(
            "evaluate-commands -client {escaped_client} %{{ edit {escaped_path} }}"
        )
    }

    /// Build a command to reload a buffer from disk.
    pub fn build_reload_buffer(&self, path: &str) -> String {
        let escaped_path = kak_escape(path);
        format!(
            "evaluate-commands -buffer {escaped_path} %{{ edit! %val{{buffile}} }}"
        )
    }

    /// Build a menu command with the given options.
    /// Each option is a (label, command) pair.
    pub fn build_menu(&self, client: &str, options: &[(String, String)]) -> String {
        let escaped_client = kak_escape(client);
        let items: Vec<String> = options
            .iter()
            .map(|(label, cmd)| {
                let escaped_label = kak_escape(label);
                let escaped_cmd = kak_escape(cmd);
                format!("{escaped_label} {escaped_cmd}")
            })
            .collect();
        let menu_items = items.join(" ");
        format!(
            "evaluate-commands -client {escaped_client} %{{ menu {menu_items} }}"
        )
    }

    /// Build a prompt command for a specific client.
    pub fn build_prompt(&self, client: &str, prompt_text: &str, on_accept: &str) -> String {
        let escaped_client = kak_escape(client);
        let escaped_prompt = kak_escape(prompt_text);
        let escaped_on_accept = kak_escape(on_accept);
        format!(
            "evaluate-commands -client {escaped_client} %{{ prompt {escaped_prompt} {escaped_on_accept} }}"
        )
    }
}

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
        assert_eq!(kak_escape("%{foo}"), "'%{foo}'");
    }

    #[test]
    fn test_kak_escape_braces() {
        // Braces are safe inside single quotes — they don't need escaping
        assert_eq!(kak_escape("fn() { x }"), "'fn() { x }'");
    }

    #[test]
    fn test_info_command() {
        let session = KakSession::new("test-session");
        let cmd = session.build_info("client0", "My Title", "hello world");
        assert!(cmd.contains("info"));
        assert!(cmd.contains("-title"));
    }

    #[test]
    fn test_set_option_command() {
        let session = KakSession::new("test-session");
        let cmd = session.build_set_option("pi_status", "ready");
        assert!(cmd.contains("set-option global pi_status"));
    }

    #[test]
    fn test_edit_scratch_command() {
        let session = KakSession::new("test-session");
        let cmd = session.build_edit_scratch("client0", "*scratch*");
        assert!(cmd.contains("edit -scratch"));
    }
}
