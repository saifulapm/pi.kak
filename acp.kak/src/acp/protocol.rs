use serde::{Deserialize, Serialize};
use serde_json::Value;

// ---------------------------------------------------------------------------
// JSON-RPC 2.0 base types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: &'static str,
    pub id: u64,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl JsonRpcRequest {
    pub fn new(id: u64, method: &str, params: Option<Value>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            method: method.to_string(),
            params,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct JsonRpcNotification {
    pub jsonrpc: &'static str,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl JsonRpcNotification {
    pub fn new(method: &str, params: Option<Value>) -> Self {
        Self {
            jsonrpc: "2.0",
            method: method.to_string(),
            params,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct JsonRpcMessage {
    pub jsonrpc: String,
    #[serde(default)]
    pub id: Option<Value>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub params: Option<Value>,
    #[serde(default)]
    pub result: Option<Value>,
    #[serde(default)]
    pub error: Option<JsonRpcError>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct JsonRpcError {
    pub code: i64,
    pub message: String,
    #[serde(default)]
    pub data: Option<Value>,
}

impl JsonRpcMessage {
    /// Returns true if this is a response (has id but no method).
    pub fn is_response(&self) -> bool {
        self.id.is_some() && self.method.is_none()
    }

    /// Returns true if this is a notification (has method but no id).
    pub fn is_notification(&self) -> bool {
        self.method.is_some() && self.id.is_none()
    }

    /// Returns true if this is a request (has both method and id).
    pub fn is_request(&self) -> bool {
        self.method.is_some() && self.id.is_some()
    }
}

// ---------------------------------------------------------------------------
// ACP Client → Agent requests
// ---------------------------------------------------------------------------

/// Build an `initialize` request.
pub fn initialize_request(id: u64, client_name: &str, client_version: &str) -> JsonRpcRequest {
    let params = serde_json::json!({
        "protocolVersion": 1,
        "clientInfo": {
            "name": client_name,
            "version": client_version,
        },
        "capabilities": {
            "textFiles": {
                "read": true,
                "write": true,
            },
            "terminal": {
                "execute": true,
            },
        },
    });
    JsonRpcRequest::new(id, "initialize", Some(params))
}

/// Build a `session/new` request.
pub fn session_new_request(id: u64) -> JsonRpcRequest {
    JsonRpcRequest::new(id, "session/new", None)
}

/// Build a `session/prompt` request.
pub fn session_prompt_request(id: u64, session_id: &str, prompt_text: &str) -> JsonRpcRequest {
    let params = serde_json::json!({
        "sessionId": session_id,
        "prompt": [{
            "type": "text",
            "text": prompt_text,
        }],
    });
    JsonRpcRequest::new(id, "session/prompt", Some(params))
}

/// Build a `session/cancel` notification.
pub fn session_cancel_notification(session_id: &str) -> JsonRpcNotification {
    let params = serde_json::json!({
        "sessionId": session_id,
    });
    JsonRpcNotification::new("session/cancel", Some(params))
}

/// Build a `session/list` request.
pub fn session_list_request(id: u64) -> JsonRpcRequest {
    JsonRpcRequest::new(id, "session/list", None)
}

/// Build a `session/load` request.
pub fn session_load_request(id: u64, session_id: &str) -> JsonRpcRequest {
    let params = serde_json::json!({
        "sessionId": session_id,
    });
    JsonRpcRequest::new(id, "session/load", Some(params))
}

/// Build a `session/close` request.
pub fn session_close_request(id: u64, session_id: &str) -> JsonRpcRequest {
    let params = serde_json::json!({
        "sessionId": session_id,
    });
    JsonRpcRequest::new(id, "session/close", Some(params))
}

// ---------------------------------------------------------------------------
// ACP Agent → Client notifications (parsed from stdout)
// ---------------------------------------------------------------------------

/// Parsed `session/update` notification content.
#[derive(Debug, Clone)]
pub enum SessionUpdate {
    /// Agent message text chunk.
    MessageChunk { text: String },
    /// Tool call status update.
    ToolCall {
        id: String,
        name: String,
        status: ToolCallStatus,
        #[allow(dead_code)]
        args: Option<Value>,
        result: Option<Value>,
    },
    /// Agent plan update.
    Plan { tasks: Vec<PlanTask> },
    /// Permission request from agent.
    PermissionRequest {
        id: String,
        tool_name: String,
        args: Option<Value>,
    },
    /// Unknown update type.
    Unknown(Value),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ToolCallStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
}

#[derive(Debug, Clone)]
pub struct PlanTask {
    pub description: String,
    pub status: String,
}

/// Parse a `session/update` params value into a structured SessionUpdate.
pub fn parse_session_update(params: &Value) -> SessionUpdate {
    let update_type = params
        .get("type")
        .and_then(|t| t.as_str())
        .unwrap_or("");

    match update_type {
        "agent_message_chunk" => {
            let text = params
                .get("text")
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string();
            SessionUpdate::MessageChunk { text }
        }
        "tool_call" => {
            let id = params
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let name = params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let status_str = params
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("pending");
            let status = match status_str {
                "in_progress" => ToolCallStatus::InProgress,
                "completed" => ToolCallStatus::Completed,
                "failed" => ToolCallStatus::Failed,
                _ => ToolCallStatus::Pending,
            };
            let args = params.get("args").cloned();
            let result = params.get("result").cloned();
            SessionUpdate::ToolCall {
                id,
                name,
                status,
                args,
                result,
            }
        }
        "plan" => {
            let tasks = params
                .get("tasks")
                .and_then(|t| t.as_array())
                .map(|arr| {
                    arr.iter()
                        .map(|t| PlanTask {
                            description: t
                                .get("description")
                                .and_then(|d| d.as_str())
                                .unwrap_or("")
                                .to_string(),
                            status: t
                                .get("status")
                                .and_then(|s| s.as_str())
                                .unwrap_or("pending")
                                .to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            SessionUpdate::Plan { tasks }
        }
        "permission_request" => {
            let id = params
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let tool_name = params
                .get("toolName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let args = params.get("args").cloned();
            SessionUpdate::PermissionRequest {
                id,
                tool_name,
                args,
            }
        }
        _ => SessionUpdate::Unknown(params.clone()),
    }
}

/// Parse the stop reason from a `session/prompt` response.
pub fn parse_stop_reason(result: &Value) -> &str {
    result
        .get("stopReason")
        .and_then(|s| s.as_str())
        .unwrap_or("unknown")
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initialize_request() {
        let req = initialize_request(1, "kak-acp", "0.1.0");
        let v = serde_json::to_value(&req).unwrap();
        assert_eq!(v["jsonrpc"], "2.0");
        assert_eq!(v["id"], 1);
        assert_eq!(v["method"], "initialize");
        assert_eq!(v["params"]["protocolVersion"], 1);
        assert_eq!(v["params"]["clientInfo"]["name"], "kak-acp");
    }

    #[test]
    fn test_session_new_request() {
        let req = session_new_request(2);
        let v = serde_json::to_value(&req).unwrap();
        assert_eq!(v["method"], "session/new");
        assert!(v.get("params").is_none());
    }

    #[test]
    fn test_session_prompt_request() {
        let req = session_prompt_request(3, "sess-1", "hello world");
        let v = serde_json::to_value(&req).unwrap();
        assert_eq!(v["method"], "session/prompt");
        assert_eq!(v["params"]["sessionId"], "sess-1");
        assert_eq!(v["params"]["prompt"][0]["type"], "text");
        assert_eq!(v["params"]["prompt"][0]["text"], "hello world");
    }

    #[test]
    fn test_session_cancel_notification() {
        let notif = session_cancel_notification("sess-1");
        let v = serde_json::to_value(&notif).unwrap();
        assert_eq!(v["method"], "session/cancel");
        assert!(v.get("id").is_none());
    }

    #[test]
    fn test_parse_response() {
        let json = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}"#;
        let msg: JsonRpcMessage = serde_json::from_str(json).unwrap();
        assert!(msg.is_response());
        assert!(!msg.is_notification());
        assert!(!msg.is_request());
    }

    #[test]
    fn test_parse_notification() {
        let json = r#"{"jsonrpc":"2.0","method":"session/update","params":{"type":"agent_message_chunk","text":"hello"}}"#;
        let msg: JsonRpcMessage = serde_json::from_str(json).unwrap();
        assert!(msg.is_notification());
        assert!(!msg.is_response());
    }

    #[test]
    fn test_parse_error_response() {
        let json = r#"{"jsonrpc":"2.0","id":5,"error":{"code":-32600,"message":"Invalid Request"}}"#;
        let msg: JsonRpcMessage = serde_json::from_str(json).unwrap();
        assert!(msg.is_response());
        let err = msg.error.unwrap();
        assert_eq!(err.code, -32600);
        assert_eq!(err.message, "Invalid Request");
    }

    #[test]
    fn test_parse_session_update_message_chunk() {
        let params = serde_json::json!({"type": "agent_message_chunk", "text": "hello world"});
        match parse_session_update(&params) {
            SessionUpdate::MessageChunk { text } => assert_eq!(text, "hello world"),
            _ => panic!("expected MessageChunk"),
        }
    }

    #[test]
    fn test_parse_session_update_tool_call() {
        let params = serde_json::json!({
            "type": "tool_call",
            "id": "tc1",
            "name": "Bash",
            "status": "completed",
            "args": {"command": "ls"},
            "result": {"output": "file.txt"}
        });
        match parse_session_update(&params) {
            SessionUpdate::ToolCall { id, name, status, .. } => {
                assert_eq!(id, "tc1");
                assert_eq!(name, "Bash");
                assert_eq!(status, ToolCallStatus::Completed);
            }
            _ => panic!("expected ToolCall"),
        }
    }

    #[test]
    fn test_parse_session_update_plan() {
        let params = serde_json::json!({
            "type": "plan",
            "tasks": [
                {"description": "Read files", "status": "completed"},
                {"description": "Write code", "status": "in_progress"}
            ]
        });
        match parse_session_update(&params) {
            SessionUpdate::Plan { tasks } => {
                assert_eq!(tasks.len(), 2);
                assert_eq!(tasks[0].description, "Read files");
                assert_eq!(tasks[1].status, "in_progress");
            }
            _ => panic!("expected Plan"),
        }
    }

    #[test]
    fn test_parse_session_update_unknown() {
        let params = serde_json::json!({"type": "future_event", "data": 42});
        assert!(matches!(parse_session_update(&params), SessionUpdate::Unknown(_)));
    }

    #[test]
    fn test_parse_stop_reason() {
        let result = serde_json::json!({"stopReason": "end_turn"});
        assert_eq!(parse_stop_reason(&result), "end_turn");
    }

    #[test]
    fn test_session_list_request() {
        let req = session_list_request(10);
        let v = serde_json::to_value(&req).unwrap();
        assert_eq!(v["method"], "session/list");
    }

    #[test]
    fn test_session_load_request() {
        let req = session_load_request(11, "sess-abc");
        let v = serde_json::to_value(&req).unwrap();
        assert_eq!(v["method"], "session/load");
        assert_eq!(v["params"]["sessionId"], "sess-abc");
    }
}
