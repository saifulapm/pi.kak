use serde::Deserialize;

use super::socket::{CursorPosition, EditorContext};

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

pub struct ClientStates {
    states: Vec<(String, EditorState)>,
}

impl ClientStates {
    pub fn new() -> Self {
        Self { states: Vec::new() }
    }

    pub fn update(&mut self, state: EditorState) {
        let client = state.client.clone();
        if let Some(entry) = self.states.iter_mut().find(|(k, _)| k == &client) {
            entry.1 = state;
        } else {
            self.states.push((client, state));
        }
    }

    #[allow(dead_code)]
    pub fn get(&self, client: &str) -> Option<&EditorState> {
        self.states.iter().find(|(k, _)| k == client).map(|(_, v)| v)
    }

    pub fn format_context(ctx: &EditorContext) -> String {
        let mut parts = Vec::new();
        if !ctx.file.is_empty() {
            parts.push(format!("File: {}", ctx.file));
        }
        if !ctx.language.is_empty() {
            parts.push(format!("Language: {}", ctx.language));
        }
        if !ctx.selection.is_empty() {
            parts.push(format!(
                "Selected code:\n```{}\n{}\n```",
                ctx.language, ctx.selection
            ));
        }
        parts.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_states_update_and_get() {
        let mut states = ClientStates::new();
        assert!(states.get("c1").is_none());

        let s1 = EditorState {
            client: "c1".to_string(),
            file: "a.rs".to_string(),
            selection: String::new(),
            cursor: CursorPosition::default(),
            language: "rust".to_string(),
        };
        states.update(s1);
        assert_eq!(states.get("c1").unwrap().file, "a.rs");

        // upsert
        let s2 = EditorState {
            client: "c1".to_string(),
            file: "b.rs".to_string(),
            selection: String::new(),
            cursor: CursorPosition::default(),
            language: "rust".to_string(),
        };
        states.update(s2);
        assert_eq!(states.get("c1").unwrap().file, "b.rs");
        assert_eq!(states.states.len(), 1);
    }

    #[test]
    fn test_format_context_full() {
        let ctx = EditorContext {
            file: "main.rs".to_string(),
            language: "rust".to_string(),
            selection: "fn main() {}".to_string(),
            cursor: CursorPosition::default(),
        };
        let result = ClientStates::format_context(&ctx);
        assert!(result.contains("File: main.rs"));
        assert!(result.contains("Language: rust"));
        assert!(result.contains("Selected code:\n```rust\nfn main() {}\n```"));
    }

    #[test]
    fn test_format_context_no_selection() {
        let ctx = EditorContext {
            file: "main.rs".to_string(),
            language: "rust".to_string(),
            selection: String::new(),
            cursor: CursorPosition::default(),
        };
        let result = ClientStates::format_context(&ctx);
        assert!(result.contains("File: main.rs"));
        assert!(result.contains("Language: rust"));
        assert!(!result.contains("Selected code"));
    }
}
