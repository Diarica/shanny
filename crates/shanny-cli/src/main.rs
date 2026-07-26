mod args;

use clap::Parser;
use args::{Cli, Commands};

fn main() {
    let cli = Cli::parse();

    match &cli.command {
        Commands::Info { rdc_path, output, frame } => {
            if *frame > 0 {
                eprintln!("Note: frame selection not yet supported by RenderDoc Replay API, using default frame");
            }
            cmd_info(rdc_path, output);
        }
        Commands::Resources { rdc_path, output } => {
            cmd_resources(rdc_path, output);
        }
        Commands::Read {
            rdc_path,
            selector,
            output,
        } => {
            cmd_read(rdc_path, selector, output);
        }
        Commands::Diff {
            golden,
            suspect,
            output,
        } => {
            cmd_diff(golden, suspect, output);
        }
        Commands::Events { rdc_path, filter, max, output } => {
            cmd_events(rdc_path, filter, *max, output);
        }
        Commands::Timeline { rdc_path, output } => {
            cmd_timeline(rdc_path, output);
        }
        Commands::Counters { rdc_path, output } => {
            cmd_helper_raw(rdc_path, "counters", output);
        }
        Commands::Structured { rdc_path, chunk_index, output } => {
            if let Some(idx) = chunk_index {
                cmd_helper_raw(rdc_path, &format!("structured {idx}"), output);
            } else {
                cmd_helper_raw(rdc_path, "structured", output);
            }
        }
        Commands::Check { rdc_path } => {
            cmd_check(rdc_path.as_deref());
        }
        Commands::Capture {
            exe,
            frames,
            output_dir,
            args,
        } => {
            cmd_capture(exe, args, *frames, output_dir);
        }
    }
}

fn write_output(data: &str, output: &Option<String>) {
    match output {
        Some(path) => {
            std::fs::write(path, data).unwrap_or_else(|e| {
                eprintln!("Error writing to {path}: {e}");
                std::process::exit(1);
            });
            eprintln!("Output written to {path}");
        }
        None => {
            println!("{data}");
        }
    }
}

fn cmd_info(rdc_path: &str, output: &Option<String>) {
    match shanny_rdc::helper::get_info(rdc_path) {
        Ok(descriptor) => {
            let json = serde_json::to_string_pretty(&descriptor).unwrap_or_else(|e| {
                eprintln!("Error serializing: {e}");
                std::process::exit(1);
            });
            write_output(&json, output);
        }
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_resources(rdc_path: &str, output: &Option<String>) {
    match shanny_rdc::helper::get_info(rdc_path) {
        Ok(descriptor) => {
            let res = serde_json::json!({
                "textures": descriptor.resources.textures.iter().map(|t| serde_json::json!({
                    "resource_id": t.resource_id,
                    "format": t.format,
                    "dimensions": t.dimensions,
                    "mips": t.mips,
                    "layers": t.layers,
                    "samples": t.samples,
                    "size_bytes": t.size_bytes,
                    "category": t.category,
                })).collect::<Vec<_>>(),
                "buffers": descriptor.resources.buffers.iter().map(|b| serde_json::json!({
                    "resource_id": b.resource_id,
                    "size": b.size,
                    "stride": b.stride,
                    "category": b.category,
                })).collect::<Vec<_>>(),
            });
            write_output(&serde_json::to_string_pretty(&res).unwrap_or_default(), output);
        }
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_events(rdc_path: &str, filter: &str, max: u32, output: &Option<String>) {
    match shanny_rdc::helper::get_info(rdc_path) {
        Ok(descriptor) => {
            let events: Vec<_> = descriptor.actions.into_iter()
                .filter(|a| {
                    filter == "all"
                        || (filter == "all")
                        || (filter == "draw" && (format!("{:?}", a.action_type) == "Draw" || format!("{:?}", a.action_type) == "DrawIndexed" || format!("{:?}", a.action_type) == "Dispatch" || format!("{:?}", a.action_type) == "DispatchMesh"))
                        || (filter == "dispatch" && (format!("{:?}", a.action_type) == "Dispatch" || format!("{:?}", a.action_type) == "DispatchMesh"))
                        || (filter == "drawonly" && (format!("{:?}", a.action_type) == "Draw" || format!("{:?}", a.action_type) == "DrawIndexed"))
                        || (filter == "marker" && (format!("{:?}", a.action_type) == "PushMarker" || format!("{:?}", a.action_type) == "PopMarker" || format!("{:?}", a.action_type) == "SetMarker"))
                        || (filter == "pass" && (format!("{:?}", a.action_type) == "BeginPass" || format!("{:?}", a.action_type) == "EndPass"))
                })
                .take(max as usize)
                .collect();
            write_output(&serde_json::to_string_pretty(&serde_json::json!({
                "total": descriptor.capture_info.total_events,
                "filtered": events.len(),
                "events": events,
            })).unwrap_or_default(), output);
        }
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_timeline(rdc_path: &str, output: &Option<String>) {
    match shanny_rdc::helper::get_info(rdc_path) {
        Ok(descriptor) => {
            use std::collections::HashMap;
            let mut pass_map: HashMap<String, Vec<&shanny_core::types::ActionInfo>> = HashMap::new();
            let mut current_pass = String::from("root");
            for action in &descriptor.actions {
                if action.action_type == shanny_core::types::ActionType::PushMarker {
                    current_pass = action.name.clone();
                }
                if action.action_type == shanny_core::types::ActionType::PopMarker
                    || action.action_type == shanny_core::types::ActionType::EndPass
                {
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
                    let first = actions.first().map(|a| a.event_id).unwrap_or(0);
                    let last = actions.last().map(|a| a.event_id).unwrap_or(0);
                    serde_json::json!({"name": name, "event_first": first, "event_last": last, "draws": draws})
                })
                .collect();
            write_output(&serde_json::to_string_pretty(&serde_json::json!({
                "passes": timeline,
                "total_events": descriptor.capture_info.total_events,
                "total_draws": descriptor.capture_info.total_draws,
            })).unwrap_or_default(), output);
        }
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}

fn parse_selector(selector: &str) -> Result<ReadSelector, String> {
    if selector.starts_with("pipeline@") {
        let eid: u32 = selector["pipeline@".len()..]
            .parse()
            .map_err(|_| "invalid event id".to_string())?;
        Ok(ReadSelector::Pipeline { event_id: eid })
    } else if selector.starts_with("shader@") {
        let rest = &selector["shader@".len()..];
        let parts: Vec<&str> = rest.splitn(2, '.').collect();
        if parts.len() != 2 {
            return Err("usage: shader@<eventId>.<stage> (e.g. shader@345.ps)".to_string());
        }
        let event_id: u32 = parts[0]
            .parse()
            .map_err(|_| "invalid event id".to_string())?;
        Ok(ReadSelector::Shader {
            event_id,
            stage: parts[1].to_string(),
        })
    } else if selector.starts_with("texture@") {
        let rest = &selector["texture@".len()..];
        let parts: Vec<&str> = rest.splitn(3, ':').collect();
        let rid = parts[0].to_string();
        let mip = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        let layer = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
        Ok(ReadSelector::Texture {
            resource_id: rid,
            mip,
            layer,
        })
    } else if selector.starts_with("buffer@") {
        let rest = &selector["buffer@".len()..];
        let parts: Vec<&str> = rest.splitn(3, ':').collect();
        let rid = parts[0].to_string();
        let offset: u64 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        let size: u64 = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(4096);
        Ok(ReadSelector::Buffer {
            resource_id: rid,
            offset,
            size,
        })
    } else if selector.starts_with("mesh@") {
        let eid: u32 = selector["mesh@".len()..]
            .parse()
            .map_err(|_| "invalid event id".to_string())?;
        Ok(ReadSelector::Mesh { event_id: eid })
    } else if selector.starts_with("cb@") {
        let rest = &selector["cb@".len()..];
        let parts: Vec<&str> = rest.splitn(2, '.').collect();
        if parts.len() != 2 {
            return Err("usage: cb@<eventId>.<stage> (e.g. cb@345.vs)".to_string());
        }
        let event_id: u32 = parts[0]
            .parse()
            .map_err(|_| "invalid event id".to_string())?;
        Ok(ReadSelector::ConstantBuffer {
            event_id,
            stage: parts[1].to_string(),
        })
    } else if selector.starts_with("pixel@") {
        let rest = &selector["pixel@".len()..];
        let parts: Vec<&str> = rest.split(':').collect();
        if parts.len() < 3 {
            return Err("usage: pixel@<eventId>:x<X>:y<Y>".to_string());
        }
        let event_id: u32 = parts[0]
            .parse()
            .map_err(|_| "invalid event id".to_string())?;
        let x = parts[1]
            .strip_prefix('x')
            .and_then(|s| s.parse().ok())
            .ok_or("missing x coordinate")?;
        let y = parts[2]
            .strip_prefix('y')
            .and_then(|s| s.parse().ok())
            .ok_or("missing y coordinate")?;
        Ok(ReadSelector::Pixel { event_id, x, y })
    } else if selector.starts_with("pickpixel@") {
        let rest = &selector["pickpixel@".len()..];
        let parts: Vec<&str> = rest.splitn(3, ':').collect();
        if parts.len() < 3 { return Err("usage: pickpixel@<eid>:x<X>:y<Y>".into()); }
        let eid: u32 = parts[0].parse().map_err(|_| "invalid eid")?;
        let x: u32 = parts[1].strip_prefix('x').and_then(|s| s.parse().ok()).ok_or("missing x")?;
        let y: u32 = parts[2].strip_prefix('y').and_then(|s| s.parse().ok()).ok_or("missing y")?;
        Ok(ReadSelector::RawHelper { cmd: format!("pickpixel {eid} {x} {y}") })
    } else if selector.starts_with("rt@") {
        let eid: u32 = selector["rt@".len()..].split(':').next().unwrap_or("0").parse().unwrap_or(0);
        Ok(ReadSelector::RawHelper { cmd: format!("rt {eid}") })
    } else if selector.starts_with("debugpixel@") {
        let rest = &selector["debugpixel@".len()..];
        let parts: Vec<&str> = rest.splitn(3, ':').collect();
        if parts.len() < 3 { return Err("usage: debugpixel@<eid>:x<X>:y<Y>".into()); }
        let eid: u32 = parts[0].parse().map_err(|_| "invalid eid")?;
        let x: u32 = parts[1].strip_prefix('x').and_then(|s| s.parse().ok()).ok_or("missing x")?;
        let y: u32 = parts[2].strip_prefix('y').and_then(|s| s.parse().ok()).ok_or("missing y")?;
        Ok(ReadSelector::RawHelper { cmd: format!("debugpixel {eid} {x} {y}") })
    } else if selector.starts_with("debugvertex@") {
        let rest = &selector["debugvertex@".len()..];
        let parts: Vec<&str> = rest.splitn(2, ':').collect();
        if parts.len() < 2 { return Err("usage: debugvertex@<eid>:v<vertId>".into()); }
        let eid: u32 = parts[0].parse().map_err(|_| "invalid eid")?;
        let vert: u32 = parts[1].strip_prefix('v').and_then(|s| s.parse().ok()).ok_or("missing vert")?;
        Ok(ReadSelector::RawHelper { cmd: format!("debugvertex {eid} {vert}") })
    } else if selector.starts_with("obj@") {
        let eid: u32 = selector["obj@".len()..].parse().unwrap_or(0);
        Ok(ReadSelector::RawHelper { cmd: format!("mesh {eid} mesh_{eid}.obj") })
    } else {
        Err(format!(
            "unknown selector: {selector}\n\
             usage: pipeline@<eid> | shader@<eid>.<stage> | texture@<rid>[:mip:layer] | \
             buffer@<rid>[:offset:size] | mesh@<eid> | pixel@<eid>:x<X>:y<Y>"
        ))
    }
}

enum ReadSelector {
    Pipeline { event_id: u32 },
    Shader { event_id: u32, stage: String },
    ConstantBuffer { event_id: u32, stage: String },
    Texture { resource_id: String, mip: u32, layer: u32 },
    Buffer { resource_id: String, offset: u64, size: u64 },
    Mesh { event_id: u32 },
    Pixel { event_id: u32, x: u32, y: u32 },
    RawHelper { cmd: String },
}

fn cmd_read(rdc_path: &str, selector: &str, output: &Option<String>) {
    let sel = match parse_selector(selector) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    };

    let result = match sel {
        ReadSelector::Pipeline { event_id } => {
            serde_json::to_string_pretty(
                &shanny_rdc::helper::get_pipeline(rdc_path, event_id).unwrap_or_else(|e| {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }),
            )
            .unwrap_or_default()
        }
        ReadSelector::Shader { event_id, stage } => {
            serde_json::to_string_pretty(
                &shanny_rdc::helper::get_shader(rdc_path, event_id, &stage).unwrap_or_else(|e| {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }),
            )
            .unwrap_or_default()
        }
        ReadSelector::ConstantBuffer { event_id, stage } => {
            let output = std::process::Command::new("shanny-helper")
                .args([rdc_path, "cb", &event_id.to_string(), &stage])
                .output()
                .unwrap_or_else(|e| {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                });
            let raw = String::from_utf8_lossy(&output.stdout).to_string();
            // Extract data from the {"ok":true,"data":{...}} wrapper
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(data) = val.get("data") {
                    serde_json::to_string_pretty(data).unwrap_or(raw)
                } else {
                    raw
                }
            } else {
                raw
            }
        }
        ReadSelector::Texture {
            resource_id,
            mip,
            layer,
        } => {
            serde_json::to_string_pretty(
                &shanny_rdc::helper::export_texture(rdc_path, &resource_id, mip, layer, None)
                    .unwrap_or_else(|e| {
                        eprintln!("Error: {e}");
                        std::process::exit(1);
                    }),
            )
            .unwrap_or_default()
        }
        ReadSelector::Buffer {
            resource_id,
            offset,
            size,
        } => {
            serde_json::to_string_pretty(
                &shanny_rdc::helper::get_buffer_data(rdc_path, &resource_id, offset, size)
                    .unwrap_or_else(|e| {
                        eprintln!("Error: {e}");
                        std::process::exit(1);
                    }),
            )
            .unwrap_or_default()
        }
        ReadSelector::Mesh { event_id } => {
            serde_json::to_string_pretty(
                &shanny_rdc::helper::get_mesh(rdc_path, event_id, None).unwrap_or_else(|e| {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }),
            )
            .unwrap_or_default()
        }
        ReadSelector::Pixel { event_id, x, y } => {
            serde_json::to_string_pretty(
                &shanny_rdc::helper::get_pixel_history(rdc_path, event_id, x, y)
                    .unwrap_or_else(|e| {
                        eprintln!("Error: {e}");
                        std::process::exit(1);
                    }),
            )
            .unwrap_or_default()
        }
        ReadSelector::RawHelper { cmd } => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();
            if parts.is_empty() { eprintln!("Error: empty command"); std::process::exit(1); }
            let mut helper_cmd = std::process::Command::new("shanny-helper");
            helper_cmd.arg(rdc_path);
            for p in &parts { helper_cmd.arg(p); }
            let helper = helper_cmd.output()
                .unwrap_or_else(|e| {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                });
            let raw = String::from_utf8_lossy(&helper.stdout).to_string();
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(data) = val.get("data") {
                    serde_json::to_string_pretty(data).unwrap_or(raw)
                } else {
                    raw
                }
            } else {
                raw
            }
        }
    };

    write_output(&result, output);
}

fn cmd_diff(golden: &str, suspect: &str, output: &Option<String>) {
    match shanny_rdc::helper::diff_captures(golden, suspect) {
        Ok(diff) => {
            let json = serde_json::to_string_pretty(&diff).unwrap_or_else(|e| {
                eprintln!("Error serializing: {e}");
                std::process::exit(1);
            });
            write_output(&json, output);
        }
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_helper_raw(rdc_path: &str, cmd: &str, output: &Option<String>) {
    let helper_name = "shanny-helper.exe";
    let helper = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join(helper_name)))
        .filter(|p| p.exists())
        .unwrap_or_else(|| std::path::PathBuf::from(helper_name));

    let child = std::process::Command::new(&helper)
        .args([rdc_path, cmd])
        .output();

    match child {
        Ok(out) => {
            let raw = String::from_utf8_lossy(&out.stdout);
            // Extract data from {"ok":true,"data":{...}} wrapper
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(data) = val.get("data") {
                    write_output(&serde_json::to_string_pretty(data).unwrap_or(raw.to_string()), output);
                    return;
                }
            }
            write_output(&raw, output);
        }
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}

fn cmd_check(rdc_path: Option<&str>) {
    let mut all_ok = true;
    let mut report = String::new();

    // 1. Check Rust binary itself
    report.push_str(&format!("shanny-cli:    {} v{}\n", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION")));

    // 2. Check shanny-helper.exe
    let helper_name = "shanny-helper.exe";
    let helper_paths = [
        std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join(helper_name))),
        Some(std::path::PathBuf::from(helper_name)),
    ];
    let found_helper = helper_paths.iter().flatten().find(|p| p.exists());
    match found_helper {
        Some(p) => report.push_str(&format!("shanny-helper:  {} ({})\n", p.display(), p.metadata().map(|m| m.len()).unwrap_or(0))),
        None => {
            report.push_str("shanny-helper:  NOT FOUND\n");
            report.push_str("  searched:\n");
            for p in helper_paths.iter().flatten() {
                report.push_str(&format!("    {}\n", p.display()));
            }
            all_ok = false;
        }
    }

    // 3. Check renderdoc.dll
    let rdoc_paths = [
        std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("renderdoc.dll"))),
        Some(std::path::PathBuf::from("C:\\Program Files\\RenderDoc\\renderdoc.dll")),
    ];
    let found_rdoc = rdoc_paths.iter().flatten().find(|p| p.exists());
    match found_rdoc {
        Some(p) => report.push_str(&format!("renderdoc.dll: {} ({})\n", p.display(), p.metadata().map(|m| m.len()).unwrap_or(0))),
        None => {
            report.push_str("renderdoc.dll: NOT FOUND (shanny-helper will fail at runtime)\n");
            all_ok = false;
        }
    }

    // 4. Check renderdoccmd.exe (for capture)
    let rcmd_paths = [
        std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("renderdoccmd.exe"))),
        Some(std::path::PathBuf::from("C:\\Program Files\\RenderDoc\\renderdoccmd.exe")),
    ];
    let found_rcmd = rcmd_paths.iter().flatten().find(|p| p.exists());
    match found_rcmd {
        Some(p) => report.push_str(&format!("renderdoccmd:  {}\n", p.display())),
        None => report.push_str("renderdoccmd:  NOT FOUND (capture command won't work)\n"),
    }

    // 5. Optional: test info on .rdc
    if let Some(path) = rdc_path {
        if std::path::Path::new(path).exists() {
            report.push_str(&format!("\nTesting info on: {path}\n"));
            match shanny_rdc::helper::get_info(path) {
                Ok(d) => report.push_str(&format!("  OK: {} {}events {}draws\n", d.capture_info.api, d.capture_info.total_events, d.capture_info.total_draws)),
                Err(e) => {
                    report.push_str(&format!("  FAILED: {e}\n"));
                    all_ok = false;
                }
            }
        } else {
            report.push_str(&format!("\n  SKIP: {path} not found\n"));
        }
    }

    if all_ok {
        println!("✅ All components ready\n{}", report);
    } else {
        println!("⚠️  Some issues found\n{}", report);
    }
}

fn cmd_capture(exe: &str, args: &[String], frames: u32, output_dir: &str) {
    std::fs::create_dir_all(output_dir).unwrap_or_else(|e| {
        eprintln!("Error creating output dir: {e}");
        std::process::exit(1);
    });

    // Normalize path
    let exe_path = std::path::PathBuf::from(exe.replace('/', "\\"));
    // For relative paths, use cwd as working dir. For absolute paths, use exe's parent.
    let working_dir = if exe_path.is_relative() {
        std::env::current_dir().unwrap_or_default()
    } else {
        exe_path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
    };

    // Find renderdoccmd
    let rcmd = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("renderdoccmd.exe")))
        .filter(|p| p.exists())
        .or_else(|| Some(std::path::PathBuf::from("C:\\Program Files\\RenderDoc\\renderdoccmd.exe")).filter(|p| p.exists()))
        .unwrap_or_else(|| std::path::PathBuf::from("renderdoccmd"));

    let capture_file = format!("{output_dir}/capture");
    let mut cmd = std::process::Command::new(&rcmd);
    cmd.arg("capture");
    cmd.arg("-c").arg(&capture_file);
    cmd.arg("--wait-for-exit");
    cmd.arg(&exe_path);
    cmd.args(args);
    cmd.current_dir(&working_dir);

    eprintln!("Launching: {} capture -c {capture_file} --wait-for-exit {exe} {}", rcmd.display(), args.join(" "));
    
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: failed to launch renderdoccmd: {e}");
            eprintln!("Make sure RenderDoc is installed and renderdoccmd.exe is in PATH");
            std::process::exit(1);
        }
    };

    eprintln!("Waiting for target window...");
    std::thread::sleep(std::time::Duration::from_secs(3));

    // Use PowerShell SendKeys to send F12
    eprintln!("Sending F12 capture key...");
    for _ in 0..frames {
        let _ = std::process::Command::new("powershell")
            .args(["-Command", &format!(
                "Add-Type -AssemblyName System.Windows.Forms; \
                 [System.Windows.Forms.SendKeys]::SendWait('{{F12}}')"
            )])
            .spawn();
        std::thread::sleep(std::time::Duration::from_secs(1));
    }

    eprintln!("Waiting for capture ({frames} frames)...");
    std::thread::sleep(std::time::Duration::from_secs(5));

    eprintln!("Cleaning up...");
    let _ = child.kill();
    let _ = child.wait();

    let captures = match std::fs::read_dir(output_dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().map_or(false, |ext| ext == "rdc"))
            .collect::<Vec<_>>(),
        Err(_) => vec![],
    };

    if captures.is_empty() {
        eprintln!("No .rdc files found in {output_dir}");
        eprintln!("Tip: Make sure RenderDoc overlay is enabled and the target window has focus");
        std::process::exit(1);
    }

    eprintln!("\nCaptured {} frames:", captures.len());
    for cap in &captures {
        let size = cap.metadata().map(|m| m.len()).unwrap_or(0);
        let name = cap.file_name().to_string_lossy().to_string();
        eprintln!("  {name} ({size} bytes)");
    }
}
