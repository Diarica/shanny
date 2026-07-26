// Minimal JSON-RPC 2.0 MCP Server over stdio
// Implements tools/list and tools/call for Shanny

use std::io::{self, BufRead, Write};
use serde::{Deserialize, Serialize};
use serde_json::Value;

// ─── JSON-RPC Types ──────────────────────────────────────────────

#[derive(Deserialize)]
struct JsonRpcRequest {
    jsonrpc: String,
    id: Value,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Serialize)]
struct JsonRpcResponse {
    jsonrpc: String,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
}

#[derive(Serialize)]
struct JsonRpcError {
    code: i32,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Value>,
}

#[derive(Serialize)]
struct ToolDescription {
    name: String,
    description: String,
    input_schema: Value,
}

#[derive(Serialize)]
struct CallToolResult {
    content: Vec<ContentItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_error: Option<bool>,
}

#[derive(Serialize)]
struct ContentItem {
    #[serde(rename = "type")]
    content_type: String,
    text: String,
}

// ─── MCP Server ──────────────────────────────────────────────────

fn respond(id: Value, result: Option<Value>, error: Option<JsonRpcError>) {
    let resp = JsonRpcResponse {
        jsonrpc: "2.0".to_string(),
        id,
        result,
        error,
    };
    let line = serde_json::to_string(&resp).unwrap();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    writeln!(out, "{line}").ok();
    out.flush().ok();
}

fn handle_tools_list() -> Value {
    let tools = vec![
        ToolDescription {
            name: "capture_session".into(),
            description: "Launch an executable and capture N frames with RenderDoc".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "exe": {"type": "string", "description": "Path to executable"},
                    "args": {"type": "array", "items": {"type": "string"}, "description": "CLI arguments"},
                    "frames": {"type": "integer", "description": "Number of frames to capture"},
                },
                "required": ["exe"]
            }),
        },
        ToolDescription {
            name: "read_capture".into(),
            description: "Get full capture descriptor from an .rdc file".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "rdc_path": {"type": "string", "description": "Path to .rdc file"},
                },
                "required": ["rdc_path"]
            }),
        },
        ToolDescription {
            name: "read_resource".into(),
            description: "Read specific data from a capture using a selector".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "rdc_path": {"type": "string"},
                    "selector": {"type": "string", "description": "e.g. pipeline@345, shader@345.vs, texture@RID:0:0, buffer@RID:0:1024, mesh@345, pixel@345:x100:y200"},
                },
                "required": ["rdc_path", "selector"]
            }),
        },
        ToolDescription {
            name: "diff_captures".into(),
            description: "Compare two .rdc captures".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "golden": {"type": "string", "description": "Reference .rdc"},
                    "suspect": {"type": "string", "description": "Suspect .rdc"},
                },
                "required": ["golden", "suspect"]
            }),
        },
        ToolDescription {
            name: "get_resources".into(),
            description: "List textures and buffers in a capture".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "rdc_path": {"type": "string", "description": "Path to .rdc file"},
                },
                "required": ["rdc_path"]
            }),
        },
        ToolDescription {
            name: "get_events".into(),
            description: "List events (draws/dispatches/markers) with filtering".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "rdc_path": {"type": "string"},
                    "filter": {"type": "string", "description": "all|draw|dispatch|drawonly|marker|pass"},
                    "max": {"type": "integer", "description": "Max events to return"},
                },
                "required": ["rdc_path"]
            }),
        },
        ToolDescription {
            name: "get_timeline".into(),
            description: "Get frame structure timeline (passes with draw counts)".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "rdc_path": {"type": "string"},
                },
                "required": ["rdc_path"]
            }),
        },
        ToolDescription {
            name: "get_counters".into(),
            description: "List available GPU performance counters".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "rdc_path": {"type": "string"},
                },
                "required": ["rdc_path"]
            }),
        },
        ToolDescription {
            name: "get_structured".into(),
            description: "Browse structured chunk data from capture".into(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "rdc_path": {"type": "string"},
                    "chunk_index": {"type": "integer", "description": "Chunk index to drill into (omit for list)"},
                },
                "required": ["rdc_path"]
            }),
        },
    ];

    serde_json::json!({
        "tools": tools
    })
}

fn handle_tool_call(name: &str, args: &Value) -> CallToolResult {
    match name {
        "capture_session" => {
            let exe = args["exe"].as_str().unwrap_or("");
            let frames = args["frames"].as_u64().unwrap_or(5);
            let cli_args: Vec<String> = args["args"].as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            if exe.is_empty() {
                return CallToolResult {
                    content: vec![ContentItem { content_type: "text".into(), text: "Error: exe is required".into() }],
                    is_error: Some(true),
                };
            }

            // Normalize path: convert / to \ on Windows
            let exe_path = std::path::PathBuf::from(exe.replace('/', "\\"));
            let working_dir = exe_path.parent().map(|p| p.to_path_buf()).unwrap_or_default();

            // Find renderdoccmd in common locations
            let rcmd = ["renderdoccmd.exe", "renderdoccmd"]
                .iter()
                .map(|name| std::path::PathBuf::from(name))
                .chain(
                    ["C:\\Program Files\\RenderDoc\\renderdoccmd.exe",
                     "C:\\Program Files (x86)\\RenderDoc\\renderdoccmd.exe"].iter().map(|p| std::path::PathBuf::from(p))
                )
                .chain(
                    std::env::current_exe().ok()
                        .and_then(|p| p.parent().map(|p| p.join("renderdoccmd.exe")))
                )
                .find(|p| p.exists());

            let renderdoccmd = match rcmd {
                Some(p) => p,
                None => return CallToolResult {
                    content: vec![ContentItem { content_type: "text".into(), text: "Error: renderdoccmd not found. Install RenderDoc or add to PATH.".into() }],
                    is_error: Some(true),
                },
            };

            let output_dir = format!("shanny_capture_{}", std::process::id());
            std::fs::create_dir_all(&output_dir).ok();

            let capture_file = format!("{output_dir}/capture");
            let mut cmd = std::process::Command::new(&renderdoccmd);
            cmd.arg("capture");
            cmd.arg("-c").arg(&capture_file);
            cmd.arg("--wait-for-exit");
            cmd.arg(&exe_path);
            if !cli_args.is_empty() {
                cmd.args(&cli_args);
            }
            if working_dir.exists() {
                cmd.current_dir(&working_dir);
            }

            match cmd.spawn() {
                Ok(mut child) => {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    // Send F12 to trigger capture
                    for _ in 0..frames {
                        let _ = std::process::Command::new("powershell")
                            .args(["-Command", &format!(
                                "Add-Type -AssemblyName System.Windows.Forms; \
                                 [System.Windows.Forms.SendKeys]::SendWait('{{F12}}')"
                            )])
                            .spawn();
                        std::thread::sleep(std::time::Duration::from_secs(1));
                    }
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    let _ = child.kill();
                    let _ = child.wait();

                    // Collect captures and their descriptors
                    let mut captures = Vec::new();
                    if let Ok(entries) = std::fs::read_dir(&output_dir) {
                        for entry in entries.flatten() {
                            let path = entry.path();
                            if path.extension().map_or(false, |ext| ext == "rdc") {
                                let desc = shanny_rdc::helper::get_info(&path.to_string_lossy())
                                    .ok()
                                    .and_then(|d| serde_json::to_value(d).ok());
                                captures.push(serde_json::json!({
                                    "path": path.to_string_lossy(),
                                    "size": entry.metadata().map(|m| m.len()).unwrap_or(0),
                                    "descriptor": desc,
                                }));
                            }
                        }
                    }

                    if captures.is_empty() {
                        CallToolResult {
                            content: vec![ContentItem {
                                content_type: "text".into(),
                                text: "Warning: No .rdc files captured. Make sure RenderDoc is installed and the target window had focus.".into(),
                            }],
                            is_error: Some(true),
                        }
                    } else {
                        CallToolResult {
                            content: vec![ContentItem {
                                content_type: "text".into(),
                                text: serde_json::to_string_pretty(&serde_json::json!({
                                    "frames": captures,
                                    "count": captures.len(),
                                    "output_dir": output_dir,
                                })).unwrap_or_default(),
                            }],
                            is_error: None,
                        }
                    }
                }
                Err(e) => CallToolResult {
                    content: vec![ContentItem {
                        content_type: "text".into(),
                        text: format!("Error launching renderdoccmd: {e}. Make sure RenderDoc is installed."),
                    }],
                    is_error: Some(true),
                }
            }
        }
        "read_capture" => {
            let path = args["rdc_path"].as_str().unwrap_or("");
            match shanny_rdc::helper::get_info(path) {
                Ok(d) => {
                    let json = serde_json::to_string_pretty(&d).unwrap_or_default();
                    CallToolResult {
                        content: vec![ContentItem { content_type: "text".into(), text: json }],
                        is_error: None,
                    }
                }
                Err(e) => CallToolResult {
                    content: vec![ContentItem { content_type: "text".into(), text: format!("Error: {e}") }],
                    is_error: Some(true),
                }
            }
        }
        "read_resource" => {
            let path = args["rdc_path"].as_str().unwrap_or("");
            let selector = args["selector"].as_str().unwrap_or("");
            let data = match shanny_rdc::helper::get_info(path) {
                Ok(_) => call_helper_command(path, selector),
                Err(e) => format!("Error opening capture: {e}"),
            };
            let is_err = data.starts_with("Error");
            CallToolResult {
                content: vec![ContentItem { content_type: "text".into(), text: data }],
                is_error: if is_err { Some(true) } else { None },
            }
        }
        "get_resources" => {
            let path = args["rdc_path"].as_str().unwrap_or("");
            match shanny_rdc::helper::get_info(path) {
                Ok(d) => {
                    let res = serde_json::json!({
                        "textures": d.resources.textures,
                        "buffers": d.resources.buffers,
                    });
                    CallToolResult {
                        content: vec![ContentItem { content_type: "text".into(), text: serde_json::to_string_pretty(&res).unwrap_or_default() }],
                        is_error: None,
                    }
                }
                Err(e) => CallToolResult {
                    content: vec![ContentItem { content_type: "text".into(), text: format!("Error: {e}") }],
                    is_error: Some(true),
                }
            }
        }
        "get_events" => {
            let path = args["rdc_path"].as_str().unwrap_or("");
            let filter = args["filter"].as_str().unwrap_or("all");
            let max = args["max"].as_u64().unwrap_or(100) as usize;
            match shanny_rdc::helper::get_info(path) {
                Ok(d) => {
                    let events: Vec<_> = d.actions.into_iter()
                        .filter(|a| {
                            filter == "all"
                                || (filter == "draw" && matches!(a.action_type, shanny_core::types::ActionType::Draw | shanny_core::types::ActionType::DrawIndexed | shanny_core::types::ActionType::Dispatch | shanny_core::types::ActionType::DispatchMesh))
                                || (filter == "drawonly" && matches!(a.action_type, shanny_core::types::ActionType::Draw | shanny_core::types::ActionType::DrawIndexed))
                                || (filter == "dispatch" && matches!(a.action_type, shanny_core::types::ActionType::Dispatch | shanny_core::types::ActionType::DispatchMesh))
                                || (filter == "marker" && matches!(a.action_type, shanny_core::types::ActionType::PushMarker | shanny_core::types::ActionType::PopMarker | shanny_core::types::ActionType::SetMarker))
                                || (filter == "pass" && matches!(a.action_type, shanny_core::types::ActionType::BeginPass | shanny_core::types::ActionType::EndPass))
                        })
                        .take(max)
                        .collect();
                    let result = serde_json::json!({"total": d.capture_info.total_events, "filtered": events.len(), "events": events});
                    CallToolResult {
                        content: vec![ContentItem { content_type: "text".into(), text: serde_json::to_string_pretty(&result).unwrap_or_default() }],
                        is_error: None,
                    }
                }
                Err(e) => CallToolResult {
                    content: vec![ContentItem { content_type: "text".into(), text: format!("Error: {e}") }],
                    is_error: Some(true),
                }
            }
        }
        "get_timeline" => {
            let path = args["rdc_path"].as_str().unwrap_or("");
            match shanny_rdc::helper::get_info(path) {
                Ok(d) => {
                    use std::collections::HashMap;
                    let mut pass_map: HashMap<String, Vec<&shanny_core::types::ActionInfo>> = HashMap::new();
                    let mut current_pass = String::from("root");
                    for action in &d.actions {
                        if action.action_type == shanny_core::types::ActionType::PushMarker {
                            current_pass = action.name.clone();
                        }
                        if action.action_type == shanny_core::types::ActionType::PopMarker || action.action_type == shanny_core::types::ActionType::EndPass {
                            current_pass = String::from("root");
                        }
                        pass_map.entry(current_pass.clone()).or_default().push(action);
                    }
                    let timeline: Vec<_> = pass_map.into_iter()
                        .filter(|(name, _)| name != "root")
                        .map(|(name, actions)| {
                            let draws = actions.iter().filter(|a| matches!(a.action_type,
                                shanny_core::types::ActionType::Draw |
                                shanny_core::types::ActionType::DrawIndexed |
                                shanny_core::types::ActionType::Dispatch |
                                shanny_core::types::ActionType::DispatchMesh
                            )).count();
                            serde_json::json!({"name": name, "draws": draws})
                        })
                        .collect();
                    let result = serde_json::json!({"passes": timeline, "total_events": d.capture_info.total_events, "total_draws": d.capture_info.total_draws});
                    CallToolResult {
                        content: vec![ContentItem { content_type: "text".into(), text: serde_json::to_string_pretty(&result).unwrap_or_default() }],
                        is_error: None,
                    }
                }
                Err(e) => CallToolResult {
                    content: vec![ContentItem { content_type: "text".into(), text: format!("Error: {e}") }],
                    is_error: Some(true),
                }
            }
        }
        "get_counters" => {
            let path = args["rdc_path"].as_str().unwrap_or("");
            let output = std::process::Command::new("shanny-helper")
                .args([path, "counters"]).output();
            match output {
                Ok(out) => {
                    let raw = String::from_utf8_lossy(&out.stdout).to_string();
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        let text = val.get("data")
                            .map(|d| serde_json::to_string_pretty(d).unwrap_or(raw.clone()))
                            .unwrap_or(raw);
                        CallToolResult { content: vec![ContentItem { content_type: "text".into(), text }], is_error: None }
                    } else {
                        CallToolResult { content: vec![ContentItem { content_type: "text".into(), text: raw }], is_error: Some(true) }
                    }
                }
                Err(e) => CallToolResult { content: vec![ContentItem { content_type: "text".into(), text: format!("Error: {e}") }], is_error: Some(true) },
            }
        }
        "get_structured" => {
            let path = args["rdc_path"].as_str().unwrap_or("");
            let cmd = match args["chunk_index"].as_u64() {
                Some(idx) => format!("structured {idx}"),
                None => "structured".to_string(),
            };
            let output = std::process::Command::new("shanny-helper")
                .args([path, &cmd]).output();
            match output {
                Ok(out) => {
                    let raw = String::from_utf8_lossy(&out.stdout).to_string();
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        let text = val.get("data")
                            .map(|d| serde_json::to_string_pretty(d).unwrap_or(raw.clone()))
                            .unwrap_or(raw);
                        CallToolResult { content: vec![ContentItem { content_type: "text".into(), text }], is_error: None }
                    } else {
                        CallToolResult { content: vec![ContentItem { content_type: "text".into(), text: raw }], is_error: Some(true) }
                    }
                }
                Err(e) => CallToolResult { content: vec![ContentItem { content_type: "text".into(), text: format!("Error: {e}") }], is_error: Some(true) },
            }
        }
        "diff_captures" => {
            let g = args["golden"].as_str().unwrap_or("");
            let s = args["suspect"].as_str().unwrap_or("");
            match shanny_rdc::helper::diff_captures(g, s) {
                Ok(d) => {
                    let json = serde_json::to_string_pretty(&d).unwrap_or_default();
                    CallToolResult {
                        content: vec![ContentItem { content_type: "text".into(), text: json }],
                        is_error: None,
                    }
                }
                Err(e) => CallToolResult {
                    content: vec![ContentItem { content_type: "text".into(), text: format!("Error: {e}") }],
                    is_error: Some(true),
                }
            }
        }
        _ => CallToolResult {
            content: vec![ContentItem { content_type: "text".into(), text: format!("Unknown tool: {name}") }],
            is_error: Some(true),
        },
    }
}

fn helper_raw_cmd(rdc_path: &str, cmd: &str) -> String {
    let output = std::process::Command::new("shanny-helper")
        .args([rdc_path, &cmd.replace(':', " ").replace('x', "").replace('v', "")])
        .output();
    match output {
        Ok(out) => {
            let raw = String::from_utf8_lossy(&out.stdout).to_string();
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(data) = val.get("data") {
                    return serde_json::to_string_pretty(data).unwrap_or(raw);
                }
            }
            raw
        }
        Err(e) => format!("Error: {e}"),
    }
}

fn parse_buffer_selector(rest: &str) -> Result<(String, u64, u64), String> {
    let parts: Vec<&str> = rest.splitn(3, ':').collect();
    if parts.is_empty() || parts[0].is_empty() {
        return Err("missing resource id".into());
    }
    let rid = parts[0].to_string();
    let offset: u64 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let size: u64 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(4096);
    Ok((rid, offset, size))
}

fn call_helper_command(rdc_path: &str, selector: &str) -> String {
    if selector.starts_with("pipeline@") {
        let eid: u32 = match selector["pipeline@".len()..].parse() {
            Ok(n) => n,
            Err(_) => return "Error: invalid event id".into(),
        };
        match shanny_rdc::helper::get_pipeline(rdc_path, eid) {
            Ok(d) => serde_json::to_string_pretty(&d).unwrap_or_default(),
            Err(e) => format!("Error: {e}"),
        }
    } else if selector.starts_with("shader@") {
        let rest = &selector["shader@".len()..];
        let parts: Vec<&str> = rest.splitn(2, '.').collect();
        if parts.len() != 2 { return "Error: shader@<eid>.<stage>".into(); }
        let eid: u32 = parts[0].parse().unwrap_or(0);
        match shanny_rdc::helper::get_shader(rdc_path, eid, parts[1]) {
            Ok(d) => serde_json::to_string_pretty(&d).unwrap_or_default(),
            Err(e) => format!("Error: {e}"),
        }
    } else if selector.starts_with("texture@") {
        let rest = &selector["texture@".len()..];
        let parts: Vec<&str> = rest.splitn(3, ':').collect();
        let rid = parts[0];
        let mip = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        let layer = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
        match shanny_rdc::helper::export_texture(rdc_path, rid, mip, layer, None) {
            Ok(d) => serde_json::to_string_pretty(&d).unwrap_or_default(),
            Err(e) => format!("Error: {e}"),
        }
    } else if selector.starts_with("buffer@") {
        match parse_buffer_selector(&selector["buffer@".len()..]) {
            Ok((rid, offset, size)) => {
                match shanny_rdc::helper::get_buffer_data(rdc_path, &rid, offset, size) {
                    Ok(d) => serde_json::to_string_pretty(&d).unwrap_or_default(),
                    Err(e) => format!("Error: {e}"),
                }
            }
            Err(e) => format!("Error: {e}"),
        }
    } else if selector.starts_with("mesh@") {
        let eid: u32 = selector["mesh@".len()..].parse().unwrap_or(0);
        match shanny_rdc::helper::get_mesh(rdc_path, eid, None) {
            Ok(d) => serde_json::to_string_pretty(&d).unwrap_or_default(),
            Err(e) => format!("Error: {e}"),
        }
    } else if selector.starts_with("cb@") {
        let rest = &selector["cb@".len()..];
        let parts: Vec<&str> = rest.splitn(2, '.').collect();
        if parts.len() != 2 { return "Error: cb@<eid>.<stage>".into(); }
        let eid: u32 = parts[0].parse().unwrap_or(0);
        let output = std::process::Command::new("shanny-helper")
            .args([rdc_path, "cb", &eid.to_string(), parts[1]])
            .output();
        match output {
            Ok(out) => {
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                // Extract data from {"ok":true,"data":{...}}
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let Some(data) = val.get("data") {
                        return serde_json::to_string_pretty(data).unwrap_or(raw);
                    }
                }
                raw
            }
            Err(e) => format!("Error: {e}"),
        }
    } else if selector.starts_with("pickpixel@") {
        helper_raw_cmd(rdc_path, &format!("pickpixel {}", &selector["pickpixel@".len()..]))
    } else if selector.starts_with("rt@") {
        helper_raw_cmd(rdc_path, &format!("rt {}", &selector["rt@".len()..]))
    } else if selector.starts_with("debugpixel@") {
        helper_raw_cmd(rdc_path, &format!("debugpixel {}", &selector["debugpixel@".len()..]))
    } else if selector.starts_with("debugvertex@") {
        helper_raw_cmd(rdc_path, &format!("debugvertex {}", &selector["debugvertex@".len()..]))
    } else if selector.starts_with("obj@") {
        helper_raw_cmd(rdc_path, &format!("mesh {} mesh_{}.obj", &selector["obj@".len()..], &selector["obj@".len()..]))
    } else if selector.starts_with("pixel@") {
        let rest = &selector["pixel@".len()..];
        let parts: Vec<&str> = rest.split(':').collect();
        if parts.len() < 3 { return "Error: pixel@<eventId>:x<X>:y<Y>".into(); }
        let event_id: u32 = parts[0].parse().unwrap_or(0);
        let x = parts[1].strip_prefix('x').and_then(|s| s.parse().ok()).unwrap_or(0);
        let y = parts[2].strip_prefix('y').and_then(|s| s.parse().ok()).unwrap_or(0);
        match shanny_rdc::helper::get_pixel_history(rdc_path, event_id, x, y) {
            Ok(d) => serde_json::to_string_pretty(&d).unwrap_or_default(),
            Err(e) => format!("Error: {e}"),
        }
    } else {
        format!("Error: unknown selector: {selector}")
    }
}

// ─── Main Loop ───────────────────────────────────────────────────

fn main() {
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.trim().is_empty() { continue; }

        let req: JsonRpcRequest = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                respond(Value::Null, None, Some(JsonRpcError {
                    code: -32700, message: format!("Parse error: {e}"), data: None,
                }));
                continue;
            }
        };

        match req.method.as_str() {
            "initialize" => {
                respond(req.id, Some(serde_json::json!({
                    "protocolVersion": "2024-11-05",
                    "serverInfo": {"name": "shanny-mcp", "version": "0.1.0"},
                    "capabilities": {"tools": {}}
                })), None);
            }
            "tools/list" => {
                respond(req.id, Some(handle_tools_list()), None);
            }
            "tools/call" => {
                let name = req.params["name"].as_str().unwrap_or("");
                let args = &req.params["arguments"];
                let result = handle_tool_call(name, args);
                respond(req.id, Some(serde_json::to_value(result).unwrap_or_default()), None);
            }
            "notifications/initialized" => {
                // No response needed
            }
            _ => {
                respond(req.id, None, Some(JsonRpcError {
                    code: -32601, message: format!("Method not found: {}", req.method), data: None,
                }));
            }
        }
    }
}
