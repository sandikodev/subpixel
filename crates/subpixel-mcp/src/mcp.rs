use crate::engine::SubpixelEngine;
use serde_json::{Value, json};

const SERVER_INSTRUCTIONS: &str = "subpixel is a zero-screenshot, byte-first computer-use engine. \
Start with `screen_observe` (or `screen_query`) to obtain the Unified Screen Scene Graph (USSG) with exact logical coordinates `[x, y, w, h]`. \
Use `action_predict` to rank candidate clicks/actions before executing, then dispatch `input_pointer` or `input_keyboard` (which automatically verify state transitions via 16x16 raw byte deltas). \
Use `screen_wait_change` after navigation/loading actions instead of blind sleeping, and `screen_capabilities` to inspect active OS/compositor drivers.";

fn negotiate_protocol_version(params: Option<&Value>) -> &'static str {
    match params
        .and_then(|p| p.get("protocolVersion"))
        .and_then(|v| v.as_str())
    {
        Some("2025-03-26") => "2025-03-26",
        Some("2024-11-05") | None => "2024-11-05",
        Some(v) if v.starts_with("2025-") || v.starts_with("2026-") => "2025-03-26",
        Some(_) => "2024-11-05",
    }
}

pub fn handle_jsonrpc_request(engine: &mut SubpixelEngine, req: &Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = req.get("params");

    // Notifications (no `id` or explicit `id: null` with notification method) receive no response per JSON-RPC 2.0
    if id.is_none()
        || id.as_ref().is_some_and(Value::is_null) && method.starts_with("notifications/")
    {
        return None;
    }

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": negotiate_protocol_version(params),
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "subscribe": false, "listChanged": false },
                "prompts": { "listChanged": false },
                "logging": {}
            },
            "serverInfo": {
                "name": "subpixel-mcp",
                "version": env!("CARGO_PKG_VERSION")
            },
            "instructions": SERVER_INSTRUCTIONS
        })),
        "ping" => Ok(json!({})),
        "logging/setLevel" => Ok(json!({})),
        "prompts/list" => Ok(json!({ "prompts": [] })),
        "resources/templates/list" => Ok(json!({ "resourceTemplates": [] })),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => dispatch_tool_call(engine, params),
        "resources/list" => Ok(json!({ "resources": resource_definitions() })),
        "resources/read" => dispatch_resource_read(engine, params),
        other => Err((-32601, format!("Method not found: {other}"))),
    };

    Some(match result {
        Ok(res) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": res,
        }),
        Err((code, msg)) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": msg },
        }),
    })
}

fn dispatch_tool_call(
    engine: &mut SubpixelEngine,
    params: Option<&Value>,
) -> Result<Value, (i32, String)> {
    let p = params.ok_or((-32602, "Missing params".to_string()))?;
    let name = p
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or((-32602, "Missing tool `name`".to_string()))?;
    let args = p.get("arguments").cloned().unwrap_or_else(|| json!({}));

    let outcome = match name {
        "screen_capabilities" => engine.tool_screen_capabilities(),
        "screen_observe" => engine.tool_screen_observe(&args),
        "screen_get_delta" => engine.tool_screen_get_delta(&args),
        "screen_query" => engine.tool_screen_query(&args),
        "screen_inspect_patch" => engine.tool_screen_inspect_patch(&args),
        "action_predict" => engine.tool_action_predict(&args),
        "input_pointer" => engine.tool_input_pointer(&args),
        "input_keyboard" => engine.tool_input_keyboard(&args),
        "screen_wait_change" => engine.tool_screen_wait_change(&args),
        unknown => return Err((-32602, format!("Unknown tool: {unknown}"))),
    };

    match outcome {
        Ok(val) => Ok(json!({
            "content": [{
                "type": "text",
                "text": serde_json::to_string(&val).unwrap_or_else(|_| "{}".to_string())
            }],
            "structuredContent": val,
            "isError": false
        })),
        Err(err_msg) => Ok(json!({
            "content": [{ "type": "text", "text": err_msg }],
            "isError": true
        })),
    }
}

fn dispatch_resource_read(
    engine: &mut SubpixelEngine,
    params: Option<&Value>,
) -> Result<Value, (i32, String)> {
    let uri = params
        .and_then(|p| p.get("uri"))
        .and_then(|u| u.as_str())
        .ok_or((-32602, "Missing resource `uri`".to_string()))?;

    let payload = match uri {
        "subpixel://scene/current" => engine.current_scene_json(),
        "subpixel://windows/tree" => engine.windows_tree_json(),
        "subpixel://telemetry/capabilities" => engine.capability_manifest_json(),
        "subpixel://telemetry/metrics" => engine.metrics_json(),
        _ => return Err((-32602, format!("Unknown resource URI: {uri}"))),
    };

    Ok(json!({
        "contents": [{
            "uri": uri,
            "mimeType": "application/json",
            "text": serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
        }]
    }))
}

pub fn resource_definitions() -> Value {
    json!([
        {
            "uri": "subpixel://scene/current",
            "name": "Current Unified Screen Scene Graph (USSG)",
            "description": "Latest hybrid byte + window + accessibility scene graph snapshot.",
            "mimeType": "application/json"
        },
        {
            "uri": "subpixel://windows/tree",
            "name": "Active Window & Overlay Hierarchy",
            "description": "Discovered windows, overlays, focus state, and geometry.",
            "mimeType": "application/json"
        },
        {
            "uri": "subpixel://telemetry/capabilities",
            "name": "Runtime CapabilityManifest & Probe Report",
            "description": "Active PAL backend drivers and zero-config probe results.",
            "mimeType": "application/json"
        },
        {
            "uri": "subpixel://telemetry/metrics",
            "name": "Capture, Grounding, and Verification Metrics",
            "description": "Real-time latency, dirty tile counts, kill-switch status, and transitions logged.",
            "mimeType": "application/json"
        }
    ])
}

pub fn tool_definitions() -> Value {
    let ro = json!({
        "readOnlyHint": true,
        "destructiveHint": false,
        "idempotentHint": true,
        "openWorldHint": false
    });
    let rw = json!({
        "readOnlyHint": false,
        "destructiveHint": true,
        "idempotentHint": false,
        "openWorldHint": true
    });

    json!([
        {
            "name": "screen_capabilities",
            "description": "Inspect active PAL backends (FrameSource, WindowTreeSource, SemanticTreeSource, InputSink), CapabilityLevel, logical output bounds, and runtime telemetry metrics.",
            "annotations": ro,
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "screen_observe",
            "description": "Observe current screen via zero-screenshot hybrid USSG (compositor tree + accessibility + byte-segmented regions).",
            "annotations": ro,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scope": { "type": "string", "enum": ["focused", "all"], "default": "focused" },
                    "include_byte_boxes": { "type": "boolean", "default": true },
                    "max_nodes": { "type": "integer", "default": 48 }
                }
            }
        },
        {
            "name": "screen_get_delta",
            "description": "Get incremental dirty 16x16 tiles and USSG diff since the previous observation.",
            "annotations": ro,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "wait_ms": { "type": "integer", "default": 0 }
                }
            }
        },
        {
            "name": "screen_query",
            "description": "Query USSG nodes by role or text substring without taking screenshots.",
            "annotations": ro,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "role": { "type": "string" },
                    "text_contains": { "type": "string" }
                }
            }
        },
        {
            "name": "screen_inspect_patch",
            "description": "Inspect raw byte luminance, edge density, and dominant RGB inside a specific rectangle [x,y,w,h].",
            "annotations": ro,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "rect": { "type": "array", "items": { "type": "integer" }, "minItems": 4, "maxItems": 4 }
                },
                "required": ["rect"]
            }
        },
        {
            "name": "action_predict",
            "description": "Score and rank candidate UI actions using UI-JEPA latent state-gain prediction before execution.",
            "annotations": ro,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "candidate_actions": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "action_id": { "type": "string" },
                                "kind": { "type": "string" },
                                "x": { "type": "integer" },
                                "y": { "type": "integer" },
                                "target_uid": { "type": "string" }
                            },
                            "required": ["action_id", "kind", "x", "y"]
                        }
                    }
                },
                "required": ["candidate_actions"]
            }
        },
        {
            "name": "input_pointer",
            "description": "Execute deterministic pointer action with guardrails and closed-loop byte-delta/JEPA verification.",
            "annotations": rw,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["move", "click", "double_click", "scroll"], "default": "click" },
                    "x": { "type": "integer" },
                    "y": { "type": "integer" },
                    "button": { "type": "string", "enum": ["left", "right", "middle"], "default": "left" },
                    "dx": { "type": "integer" },
                    "dy": { "type": "integer" },
                    "verify": { "type": "boolean", "default": true }
                },
                "required": ["x", "y"]
            }
        },
        {
            "name": "input_keyboard",
            "description": "Execute deterministic keyboard typing, key press, or key combo with closed-loop verification.",
            "annotations": rw,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["type", "key", "combo"], "default": "type" },
                    "text": { "type": "string" },
                    "key": { "type": "string" },
                    "keys": { "type": "array", "items": { "type": "string" } },
                    "verify": { "type": "boolean", "default": true }
                }
            }
        },
        {
            "name": "screen_wait_change",
            "description": "Wait asynchronously until raw bytes in an optional region [x,y,w,h] actually change.",
            "annotations": ro,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "region": { "type": "array", "items": { "type": "integer" }, "minItems": 4, "maxItems": 4 },
                    "timeout_ms": { "type": "integer", "default": 1500 },
                    "min_changed_tiles": { "type": "integer", "default": 1 }
                }
            }
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiates_mcp_protocol_versions_cleanly() {
        assert_eq!(negotiate_protocol_version(None), "2024-11-05");
        assert_eq!(
            negotiate_protocol_version(Some(&json!({"protocolVersion": "2025-03-26"}))),
            "2025-03-26"
        );
        assert_eq!(
            negotiate_protocol_version(Some(&json!({"protocolVersion": "2024-11-05"}))),
            "2024-11-05"
        );
        assert_eq!(
            negotiate_protocol_version(Some(&json!({"protocolVersion": "2025-06-18"}))),
            "2025-03-26"
        );
    }

    #[test]
    fn exposes_all_9_tools_with_annotations_and_resources() {
        let tools = tool_definitions();
        let arr = tools.as_array().expect("tools array");
        assert_eq!(arr.len(), 9);
        assert!(arr.iter().any(|t| t["name"] == "screen_capabilities"));
        for tool in arr {
            assert!(
                tool.get("annotations").is_some(),
                "missing annotations on {tool}"
            );
            assert!(
                tool.get("inputSchema").is_some(),
                "missing inputSchema on {tool}"
            );
        }

        let res = resource_definitions();
        assert_eq!(res.as_array().expect("resources array").len(), 4);
    }
}
