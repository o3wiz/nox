//! Minimal, token-efficient Model Context Protocol (MCP) stdio server for Nox.
//!
//! Exposes three declarative tools (`nox_show`, `nox_state`, `nox_tab`) over newline-delimited
//! JSON-RPC 2.0 on stdin/stdout so AI coding agents (Claude Code, Codex, Cursor, Antigravity)
//! can visually demonstrate log findings directly inside a live Nox window.
use crate::{
    APP_VERSION,
    ipc::{
        self, ClientError, IpcRequest, IpcResponse, ShowRequest, StateResponse, TabAction,
        TabRequest,
    },
};
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufWriter, Write},
    path::PathBuf,
};

const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
const LATEST_PROTOCOL_VERSION: &str = SUPPORTED_PROTOCOL_VERSIONS[0];

const SERVER_INSTRUCTIONS: &str = "Control Nox to demonstrate log findings. Use nox_show to open/filter/mark/highlight/jump in one call; nox_state to inspect; nox_tab to switch/clear/close/reload/export.";

const ERR_PARSE: i64 = -32700;
const ERR_INVALID_REQUEST: i64 = -32600;
const ERR_METHOD_NOT_FOUND: i64 = -32601;
const ERR_INVALID_PARAMS: i64 = -32602;

/// Backend abstraction used by the MCP dispatcher (IPC in production, mock in unit tests).
pub trait NoxBackend {
    fn execute(&self, request: IpcRequest, auto_launch: bool) -> Result<IpcResponse, ClientError>;
}

/// Production backend forwarding MCP tool calls to a live Nox GUI over local IPC.
pub struct IpcBackend {
    endpoint: PathBuf,
    config_dir: Option<PathBuf>,
}

impl IpcBackend {
    pub fn new(endpoint: PathBuf, config_dir: Option<PathBuf>) -> Self {
        Self {
            endpoint,
            config_dir,
        }
    }
}

impl NoxBackend for IpcBackend {
    fn execute(&self, request: IpcRequest, auto_launch: bool) -> Result<IpcResponse, ClientError> {
        ipc::send_or_launch(
            &self.endpoint,
            &request,
            auto_launch,
            self.config_dir.as_deref(),
        )
    }
}

/// Runs the MCP server on standard input/output until EOF.
pub fn run_stdio(config_dir: Option<PathBuf>) -> Result<()> {
    let backend = IpcBackend::new(ipc::default_endpoint_path(), config_dir);
    let stdin = io::stdin();
    let stdout = io::stdout();
    serve(stdin.lock(), BufWriter::new(stdout.lock()), &backend)
}

/// Serves newline-delimited JSON-RPC 2.0 MCP messages from `reader` to `writer`.
pub fn serve<R: BufRead, W: Write, B: NoxBackend>(
    mut reader: R,
    mut writer: W,
    backend: &B,
) -> Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        let read = reader.read_line(&mut line).context("Reading MCP stdin")?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(response) = handle_line(trimmed, backend) {
            serde_json::to_writer(&mut writer, &response)?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }
    Ok(())
}

fn negotiate_protocol_version(requested: Option<&str>) -> &'static str {
    if let Some(version) = requested
        && let Some(&matched) = SUPPORTED_PROTOCOL_VERSIONS.iter().find(|&&v| v == version)
    {
        return matched;
    }
    LATEST_PROTOCOL_VERSION
}

fn jsonrpc_ok(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn jsonrpc_err(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message.into()
        }
    })
}

fn tool_ok(payload: &impl serde::Serialize) -> Value {
    let text = serde_json::to_string(payload).unwrap_or_else(|_| "{}".to_owned());
    json!({
        "content": [{ "type": "text", "text": text }]
    })
}

fn tool_err(message: impl Into<String>) -> Value {
    json!({
        "isError": true,
        "content": [{ "type": "text", "text": message.into() }]
    })
}

/// Returns the compact, strict-schema MCP tool definitions.
pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "nox_show",
            "description": "Open/focus a log in Nox and show findings in one call: filter, bookmark/select lines, color-highlight patterns, jump to line, or show a status banner.",
            "annotations": {
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "path": { "type": "string", "description": "File path (omit: active tab)" },
                    "query": { "type": "string", "description": "Filter (\"\" clears)" },
                    "mode": { "type": "string", "enum": ["regex", "literal"] },
                    "case_sensitive": { "type": "boolean" },
                    "whole_word": { "type": "boolean" },
                    "invert": { "type": "boolean" },
                    "highlight_matches": { "type": "boolean" },
                    "context_lines": { "type": "integer", "minimum": 0, "maximum": 100 },
                    "line": { "type": "integer", "minimum": 1, "description": "1-based jump line" },
                    "select_lines": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 1 },
                        "minItems": 2,
                        "maxItems": 2,
                        "description": "1-based [start,end]"
                    },
                    "mark": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 1 },
                        "description": "1-based marks ([] clears)"
                    },
                    "mark_mode": { "type": "string", "enum": ["replace", "add", "remove"] },
                    "highlights": {
                        "type": "array",
                        "description": "Session regex colors ([] clears)",
                        "items": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["pattern", "color"],
                            "properties": {
                                "pattern": { "type": "string" },
                                "color": { "type": "string", "pattern": "^#[0-9A-Fa-f]{6}$" },
                                "case_sensitive": { "type": "boolean" }
                            }
                        }
                    },
                    "pane": { "type": "string", "enum": ["main", "results"] },
                    "results_height": { "type": "number", "minimum": 0, "maximum": 1200 },
                    "follow": { "type": "boolean" },
                    "status": { "type": "string", "description": "Status banner (\"\" clears)" }
                }
            }
        },
        {
            "name": "nox_state",
            "description": "Compact snapshot of open Nox tabs, filter, bookmarks, and cursor line.",
            "annotations": {
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {}
            }
        },
        {
            "name": "nox_tab",
            "description": "Switch, close, reload, clear (reset filter/marks/highlights), or export visible results for a tab.",
            "annotations": {
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["switch", "close", "reload", "clear", "export"] },
                    "index": { "type": "integer", "minimum": 0 },
                    "path": { "type": "string" },
                    "destination": { "type": "string", "description": "Output path (export)" }
                }
            }
        }
    ])
}

/// Processes a single JSON-RPC line and returns an optional response JSON value.
/// Returns `None` for JSON-RPC notifications (messages without an `id`).
pub fn handle_line<B: NoxBackend>(line: &str, backend: &B) -> Option<Value> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(err) => {
            return Some(jsonrpc_err(
                Value::Null,
                ERR_PARSE,
                format!("Parse error: {err}"),
            ));
        }
    };

    let Some(obj) = msg.as_object() else {
        return Some(jsonrpc_err(
            Value::Null,
            ERR_INVALID_REQUEST,
            "Request must be a JSON object",
        ));
    };

    let id = obj.get("id").cloned();
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        // Ignore responses/malformed notifications without an id; error on requests with an id.
        return id
            .map(|id| jsonrpc_err(id, ERR_INVALID_REQUEST, "Missing string \"method\" field"));
    };

    // Notifications (no `id`) never receive a JSON-RPC response.
    let id = id?;

    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(jsonrpc_err(
            id,
            ERR_INVALID_REQUEST,
            "Invalid or missing \"jsonrpc\": \"2.0\"",
        ));
    }

    let params = obj.get("params");

    let response = match method {
        "initialize" => {
            let requested = params
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str);
            let version = negotiate_protocol_version(requested);
            jsonrpc_ok(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {
                        "tools": { "listChanged": false }
                    },
                    "serverInfo": {
                        "name": "nox",
                        "version": APP_VERSION
                    },
                    "instructions": SERVER_INSTRUCTIONS
                }),
            )
        }
        "ping" => jsonrpc_ok(id, json!({})),
        "tools/list" => jsonrpc_ok(id, json!({ "tools": tool_definitions() })),
        "tools/call" => handle_tool_call(id, params, backend),
        _ => jsonrpc_err(
            id,
            ERR_METHOD_NOT_FOUND,
            format!("Unknown method: {method}"),
        ),
    };

    Some(response)
}

fn handle_tool_call<B: NoxBackend>(id: Value, params: Option<&Value>, backend: &B) -> Value {
    let Some(params_obj) = params.and_then(Value::as_object) else {
        return jsonrpc_err(id, ERR_INVALID_PARAMS, "tools/call requires params object");
    };
    let Some(name) = params_obj.get("name").and_then(Value::as_str) else {
        return jsonrpc_err(
            id,
            ERR_INVALID_PARAMS,
            "tools/call requires string \"name\"",
        );
    };
    let args = params_obj
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let result = match name {
        "nox_show" => call_show(args, backend),
        "nox_state" => call_state(args, backend),
        "nox_tab" => call_tab(args, backend),
        _ => return jsonrpc_err(id, ERR_INVALID_PARAMS, format!("Unknown tool: {name}")),
    };

    jsonrpc_ok(id, result)
}

fn call_show<B: NoxBackend>(args: Value, backend: &B) -> Value {
    let req: ShowRequest = match serde_json::from_value(args) {
        Ok(req) => req,
        Err(err) => return tool_err(format!("Invalid nox_show arguments: {err}")),
    };
    if let Err(err) = req.validate() {
        return tool_err(err.to_string());
    }
    match backend.execute(IpcRequest::Show(req), true) {
        Ok(IpcResponse::Show(resp)) => tool_ok(&resp),
        Ok(IpcResponse::Error { message }) => tool_err(message),
        Ok(other) => tool_err(format!("Unexpected IPC response: {other:?}")),
        Err(err) => tool_err(err.to_string()),
    }
}

fn call_state<B: NoxBackend>(args: Value, backend: &B) -> Value {
    if let Some(obj) = args.as_object()
        && !obj.is_empty()
    {
        return tool_err("nox_state takes no arguments");
    }
    match backend.execute(IpcRequest::State, false) {
        Ok(IpcResponse::State(resp)) => tool_ok(&resp),
        Ok(IpcResponse::Error { message }) => tool_err(message),
        Ok(other) => tool_err(format!("Unexpected IPC response: {other:?}")),
        Err(ClientError::NotRunning(_)) => tool_ok(&StateResponse {
            running: false,
            active: None,
            tabs: Vec::new(),
        }),
        Err(err) => tool_err(err.to_string()),
    }
}

fn call_tab<B: NoxBackend>(args: Value, backend: &B) -> Value {
    let req: TabRequest = match serde_json::from_value(args) {
        Ok(req) => req,
        Err(err) => return tool_err(format!("Invalid nox_tab arguments: {err}")),
    };
    if req.action == TabAction::Export
        && req
            .destination
            .as_deref()
            .is_none_or(|dest| dest.trim().is_empty())
    {
        return tool_err("nox_tab action \"export\" requires non-empty \"destination\"");
    }
    match backend.execute(IpcRequest::Tab(req), false) {
        Ok(IpcResponse::Tab(resp)) => tool_ok(&resp),
        Ok(IpcResponse::Error { message }) => tool_err(message),
        Ok(other) => tool_err(format!("Unexpected IPC response: {other:?}")),
        Err(err) => tool_err(err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::{ShowResponse, TabResponse, TabSummary};
    use std::sync::Mutex;

    struct MockBackend {
        calls: Mutex<Vec<(IpcRequest, bool)>>,
        next: Mutex<Option<Result<IpcResponse, ClientError>>>,
    }

    impl MockBackend {
        fn returning(response: Result<IpcResponse, ClientError>) -> Self {
            Self {
                calls: Mutex::new(Vec::new()),
                next: Mutex::new(Some(response)),
            }
        }
    }

    impl NoxBackend for MockBackend {
        fn execute(
            &self,
            request: IpcRequest,
            auto_launch: bool,
        ) -> Result<IpcResponse, ClientError> {
            self.calls.lock().unwrap().push((request, auto_launch));
            self.next
                .lock()
                .unwrap()
                .take()
                .unwrap_or_else(|| Ok(IpcResponse::error("no mock response")))
        }
    }

    #[test]
    fn tools_list_is_minimal_and_token_efficient() {
        let backend = MockBackend::returning(Ok(IpcResponse::State(StateResponse::default())));
        let resp = handle_line(
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
            &backend,
        )
        .unwrap();
        let tools = resp["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 3);
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, vec!["nox_show", "nox_state", "nox_tab"]);

        // Entire tools/list payload stays compact (< 2,500 bytes, ~600 tokens).
        let serialized = serde_json::to_string(&resp["result"]).unwrap();
        assert!(
            serialized.len() < 2500,
            "tools/list too verbose ({} bytes): {serialized}",
            serialized.len()
        );
    }

    #[test]
    fn initialize_negotiates_protocol_version_and_ignores_notifications() {
        let backend = MockBackend::returning(Ok(IpcResponse::State(StateResponse::default())));

        let init = handle_line(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
            &backend,
        )
        .unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(init["result"]["serverInfo"]["name"], "nox");
        assert_eq!(init["result"]["serverInfo"]["version"], APP_VERSION);

        // Unknown future version falls back to latest supported version.
        let init_latest = handle_line(
            r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2099-01-01"}}"#,
            &backend,
        )
        .unwrap();
        assert_eq!(
            init_latest["result"]["protocolVersion"],
            LATEST_PROTOCOL_VERSION
        );

        // Notifications must not emit any response.
        assert!(
            handle_line(
                r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
                &backend
            )
            .is_none()
        );

        // Ping succeeds.
        let ping = handle_line(r#"{"jsonrpc":"2.0","id":"p1","method":"ping"}"#, &backend).unwrap();
        assert_eq!(ping["id"], "p1");
        assert_eq!(ping["result"], json!({}));
    }

    #[test]
    fn nox_state_reports_not_running_cleanly_without_auto_launch() {
        let backend = MockBackend::returning(Err(ClientError::NotRunning("not running".into())));
        let resp = handle_line(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"nox_state","arguments":{}}}"#,
            &backend,
        )
        .unwrap();
        assert!(resp["result"].get("isError").is_none());
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        assert_eq!(text, r#"{"running":false}"#);
        let calls = backend.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert!(!calls[0].1, "nox_state must not auto-launch Nox");
    }

    #[test]
    fn nox_show_validates_and_forwards_with_auto_launch() {
        let backend = MockBackend::returning(Ok(IpcResponse::Show(ShowResponse {
            tab: 0,
            file: "app.log".into(),
            lines: 500,
            matches: Some(4),
            visible: Some(8),
            marks: 2,
            line: Some(42),
            ..Default::default()
        })));
        let resp = handle_line(
            r##"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nox_show","arguments":{"path":"/tmp/app.log","query":"ERROR","mark":[10,42],"line":42,"highlights":[{"pattern":"req-7","color":"#89DCEB"}]}}}"##,
            &backend,
        )
        .unwrap();
        assert!(resp["result"].get("isError").is_none());
        let payload: Value =
            serde_json::from_str(resp["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(payload["file"], "app.log");
        assert_eq!(payload["matches"], 4);
        assert_eq!(payload["marks"], 2);
        assert_eq!(payload["line"], 42);
        // Omitted default fields keep response compact.
        assert!(payload.get("truncated").is_none());
        assert!(payload.get("loading").is_none());
        assert!(backend.calls.lock().unwrap()[0].1);

        // Invalid 0-based line returns tool error without invoking backend.
        let invalid = handle_line(
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"nox_show","arguments":{"line":0}}}"#,
            &backend,
        )
        .unwrap();
        assert_eq!(invalid["result"]["isError"], true);
        assert_eq!(backend.calls.lock().unwrap().len(), 1);
    }

    #[test]
    fn nox_tab_requires_destination_for_export_and_serves_stream() {
        let backend = MockBackend::returning(Ok(IpcResponse::Tab(TabResponse {
            ok: true,
            tab: Some(0),
            tabs: Some(1),
            ..Default::default()
        })));

        let bad_export = handle_line(
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"nox_tab","arguments":{"action":"export"}}}"#,
            &backend,
        )
        .unwrap();
        assert_eq!(bad_export["result"]["isError"], true);

        let input = concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n",
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"nox_tab\",\"arguments\":{\"action\":\"clear\"}}}\n",
            "not-json\n"
        );
        let mut out = Vec::new();
        serve(io::Cursor::new(input), &mut out, &backend).unwrap();
        let lines: Vec<&str> = std::str::from_utf8(&out).unwrap().lines().collect();
        assert_eq!(lines.len(), 3);
        let r1: Value = serde_json::from_str(lines[0]).unwrap();
        let r2: Value = serde_json::from_str(lines[1]).unwrap();
        let r3: Value = serde_json::from_str(lines[2]).unwrap();
        assert_eq!(r1["id"], 1);
        assert_eq!(r2["id"], 2);
        assert_eq!(r3["error"]["code"], ERR_PARSE);

        // Silence unused import warning for TabSummary in test scope.
        let _ = TabSummary {
            i: 0,
            path: String::new(),
            lines: 0,
            query: String::new(),
            mode: None,
            matches: None,
            marks: Vec::new(),
            line: None,
            highlights: 0,
            follow: false,
            error: None,
        };
    }
}
