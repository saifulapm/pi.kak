const SECTION_WIDTH: usize = 40;

pub struct Renderer {}

impl Renderer {
    pub fn new() -> Self {
        Renderer {}
    }

    fn section_line(&self, label: &str) -> String {
        let pad = SECTION_WIDTH.saturating_sub(label.len() + 4);
        format!("── {label} {}", "─".repeat(pad))
    }

    pub fn format_user_section(&self, message: &str) -> String {
        format!("{}\n{}\n", self.section_line("You"), message)
    }

    pub fn format_pi_header(&self) -> String {
        format!("{}\n", self.section_line("PI"))
    }

    pub fn format_bash_start(&self, command: &str) -> String {
        format!("{}\n$ {}\n", self.section_line("bash"), command)
    }

    pub fn format_bash_end(&self, exit_code: i32) -> String {
        if exit_code == 0 {
            format!("{}\n", self.section_line("done"))
        } else {
            format!("{}\n", self.section_line(&format!("exit {exit_code}")))
        }
    }

    pub fn format_file_edit(&self, path: &str) -> String {
        format!("{}\n", self.section_line(&format!("edit: {path}")))
    }

    pub fn format_new_file(&self, path: &str) -> String {
        format!("{}\n", self.section_line(&format!("new: {path}")))
    }

    pub fn format_error(&self, message: &str) -> String {
        format!("{}\n{}\n", self.section_line("error"), message)
    }

    pub fn format_separator(&self) -> String {
        format!("{}\n", "─".repeat(SECTION_WIDTH))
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

        format!("{}{}\n", truncated, self.section_line("truncated"))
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
        assert!(out.starts_with("── You "));
        assert!(out.contains("hello world"));
    }

    #[test]
    fn test_format_pi_header() {
        let r = Renderer::new();
        let out = r.format_pi_header();
        assert!(out.starts_with("── PI "));
        assert!(out.ends_with("\n"));
    }

    #[test]
    fn test_format_bash_start() {
        let r = Renderer::new();
        let out = r.format_bash_start("ls -la");
        assert!(out.contains("── bash "));
        assert!(out.contains("$ ls -la"));
    }

    #[test]
    fn test_format_bash_end_zero() {
        let r = Renderer::new();
        let out = r.format_bash_end(0);
        assert!(out.contains("── done "));
    }

    #[test]
    fn test_format_bash_end_nonzero() {
        let r = Renderer::new();
        let out = r.format_bash_end(1);
        assert!(out.contains("── exit 1 "));
    }

    #[test]
    fn test_format_file_edit() {
        let r = Renderer::new();
        let out = r.format_file_edit("src/main.rs");
        assert!(out.contains("── edit: src/main.rs "));
    }

    #[test]
    fn test_format_new_file() {
        let r = Renderer::new();
        let out = r.format_new_file("src/lib.rs");
        assert!(out.contains("── new: src/lib.rs "));
    }

    #[test]
    fn test_format_error() {
        let r = Renderer::new();
        let out = r.format_error("something broke");
        assert!(out.contains("── error "));
        assert!(out.contains("something broke"));
    }

    #[test]
    fn test_format_separator() {
        let r = Renderer::new();
        let out = r.format_separator();
        assert_eq!(out, format!("{}\n", "─".repeat(SECTION_WIDTH)));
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
        assert!(out.contains("── truncated "));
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
        assert!(out.contains("── truncated "));
        let trunc_pos = out.find("── truncated").unwrap();
        let before = &out[..trunc_pos];
        assert!(before.ends_with('\n'));
    }

    #[test]
    fn test_truncate_output_no_truncation_needed() {
        let r = Renderer::new();
        let small = "hello\nworld\n";
        let out = r.truncate_output(small, 50_000);
        assert_eq!(out, small);
    }
}
