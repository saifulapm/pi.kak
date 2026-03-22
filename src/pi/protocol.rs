use serde::{Deserialize, Serialize};
use serde_json::Value;

// ---------------------------------------------------------------------------
// Commands sent TO PI (stdin)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PiCommand {
    Prompt {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        message: String,
        #[serde(
            rename = "streamingBehavior",
            skip_serializing_if = "Option::is_none"
        )]
        streaming_behavior: Option<String>,
    },
    Steer {
        message: String,
    },
    #[serde(rename = "follow_up")]
    FollowUp {
        message: String,
    },
    Abort,
    #[serde(rename = "new_session")]
    NewSession,
    #[serde(rename = "get_state")]
    GetState,
    #[serde(rename = "set_model")]
    SetModel {
        provider: String,
        #[serde(rename = "modelId")]
        model_id: String,
    },
    #[serde(rename = "cycle_thinking_level")]
    CycleThinkingLevel,
    Compact {
        #[serde(
            rename = "customInstructions",
            skip_serializing_if = "Option::is_none"
        )]
        custom_instructions: Option<String>,
    },
    #[serde(rename = "get_session_stats")]
    GetSessionStats,
    #[serde(rename = "extension_ui_response")]
    ExtensionUiResponse {
        id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        value: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        confirmed: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        cancelled: Option<bool>,
    },
    #[serde(rename = "cycle_model")]
    CycleModel,
    #[serde(rename = "get_available_models")]
    GetAvailableModels,
    #[serde(rename = "set_thinking_level")]
    SetThinkingLevel {
        level: String,
    },
    #[serde(rename = "set_auto_compaction")]
    SetAutoCompaction {
        enabled: bool,
    },
    #[serde(rename = "set_auto_retry")]
    SetAutoRetry {
        enabled: bool,
    },
    #[serde(rename = "abort_retry")]
    AbortRetry,
    Bash {
        command: String,
    },
    #[serde(rename = "abort_bash")]
    AbortBash,
    #[serde(rename = "export_html")]
    ExportHtml {
        #[serde(rename = "outputPath", skip_serializing_if = "Option::is_none")]
        output_path: Option<String>,
    },
    #[serde(rename = "switch_session")]
    SwitchSession {
        #[serde(rename = "sessionPath")]
        session_path: String,
    },
    Fork {
        #[serde(rename = "entryId")]
        entry_id: String,
    },
    #[serde(rename = "get_fork_messages")]
    GetForkMessages,
    #[serde(rename = "get_last_assistant_text")]
    GetLastAssistantText,
    #[serde(rename = "set_session_name")]
    SetSessionName {
        name: String,
    },
    #[serde(rename = "get_commands")]
    GetCommands,
    #[serde(rename = "get_messages")]
    GetMessages,
}

// ---------------------------------------------------------------------------
// Events received FROM PI (stdout)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PiEvent {
    Response {
        #[serde(default)]
        id: Option<String>,
        command: String,
        success: bool,
        #[serde(default)]
        error: Option<String>,
        #[serde(default)]
        data: Option<Value>,
    },
    #[serde(rename = "agent_start")]
    AgentStart,
    #[serde(rename = "agent_end")]
    AgentEnd {
        #[serde(default)]
        messages: Vec<Value>,
    },
    #[serde(rename = "turn_start")]
    TurnStart,
    #[serde(rename = "turn_end")]
    TurnEnd,
    #[serde(rename = "message_start")]
    MessageStart,
    #[serde(rename = "message_end")]
    MessageEnd,
    #[serde(rename = "message_update")]
    MessageUpdate {
        #[serde(default)]
        message: Option<Value>,
        #[serde(rename = "assistantMessageEvent")]
        assistant_message_event: AssistantMessageEvent,
    },
    #[serde(rename = "tool_execution_start")]
    ToolExecutionStart {
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        #[serde(rename = "toolName")]
        tool_name: String,
        #[serde(default)]
        args: Option<Value>,
    },
    #[serde(rename = "tool_execution_update")]
    ToolExecutionUpdate {
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        #[serde(rename = "toolName")]
        tool_name: String,
        #[serde(default)]
        args: Option<Value>,
        #[serde(rename = "partialResult", default)]
        partial_result: Option<Value>,
    },
    #[serde(rename = "tool_execution_end")]
    ToolExecutionEnd {
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
        #[serde(rename = "toolName")]
        tool_name: String,
        #[serde(default)]
        result: Option<Value>,
        #[serde(rename = "isError", default)]
        is_error: bool,
    },
    #[serde(rename = "auto_compaction_start")]
    AutoCompactionStart {
        #[serde(default)]
        reason: Option<String>,
    },
    #[serde(rename = "auto_compaction_end")]
    AutoCompactionEnd {
        #[serde(default)]
        aborted: bool,
    },
    #[serde(rename = "auto_retry_start")]
    AutoRetryStart {
        #[serde(default)]
        attempt: u32,
        #[serde(rename = "maxAttempts", default)]
        max_attempts: u32,
        #[serde(rename = "delayMs", default)]
        delay_ms: u64,
    },
    #[serde(rename = "auto_retry_end")]
    AutoRetryEnd {
        #[serde(default)]
        success: bool,
        #[serde(default)]
        attempt: u32,
    },
    #[serde(rename = "extension_ui_request")]
    ExtensionUiRequest(ExtensionUiRequest),
    #[serde(rename = "extension_error")]
    ExtensionError,
    #[serde(other)]
    Unknown,
}

// ---------------------------------------------------------------------------
// AssistantMessageEvent
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AssistantMessageEvent {
    Start,
    #[serde(rename = "text_start")]
    TextStart,
    #[serde(rename = "text_delta")]
    TextDelta { delta: String },
    #[serde(rename = "text_end")]
    TextEnd,
    #[serde(rename = "thinking_start")]
    ThinkingStart,
    #[serde(rename = "thinking_delta")]
    ThinkingDelta { delta: String },
    #[serde(rename = "thinking_end")]
    ThinkingEnd,
    #[serde(rename = "toolcall_start")]
    ToolcallStart,
    #[serde(rename = "toolcall_delta")]
    ToolcallDelta,
    #[serde(rename = "toolcall_end")]
    ToolcallEnd,
    Done {
        #[serde(default)]
        reason: Option<String>,
    },
    Error {
        #[serde(default)]
        reason: Option<String>,
    },
    #[serde(other)]
    Unknown,
}

// ---------------------------------------------------------------------------
// ExtensionUiRequest
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct ExtensionUiRequest {
    pub id: String,
    #[serde(flatten)]
    pub method: UiMethod,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "method", rename_all = "camelCase")]
pub enum UiMethod {
    Select {
        title: String,
        options: Vec<String>,
        #[serde(default)]
        timeout: Option<u64>,
    },
    Confirm {
        title: String,
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        timeout: Option<u64>,
    },
    Input {
        title: String,
        #[serde(default)]
        placeholder: Option<String>,
        #[serde(default)]
        timeout: Option<u64>,
    },
    Editor {
        title: String,
        #[serde(default)]
        prefill: Option<String>,
    },
    Notify {
        message: String,
        #[serde(rename = "notifyType", default)]
        notify_type: Option<String>,
    },
    SetStatus {
        #[serde(rename = "statusKey")]
        status_key: String,
        #[serde(rename = "statusText", default)]
        status_text: Option<String>,
    },
    SetTitle {
        title: String,
    },
    #[serde(rename = "setEditorText")]
    SetEditorText {
        text: String,
    },
    SetWidget {
        #[serde(rename = "widgetKey")]
        widget_key: String,
        #[serde(rename = "widgetLines", default)]
        widget_lines: Option<Vec<String>>,
        #[serde(rename = "widgetPlacement", default)]
        widget_placement: Option<String>,
    },
    #[serde(other)]
    Unknown,
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // 1. parse response success
    #[test]
    fn parse_response_success() {
        let j = json!({
            "type": "response",
            "command": "prompt",
            "success": true,
            "id": "abc"
        });
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::Response { id, command, success, error, .. } => {
                assert_eq!(id.as_deref(), Some("abc"));
                assert_eq!(command, "prompt");
                assert!(success);
                assert!(error.is_none());
            }
            _ => panic!("expected Response"),
        }
    }

    // 2. parse response error
    #[test]
    fn parse_response_error() {
        let j = json!({
            "type": "response",
            "command": "prompt",
            "success": false,
            "error": "something went wrong"
        });
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::Response { success, error, .. } => {
                assert!(!success);
                assert_eq!(error.as_deref(), Some("something went wrong"));
            }
            _ => panic!("expected Response"),
        }
    }

    // 3. parse agent_start
    #[test]
    fn parse_agent_start() {
        let j = json!({"type": "agent_start"});
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        assert!(matches!(ev, PiEvent::AgentStart));
    }

    // 4. parse agent_end
    #[test]
    fn parse_agent_end() {
        let j = json!({"type": "agent_end", "messages": [{"role": "assistant"}]});
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::AgentEnd { messages } => assert_eq!(messages.len(), 1),
            _ => panic!("expected AgentEnd"),
        }
    }

    // 5. parse message_update with text_delta
    #[test]
    fn parse_message_update_text_delta() {
        let j = json!({
            "type": "message_update",
            "assistantMessageEvent": {
                "type": "text_delta",
                "delta": "hello"
            }
        });
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::MessageUpdate { assistant_message_event, .. } => {
                match assistant_message_event {
                    AssistantMessageEvent::TextDelta { delta } => assert_eq!(delta, "hello"),
                    _ => panic!("expected TextDelta"),
                }
            }
            _ => panic!("expected MessageUpdate"),
        }
    }

    // 6. parse message_update with thinking_delta
    #[test]
    fn parse_message_update_thinking_delta() {
        let j = json!({
            "type": "message_update",
            "assistantMessageEvent": {
                "type": "thinking_delta",
                "delta": "hmm"
            }
        });
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::MessageUpdate { assistant_message_event, .. } => {
                match assistant_message_event {
                    AssistantMessageEvent::ThinkingDelta { delta } => assert_eq!(delta, "hmm"),
                    _ => panic!("expected ThinkingDelta"),
                }
            }
            _ => panic!("expected MessageUpdate"),
        }
    }

    // 7. parse tool_execution_start
    #[test]
    fn parse_tool_execution_start() {
        let j = json!({
            "type": "tool_execution_start",
            "toolCallId": "tc1",
            "toolName": "Read",
            "args": {"path": "/tmp"}
        });
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::ToolExecutionStart { tool_call_id, tool_name, args } => {
                assert_eq!(tool_call_id, "tc1");
                assert_eq!(tool_name, "Read");
                assert!(args.is_some());
            }
            _ => panic!("expected ToolExecutionStart"),
        }
    }

    // 8. parse tool_execution_end
    #[test]
    fn parse_tool_execution_end() {
        let j = json!({
            "type": "tool_execution_end",
            "toolCallId": "tc1",
            "toolName": "Read",
            "result": "file contents",
            "isError": false
        });
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::ToolExecutionEnd { tool_call_id, tool_name, is_error, .. } => {
                assert_eq!(tool_call_id, "tc1");
                assert_eq!(tool_name, "Read");
                assert!(!is_error);
            }
            _ => panic!("expected ToolExecutionEnd"),
        }
    }

    // 9. parse extension_ui_request select
    #[test]
    fn parse_extension_ui_request_select() {
        let j = json!({
            "type": "extension_ui_request",
            "id": "ui1",
            "method": "select",
            "title": "Pick one",
            "options": ["a", "b", "c"],
            "timeout": 30
        });
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::ExtensionUiRequest(req) => {
                assert_eq!(req.id, "ui1");
                match req.method {
                    UiMethod::Select { title, options, timeout } => {
                        assert_eq!(title, "Pick one");
                        assert_eq!(options, vec!["a", "b", "c"]);
                        assert_eq!(timeout, Some(30));
                    }
                    _ => panic!("expected Select"),
                }
            }
            _ => panic!("expected ExtensionUiRequest"),
        }
    }

    // 10. parse extension_ui_request confirm
    #[test]
    fn parse_extension_ui_request_confirm() {
        let j = json!({
            "type": "extension_ui_request",
            "id": "ui2",
            "method": "confirm",
            "title": "Are you sure?",
            "message": "This is destructive"
        });
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::ExtensionUiRequest(req) => {
                match req.method {
                    UiMethod::Confirm { title, message, .. } => {
                        assert_eq!(title, "Are you sure?");
                        assert_eq!(message.as_deref(), Some("This is destructive"));
                    }
                    _ => panic!("expected Confirm"),
                }
            }
            _ => panic!("expected ExtensionUiRequest"),
        }
    }

    // 11. parse extension_ui_request notify
    #[test]
    fn parse_extension_ui_request_notify() {
        let j = json!({
            "type": "extension_ui_request",
            "id": "ui3",
            "method": "notify",
            "message": "Done!",
            "notifyType": "info"
        });
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::ExtensionUiRequest(req) => {
                match req.method {
                    UiMethod::Notify { message, notify_type } => {
                        assert_eq!(message, "Done!");
                        assert_eq!(notify_type.as_deref(), Some("info"));
                    }
                    _ => panic!("expected Notify"),
                }
            }
            _ => panic!("expected ExtensionUiRequest"),
        }
    }

    // 12. parse done event
    #[test]
    fn parse_done_event() {
        let j = json!({
            "type": "message_update",
            "assistantMessageEvent": {
                "type": "done",
                "reason": "end_turn"
            }
        });
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::MessageUpdate { assistant_message_event, .. } => {
                match assistant_message_event {
                    AssistantMessageEvent::Done { reason } => {
                        assert_eq!(reason.as_deref(), Some("end_turn"));
                    }
                    _ => panic!("expected Done"),
                }
            }
            _ => panic!("expected MessageUpdate"),
        }
    }

    // 13. serialize prompt command
    #[test]
    fn serialize_prompt_command() {
        let cmd = PiCommand::Prompt {
            id: Some("p1".into()),
            message: "hello".into(),
            streaming_behavior: Some("buffered".into()),
        };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "prompt");
        assert_eq!(v["id"], "p1");
        assert_eq!(v["message"], "hello");
        assert_eq!(v["streamingBehavior"], "buffered");
    }

    // 14. serialize steer command
    #[test]
    fn serialize_steer_command() {
        let cmd = PiCommand::Steer { message: "be concise".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "steer");
        assert_eq!(v["message"], "be concise");
    }

    // 15. serialize abort command
    #[test]
    fn serialize_abort_command() {
        let cmd = PiCommand::Abort;
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "abort");
    }

    // 16. serialize follow_up command
    #[test]
    fn serialize_follow_up_command() {
        let cmd = PiCommand::FollowUp { message: "and then?".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "follow_up");
        assert_eq!(v["message"], "and then?");
    }

    // 17. serialize extension_ui_response
    #[test]
    fn serialize_extension_ui_response() {
        let cmd = PiCommand::ExtensionUiResponse {
            id: "ui1".into(),
            value: Some("option_a".into()),
            confirmed: None,
            cancelled: None,
        };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "extension_ui_response");
        assert_eq!(v["id"], "ui1");
        assert_eq!(v["value"], "option_a");
        assert!(v.get("confirmed").is_none());
    }

    #[test]
    fn serialize_cycle_model() {
        let cmd = PiCommand::CycleModel;
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "cycle_model");
    }

    #[test]
    fn serialize_set_thinking_level() {
        let cmd = PiCommand::SetThinkingLevel { level: "high".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "set_thinking_level");
        assert_eq!(v["level"], "high");
    }

    #[test]
    fn serialize_set_auto_compaction() {
        let cmd = PiCommand::SetAutoCompaction { enabled: false };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "set_auto_compaction");
        assert_eq!(v["enabled"], false);
    }

    #[test]
    fn serialize_bash() {
        let cmd = PiCommand::Bash { command: "ls -la".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "bash");
        assert_eq!(v["command"], "ls -la");
    }

    #[test]
    fn serialize_export_html() {
        let cmd = PiCommand::ExportHtml { output_path: Some("/tmp/out.html".into()) };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "export_html");
        assert_eq!(v["outputPath"], "/tmp/out.html");
    }

    #[test]
    fn serialize_export_html_no_path() {
        let cmd = PiCommand::ExportHtml { output_path: None };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "export_html");
        assert!(v.get("outputPath").is_none());
    }

    #[test]
    fn serialize_switch_session() {
        let cmd = PiCommand::SwitchSession { session_path: "/tmp/s.jsonl".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "switch_session");
        assert_eq!(v["sessionPath"], "/tmp/s.jsonl");
    }

    #[test]
    fn serialize_fork() {
        let cmd = PiCommand::Fork { entry_id: "abc123".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "fork");
        assert_eq!(v["entryId"], "abc123");
    }

    #[test]
    fn serialize_set_session_name() {
        let cmd = PiCommand::SetSessionName { name: "my session".into() };
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "set_session_name");
        assert_eq!(v["name"], "my session");
    }

    #[test]
    fn serialize_get_commands() {
        let cmd = PiCommand::GetCommands;
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "get_commands");
    }

    #[test]
    fn serialize_get_available_models() {
        let cmd = PiCommand::GetAvailableModels;
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "get_available_models");
    }

    #[test]
    fn serialize_get_fork_messages() {
        let cmd = PiCommand::GetForkMessages;
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "get_fork_messages");
    }

    #[test]
    fn serialize_get_last_assistant_text() {
        let cmd = PiCommand::GetLastAssistantText;
        let v = serde_json::to_value(&cmd).unwrap();
        assert_eq!(v["type"], "get_last_assistant_text");
    }

    // 18. parse unknown event
    #[test]
    fn parse_unknown_event() {
        let j = json!({"type": "some_future_event", "data": 42});
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        assert!(matches!(ev, PiEvent::Unknown));
    }

    // 19. parse unknown assistant message event
    #[test]
    fn parse_unknown_assistant_message_event() {
        let j = json!({
            "type": "message_update",
            "assistantMessageEvent": {
                "type": "some_new_event"
            }
        });
        let ev: PiEvent = serde_json::from_value(j).unwrap();
        match ev {
            PiEvent::MessageUpdate { assistant_message_event, .. } => {
                assert!(matches!(assistant_message_event, AssistantMessageEvent::Unknown));
            }
            _ => panic!("expected MessageUpdate"),
        }
    }
}
