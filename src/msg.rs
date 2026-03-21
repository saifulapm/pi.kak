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
}
