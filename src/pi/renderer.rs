const BOX_WIDTH: usize = 50;

pub struct Renderer {}

impl Renderer {
    pub fn new() -> Self {
        Renderer {}
    }

    /// Draw a labeled top line: ╭── label ──────────╮
    fn top_line(&self, label: &str) -> String {
        let inner = BOX_WIDTH - 2; // minus ╭ and ╮
        let label_part = format!("── {} ", label);
        let pad = inner.saturating_sub(label_part.len());
        format!("╭{}{}╮", label_part, "─".repeat(pad))
    }

    /// Draw a bottom line: ╰────────────────────╯
    fn bottom_line(&self) -> String {
        let inner = BOX_WIDTH - 2;
        format!("╰{}╯", "─".repeat(inner))
    }

    pub fn format_user_section(&self, message: &str) -> String {
        let top = self.top_line("You");
        let indented: Vec<String> = message.lines().map(|l| format!("│ {l}")).collect();
        let bottom = self.bottom_line();
        format!("{top}\n{}\n{bottom}\n\n", indented.join("\n"))
    }

    pub fn format_pi_header(&self) -> String {
        // No box for PI — just a clean label, then content flows as markdown
        format!("{}\n", self.top_line("PI"))
    }

    pub fn format_bash_start(&self, command: &str) -> String {
        let top = self.top_line(&format!("$ {command}"));
        format!("{top}\n```\n")
    }

    pub fn format_bash_end(&self, exit_code: i32) -> String {
        let bottom = self.bottom_line();
        if exit_code == 0 {
            format!("```\n{bottom}\n")
        } else {
            format!("```\n*exit {exit_code}*\n{bottom}\n")
        }
    }

    pub fn format_file_edit(&self, path: &str) -> String {
        format!("│ *edited `{path}`*\n")
    }

    pub fn format_new_file(&self, path: &str) -> String {
        format!("│ *created `{path}`*\n")
    }

    pub fn format_error(&self, message: &str) -> String {
        let top = self.top_line("error");
        let bottom = self.bottom_line();
        format!("{top}\n│ {message}\n{bottom}\n")
    }

    pub fn format_separator(&self) -> String {
        "---\n".to_string()
    }

    pub fn truncate_output(&self, output: &str, max_bytes: usize) -> String {
        if output.len() <= max_bytes {
            return output.to_string();
        }

        let slice = &output[..max_bytes];
        let truncated = match slice.rfind('\n') {
            Some(pos) => &slice[..pos + 1],
            None => slice,
        };

        format!("{}*...output truncated...*\n", truncated)
    }
}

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
        if !self.current_thinking.is_empty() {
            let block = std::mem::take(&mut self.current_thinking);
            self.thinking_blocks.push(block);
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

    pub fn full_content(&self) -> String {
        let mut result = self.sections.join("");
        if self.show_thinking {
            for block in &self.thinking_blocks {
                result.push_str(block);
            }
            if !self.current_thinking.is_empty() {
                result.push_str(&self.current_thinking);
            }
        }
        result
    }

    pub fn clear(&mut self) {
        self.sections.clear();
        self.thinking_blocks.clear();
        self.current_thinking.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_user_section() {
        let r = Renderer::new();
        let out = r.format_user_section("hello world");
        assert!(out.contains("╭── You"));
        assert!(out.contains("│ hello world"));
        assert!(out.contains("╰"));
    }

    #[test]
    fn test_format_pi_header() {
        let r = Renderer::new();
        let out = r.format_pi_header();
        assert!(out.contains("╭── PI"));
    }

    #[test]
    fn test_format_bash_start() {
        let r = Renderer::new();
        let out = r.format_bash_start("ls -la");
        assert!(out.contains("╭── $ ls -la"));
        assert!(out.contains("```"));
    }

    #[test]
    fn test_format_bash_end_zero() {
        let r = Renderer::new();
        let out = r.format_bash_end(0);
        assert!(out.contains("```"));
        assert!(out.contains("╰"));
    }

    #[test]
    fn test_format_bash_end_nonzero() {
        let r = Renderer::new();
        let out = r.format_bash_end(1);
        assert!(out.contains("exit 1"));
    }

    #[test]
    fn test_format_file_edit() {
        let r = Renderer::new();
        let out = r.format_file_edit("src/main.rs");
        assert!(out.contains("edited `src/main.rs`"));
    }

    #[test]
    fn test_format_new_file() {
        let r = Renderer::new();
        let out = r.format_new_file("src/lib.rs");
        assert!(out.contains("created `src/lib.rs`"));
    }

    #[test]
    fn test_format_error() {
        let r = Renderer::new();
        let out = r.format_error("something broke");
        assert!(out.contains("╭── error"));
        assert!(out.contains("something broke"));
    }

    #[test]
    fn test_format_separator() {
        let r = Renderer::new();
        let out = r.format_separator();
        assert_eq!(out, "---\n");
    }

    #[test]
    fn test_conversation_cache_append_and_full_content() {
        let mut cache = ConversationCache::new();
        cache.append("hello ");
        cache.append("world");
        assert_eq!(cache.full_content(), "hello world");
    }

    #[test]
    fn test_conversation_cache_clear() {
        let mut cache = ConversationCache::new();
        cache.append("hello");
        cache.append_thinking("thought");
        cache.clear();
        assert_eq!(cache.full_content(), "");
    }

    #[test]
    fn test_conversation_cache_thinking() {
        let mut cache = ConversationCache::new();
        cache.append_thinking("think1");
        cache.append_thinking("think2");
        cache.append("content");

        // thinking not shown by default
        assert_eq!(cache.full_content(), "content");

        // toggle on
        assert!(cache.toggle_thinking());
        let out = cache.full_content();
        assert!(out.contains("content"));
        assert!(out.contains("think1think2"));
    }

    #[test]
    fn test_truncate_output() {
        let r = Renderer::new();
        let max_bytes = 50_000;
        let big = "x".repeat(60_000);
        let out = r.truncate_output(&big, max_bytes);
        assert!(out.len() < big.len());
        assert!(out.contains("truncated"));
    }

    #[test]
    fn test_truncate_output_with_newlines() {
        let r = Renderer::new();
        let mut big = String::new();
        for _ in 0..600 {
            big.push_str(&"x".repeat(99));
            big.push('\n');
        }
        let out = r.truncate_output(&big, 50_000);
        assert!(out.contains("truncated"));
        assert!(out.contains("truncated"));
    }

    #[test]
    fn test_truncate_output_no_truncation_needed() {
        let r = Renderer::new();
        let small = "hello\nworld\n";
        let out = r.truncate_output(small, 50_000);
        assert_eq!(out, small);
    }
}
