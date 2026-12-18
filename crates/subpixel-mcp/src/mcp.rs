use crate::engine::SubpixelEngine;
use serde_json::{Value, json};

pub fn handle_jsonrpc_request(engine: &mut SubpixelEngine, req: &Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = req.get("params");

    // Notifications (no `id`) receive no response per JSON-RPC 2.0
    if id.is_none() {
        return None;
    }

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "subscribe": false, "listChanged": false }
            },
            "serverInfo": {
                "name": "subpixel-mcp",
                "version": env!("CARGO_PKG_VERSION")
            }
        })),
        "ping" => Ok(json!({})),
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

fn resource_definitions() -> Value {
    json!([
        {
            "uri": "subpixel://scene/current",
            "name": "Current Unified Screen Scene Graph (USSG)",
            "mimeType": "application/json"
        },
        {
            "uri": "subpixel://windows/tree",
            "name": "Active Window & Overlay Hierarchy",
            "mimeType": "application/json"
        },
        {
            "uri": "subpixel://telemetry/capabilities",
            "name": "Runtime CapabilityManifest & Probe Report",
            "mimeType": "application/json"
        },
        {
            "uri": "subpixel://telemetry/metrics",
            "name": "Capture, Grounding, and Verification Metrics",
            "mimeType": "application/json"
        }
    ])
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "screen_observe",
            "description": "Observe current screen via zero-screenshot hybrid USSG (compositor tree + accessibility + byte-segmented regions).",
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
