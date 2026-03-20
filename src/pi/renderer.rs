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

    /// Collapse bash output: keep first max_lines, add "... (N more lines)"
    pub fn collapse_output(&self, text: &str, max_lines: usize) -> String {
        let lines: Vec<&str> = text.lines().collect();
        let total = lines.len();
        if total <= max_lines {
            text.to_string()
        } else {
            let preview: String = lines[..max_lines].join("\n");
            let remaining = total - max_lines;
            format!("{preview}\n... ({remaining} more lines)\n")
        }
    }

    pub fn format_read(&self, path: &str, content: &str, lang: &str, max_lines: usize) -> String {
        let short = shorten_path(path);
        let lines: Vec<&str> = content.lines().collect();
        let total = lines.len();
        if total <= max_lines {
            format!("*`read {short}`*\n```{lang}\n{content}\n```\n\n")
        } else {
            let preview: String = lines[..max_lines].join("\n");
            let remaining = total - max_lines;
            format!(
                "*`read {short}`*\n```{lang}\n{preview}\n... ({remaining} more lines)\n```\n\n"
            )
        }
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
    }

    #[test]
    fn test_truncate_output_no_truncation_needed() {
        let r = Renderer::new();
        let small = "hello\nworld\n";
        let out = r.truncate_output(small, 50_000);
        assert_eq!(out, small);
    }
}
