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
    Abort {
        client: String,
    },
    State(EditorState),
    #[serde(rename = "new-session")]
    NewSession {
        client: String,
    },
    Shutdown {
        client: String,
    },
    #[serde(rename = "list-sessions")]
    ListSessions {
        client: String,
    },
    #[serde(rename = "load-session")]
    LoadSession {
        client: String,
        #[serde(rename = "session_id")]
        session_id: String,
    },
    #[serde(rename = "permission-response")]
    PermissionResponse {
        id: String,
        client: String,
        allowed: bool,
    },
    #[serde(rename = "set-agent")]
    SetAgent {
        client: String,
        program: String,
        #[serde(default)]
        args: Vec<String>,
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
            KakMessage::Prompt {
                message,
                client,
                context,
            } => {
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
            }
            _ => panic!("expected State"),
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
    fn test_parse_list_sessions() {
        let json = r#"{"type":"list-sessions","client":"c1"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::ListSessions { client } => assert_eq!(client, "c1"),
            _ => panic!("expected ListSessions"),
        }
    }

    #[test]
    fn test_parse_load_session() {
        let json = r#"{"type":"load-session","client":"c1","session_id":"sess-abc"}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::LoadSession {
                session_id, client, ..
            } => {
                assert_eq!(session_id, "sess-abc");
                assert_eq!(client, "c1");
            }
            _ => panic!("expected LoadSession"),
        }
    }

    #[test]
    fn test_parse_permission_response() {
        let json = r#"{"type":"permission-response","id":"perm1","client":"c1","allowed":true}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::PermissionResponse {
                id,
                client,
                allowed,
            } => {
                assert_eq!(id, "perm1");
                assert_eq!(client, "c1");
                assert!(allowed);
            }
            _ => panic!("expected PermissionResponse"),
        }
    }

    #[test]
    fn test_parse_set_agent() {
        let json = r#"{"type":"set-agent","client":"c1","program":"claude","args":["--acp"]}"#;
        let msg: KakMessage = serde_json::from_str(json).unwrap();
        match msg {
            KakMessage::SetAgent {
                program, args, ..
            } => {
                assert_eq!(program, "claude");
                assert_eq!(args, vec!["--acp"]);
            }
            _ => panic!("expected SetAgent"),
        }
    }
}
