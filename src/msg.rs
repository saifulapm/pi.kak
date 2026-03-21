use serde_json::json;

pub fn prompt(client: &str, message: &str, file: &str, selection: &str, line: &str, col: &str, language: &str) -> String {
    json!({
        "type": "prompt",
        "message": message,
        "client": client,
        "context": {
            "file": file,
            "selection": selection,
            "cursor": {
                "line": line.parse::<usize>().unwrap_or(0),
                "col": col.parse::<usize>().unwrap_or(0),
            },
            "language": language,
        }
    }).to_string()
}

pub fn steer(client: &str, message: &str) -> String {
    json!({ "type": "steer", "message": message, "client": client }).to_string()
}

pub fn simple(msg_type: &str, client: &str) -> String {
    json!({ "type": msg_type, "client": client }).to_string()
}

pub fn state(client: &str, file: &str, selection: &str, line: &str, col: &str, language: &str) -> String {
    json!({
        "type": "state",
        "client": client,
        "file": file,
        "selection": selection,
        "cursor": {
            "line": line.parse::<usize>().unwrap_or(0),
            "col": col.parse::<usize>().unwrap_or(0),
        },
        "language": language,
    }).to_string()
}

pub fn set_model(client: &str, provider: &str, model_id: &str) -> String {
    json!({
        "type": "set-model",
        "client": client,
        "provider": provider,
        "model_id": model_id,
    }).to_string()
}

pub fn ui_response(id: &str, client: &str, value: &str) -> String {
    json!({ "type": "ui-response", "id": id, "value": value, "client": client }).to_string()
}

pub fn ui_response_confirm(id: &str, client: &str, confirmed: bool) -> String {
    json!({ "type": "ui-response", "id": id, "confirmed": confirmed, "client": client }).to_string()
}

pub fn follow_up(client: &str, message: &str) -> String {
    json!({ "type": "follow-up", "message": message, "client": client }).to_string()
}

pub fn set_thinking_level(client: &str, level: &str) -> String {
    json!({ "type": "set-thinking-level", "client": client, "level": level }).to_string()
}

pub fn bash_cmd(client: &str, command: &str) -> String {
    json!({ "type": "run-bash", "client": client, "command": command }).to_string()
}

pub fn switch_session(client: &str, session_path: &str) -> String {
    json!({ "type": "switch-session", "client": client, "session_path": session_path }).to_string()
}

pub fn fork_msg(client: &str, entry_id: &str) -> String {
    json!({ "type": "fork", "client": client, "entry_id": entry_id }).to_string()
}

pub fn set_session_name(client: &str, name: &str) -> String {
    json!({ "type": "set-session-name", "client": client, "name": name }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prompt_json_with_special_chars() {
        let json = prompt("c1", "fix \"this\" code", "main.rs", "let x = \"hello\\nworld\";", "5", "3", "rust");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "prompt");
        assert_eq!(parsed["message"], "fix \"this\" code");
        assert_eq!(parsed["context"]["selection"], "let x = \"hello\\nworld\";");
    }

    #[test]
    fn test_state_json() {
        let json = state("c1", "lib.rs", "", "10", "3", "rust");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "state");
        assert_eq!(parsed["cursor"]["line"], 10);
    }

    #[test]
    fn test_simple_json() {
        let json = simple("abort", "c1");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "abort");
    }

    #[test]
    fn test_ui_response_confirm() {
        let json = ui_response_confirm("abc", "c1", true);
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["confirmed"], true);
    }

    #[test]
    fn test_follow_up() {
        let json = follow_up("c1", "then what?");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "follow-up");
        assert_eq!(parsed["message"], "then what?");
    }

    #[test]
    fn test_set_thinking_level() {
        let json = set_thinking_level("c1", "high");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "set-thinking-level");
        assert_eq!(parsed["level"], "high");
    }

    #[test]
    fn test_bash_cmd() {
        let json = bash_cmd("c1", "echo \"hello world\"");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "run-bash");
        assert_eq!(parsed["command"], "echo \"hello world\"");
    }

    #[test]
    fn test_switch_session() {
        let json = switch_session("c1", "/tmp/session.jsonl");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "switch-session");
        assert_eq!(parsed["session_path"], "/tmp/session.jsonl");
    }

    #[test]
    fn test_fork_msg() {
        let json = fork_msg("c1", "entry-abc");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "fork");
        assert_eq!(parsed["entry_id"], "entry-abc");
    }

    #[test]
    fn test_set_session_name() {
        let json = set_session_name("c1", "my project");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "set-session-name");
        assert_eq!(parsed["name"], "my project");
    }
}
