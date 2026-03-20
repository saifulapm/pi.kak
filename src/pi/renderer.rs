fn shorten_path(path: &str) -> String {
    if let Some(home) = std::env::var("HOME").ok() {
        if let Some(rest) = path.strip_prefix(&home) {
            return format!("~{rest}");
        }
    }
    path.to_string()
}

pub struct Renderer {}

impl Renderer {
    pub fn new() -> Self {
        Renderer {}
    }

    pub fn format_user_section(&self, message: &str) -> String {
        format!("**You:** {message}\n\n")
    }

    pub fn format_pi_header(&self) -> String {
        "**PI:**\n".to_string()
    }

    pub fn format_bash_start(&self, command: &str, lang: &str) -> String {
        format!("*`$ {command}`*\n```{lang}\n")
    }

    pub fn format_bash_end(&self, exit_code: i32) -> String {
        if exit_code == 0 {
            "```\n\n".to_string()
        } else {
            format!("```\n*exit {exit_code}*\n\n")
        }
    }

    pub fn format_read(&self, path: &str, content: &str, lang: &str) -> String {
        let short = shorten_path(path);
        format!("*`read {short}`*\n```{lang}\n{content}\n```\n\n")
    }

    pub fn format_file_edit(&self, path: &str) -> String {
        format!("*edited `{path}`*\n")
    }

    pub fn format_new_file(&self, path: &str) -> String {
        format!("*created `{path}`*\n")
    }

    pub fn format_error(&self, message: &str) -> String {
        format!("**error:** {message}\n")
    }

    pub fn format_separator(&self) -> String {
        "\n".to_string()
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
        assert!(out.contains("**You:**"));
        assert!(out.contains("hello world"));
    }

    #[test]
    fn test_format_pi_header() {
        let r = Renderer::new();
        assert_eq!(r.format_pi_header(), "**PI:**\n");
    }

    #[test]
    fn test_format_bash_start() {
        let r = Renderer::new();
        let out = r.format_bash_start("ls -la", "bash");
        assert!(out.contains("$ ls -la"));
        assert!(out.contains("```bash"));
    }

    #[test]
    fn test_format_bash_end_zero() {
        let r = Renderer::new();
        assert!(r.format_bash_end(0).contains("```"));
    }

    #[test]
    fn test_format_bash_end_nonzero() {
        let r = Renderer::new();
        assert!(r.format_bash_end(1).contains("exit 1"));
    }

    #[test]
    fn test_format_file_edit() {
        let r = Renderer::new();
        assert!(r.format_file_edit("src/main.rs").contains("edited"));
    }

    #[test]
    fn test_format_new_file() {
        let r = Renderer::new();
        assert!(r.format_new_file("src/lib.rs").contains("created"));
    }

    #[test]
    fn test_format_error() {
        let r = Renderer::new();
        let out = r.format_error("something broke");
        assert!(out.contains("error"));
        assert!(out.contains("something broke"));
    }

    #[test]
    fn test_format_separator() {
        let r = Renderer::new();
        assert_eq!(r.format_separator(), "\n");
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
