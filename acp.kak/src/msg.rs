use serde_json::json;

pub fn prompt(
    client: &str,
    message: &str,
    file: &str,
    selection: &str,
    line: &str,
    col: &str,
    language: &str,
) -> String {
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
    })
    .to_string()
}

pub fn simple(msg_type: &str, client: &str) -> String {
    json!({ "type": msg_type, "client": client }).to_string()
}

pub fn state(
    client: &str,
    file: &str,
    selection: &str,
    line: &str,
    col: &str,
    language: &str,
) -> String {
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
    })
    .to_string()
}

pub fn permission_response(id: &str, client: &str, allowed: bool) -> String {
    json!({
        "type": "permission-response",
        "id": id,
        "client": client,
        "allowed": allowed,
    })
    .to_string()
}

pub fn load_session(client: &str, session_id: &str) -> String {
    json!({
        "type": "load-session",
        "client": client,
        "session_id": session_id,
    })
    .to_string()
}

pub fn set_agent(client: &str, program: &str, args: &str) -> String {
    let args_vec: Vec<&str> = if args.is_empty() {
        vec![]
    } else {
        args.split_whitespace().collect()
    };
    json!({
        "type": "set-agent",
        "client": client,
        "program": program,
        "args": args_vec,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prompt_json() {
        let json = prompt("c1", "fix this", "main.rs", "let x = 5;", "5", "3", "rust");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "prompt");
        assert_eq!(parsed["message"], "fix this");
        assert_eq!(parsed["context"]["file"], "main.rs");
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
    fn test_permission_response() {
        let json = permission_response("perm1", "c1", true);
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "permission-response");
        assert_eq!(parsed["allowed"], true);
    }

    #[test]
    fn test_load_session() {
        let json = load_session("c1", "sess-abc");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "load-session");
        assert_eq!(parsed["session_id"], "sess-abc");
    }

    #[test]
    fn test_set_agent() {
        let json = set_agent("c1", "claude", "--acp --verbose");
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "set-agent");
        assert_eq!(parsed["program"], "claude");
        assert_eq!(parsed["args"][0], "--acp");
        assert_eq!(parsed["args"][1], "--verbose");
    }
}
