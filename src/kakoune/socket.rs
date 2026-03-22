use serde::Deserialize;

use super::state::EditorState;

#[derive(Debug, Deserialize, Default, Clone)]
pub struct CursorPosition {
    #[serde(default)]
    pub line: usize,
    #[serde(default)]
    pub col: usize,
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
        value: Option<String>,
        confirmed: Option<bool>,
        cancelled: Option<bool>,
    },
    #[serde(rename = "new-session")]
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
    #[serde(rename = "get-stats")]
    GetStats {
        client: String,
    },
    #[serde(rename = "get-session-info")]
    GetSessionInfo {
        client: String,
    },
    Shutdown {
        client: String,
    },
    #[serde(rename = "follow-up")]
    FollowUp {
        message: String,
        client: String,
    },
    #[serde(rename = "cycle-model")]
    CycleModel {
        client: String,
    },
    #[serde(rename = "get-available-models")]
    GetAvailableModels {
        client: String,
    },
    #[serde(rename = "set-thinking-level")]
    SetThinkingLevel {
        client: String,
        level: String,
    },
    #[serde(rename = "toggle-auto-compaction")]
    ToggleAutoCompaction {
        client: String,
    },
    #[serde(rename = "toggle-auto-retry")]
    ToggleAutoRetry {
        client: String,
    },
    #[serde(rename = "abort-retry")]
    AbortRetry {
        client: String,
    },
    #[serde(rename = "run-bash")]
    RunBash {
        client: String,
        command: String,
    },
    #[serde(rename = "abort-bash")]
    AbortBash {
        client: String,
    },
    #[serde(rename = "export-html")]
    ExportHtml {
        client: String,
    },
    #[serde(rename = "switch-session")]
    SwitchSession {
        client: String,
        #[serde(rename = "session_path")]
        session_path: String,
    },
    #[serde(rename = "fork")]
    ForkConversation {
        client: String,
        #[serde(rename = "entry_id")]
        entry_id: String,
        #[serde(default)]
        message: String,
    },
    #[serde(rename = "get-fork-messages")]
    GetForkMessages {
        client: String,
    },
    #[serde(rename = "get-last-assistant-text")]
    GetLastAssistantText {
        client: String,
    },
    #[serde(rename = "set-session-name")]
    SetSessionName {
        client: String,
        name: String,
    },
    #[serde(rename = "get-commands")]
    GetCommands {
        client: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_prompt() {
        let json = r#"{"type":"prompt","message":"hello","client":"c1","context":{"file":"main.rs","selection":"foo","cursor":{"line":1,"col":5},"language":"rust"}}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::Prompt { message, client, context } => {
                assert_eq!(message, "hello");
                assert_eq!(client, "c1");
                assert_eq!(context.file, "main.rs");
                assert_eq!(context.selection, "foo");
                assert_eq!(context.cursor.line, 1);
                assert_eq!(context.cursor.col, 5);
                assert_eq!(context.language, "rust");
            }
            _ => panic!("expected Prompt"),
        }
    }

    #[test]
    fn test_parse_prompt_no_context() {
        let json = r#"{"type":"prompt","message":"hi","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::Prompt { context, .. } => {
                assert_eq!(context.file, "");
                assert_eq!(context.selection, "");
            }
            _ => panic!("expected Prompt"),
        }
    }

    #[test]
    fn test_parse_steer() {
        let json = r#"{"type":"steer","message":"go left","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::Steer { message, client } => {
                assert_eq!(message, "go left");
                assert_eq!(client, "c1");
            }
            _ => panic!("expected Steer"),
        }
    }

    #[test]
    fn test_parse_abort() {
        let json = r#"{"type":"abort","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::Abort { client } => assert_eq!(client, "c1"),
            _ => panic!("expected Abort"),
        }
    }

    #[test]
    fn test_parse_state() {
        let json = r#"{"type":"state","client":"c1","file":"lib.rs","selection":"bar","cursor":{"line":10,"col":3},"language":"rust"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::State(state) => {
                assert_eq!(state.client, "c1");
                assert_eq!(state.file, "lib.rs");
                assert_eq!(state.selection, "bar");
                assert_eq!(state.cursor.line, 10);
                assert_eq!(state.cursor.col, 3);
                assert_eq!(state.language, "rust");
            }
            _ => panic!("expected State"),
        }
    }

    #[test]
    fn test_parse_ui_response_value() {
        let json = r#"{"type":"ui-response","id":"abc","client":"c1","value":"yes"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::UiResponse { id, client, value, confirmed, cancelled } => {
                assert_eq!(id, "abc");
                assert_eq!(client, "c1");
                assert_eq!(value, Some("yes".to_string()));
                assert!(confirmed.is_none());
                assert!(cancelled.is_none());
            }
            _ => panic!("expected UiResponse"),
        }
    }

    #[test]
    fn test_parse_new_session() {
        let json = r#"{"type":"new-session","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::NewSession { client } => assert_eq!(client, "c1"),
            _ => panic!("expected NewSession"),
        }
    }

    #[test]
    fn test_parse_shutdown() {
        let json = r#"{"type":"shutdown","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::Shutdown { client } => assert_eq!(client, "c1"),
            _ => panic!("expected Shutdown"),
        }
    }

    #[test]
    fn test_parse_follow_up() {
        let json = r#"{"type":"follow-up","message":"then what?","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::FollowUp { message, client } => {
                assert_eq!(message, "then what?");
                assert_eq!(client, "c1");
            }
            _ => panic!("expected FollowUp"),
        }
    }

    #[test]
    fn test_parse_cycle_model() {
        let json = r#"{"type":"cycle-model","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::CycleModel { client } => assert_eq!(client, "c1"),
            _ => panic!("expected CycleModel"),
        }
    }

    #[test]
    fn test_parse_set_thinking_level() {
        let json = r#"{"type":"set-thinking-level","client":"c1","level":"high"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::SetThinkingLevel { client, level } => {
                assert_eq!(client, "c1");
                assert_eq!(level, "high");
            }
            _ => panic!("expected SetThinkingLevel"),
        }
    }

    #[test]
    fn test_parse_toggle_auto_compaction() {
        let json = r#"{"type":"toggle-auto-compaction","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::ToggleAutoCompaction { client } => assert_eq!(client, "c1"),
            _ => panic!("expected ToggleAutoCompaction"),
        }
    }

    #[test]
    fn test_parse_run_bash() {
        let json = r#"{"type":"run-bash","client":"c1","command":"ls -la"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::RunBash { command, .. } => assert_eq!(command, "ls -la"),
            _ => panic!("expected RunBash"),
        }
    }

    #[test]
    fn test_parse_switch_session() {
        let json = r#"{"type":"switch-session","client":"c1","session_path":"/tmp/s.jsonl"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::SwitchSession { session_path, .. } => assert_eq!(session_path, "/tmp/s.jsonl"),
            _ => panic!("expected SwitchSession"),
        }
    }

    #[test]
    fn test_parse_fork() {
        let json = r#"{"type":"fork","client":"c1","entry_id":"abc123"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::ForkConversation { entry_id, .. } => assert_eq!(entry_id, "abc123"),
            _ => panic!("expected ForkConversation"),
        }
    }

    #[test]
    fn test_parse_set_session_name() {
        let json = r#"{"type":"set-session-name","client":"c1","name":"my session"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::SetSessionName { name, .. } => assert_eq!(name, "my session"),
            _ => panic!("expected SetSessionName"),
        }
    }

    #[test]
    fn test_parse_get_commands() {
        let json = r#"{"type":"get-commands","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::GetCommands { client } => assert_eq!(client, "c1"),
            _ => panic!("expected GetCommands"),
        }
    }
}
