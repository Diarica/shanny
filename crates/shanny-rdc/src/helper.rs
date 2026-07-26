//! C++ helper 进程管理
//!
//! shanny-rdc 不直接 link RenderDoc，而是 spawn helper 进程通信。

use std::process::Command;

use shanny_core::protocol::{HelperCommand, HelperResponse};
use shanny_core::types::*;

/// 查找 helper exe：先在旁边找，再查 PATH
fn find_helper() -> Result<std::path::PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot get current exe path: {e}"))?;
    let parent = exe.parent().ok_or_else(|| "cannot get parent directory".to_string())?;

    let candidates = [
        parent.join(if cfg!(windows) { "shanny-helper.exe" } else { "shanny-helper" }),
        parent.join("helper").join("build").join("Release").join("shanny-helper.exe"),
        std::path::PathBuf::from(if cfg!(windows) { "shanny-helper.exe" } else { "shanny-helper" }),
    ];

    let mut errors = String::new();
    for c in &candidates {
        if c.exists() {
            return Ok(c.clone());
        }
        errors.push_str(&format!("    {}\n", c.display()));
    }

    Err(format!(
        "shanny-helper not found — ensure it's next to the shanny binary.\n\
         Searched:\n{errors}"
    ))
}

/// 执行一条 helper 命令，返回解析后的 JSON Value
fn exec_command(cmd: &HelperCommand, rdc_path: &str) -> Result<serde_json::Value, String> {
    let helper = find_helper()?;

    let args = cmd.to_cli_args(rdc_path);

    let output = Command::new(&helper)
        .args(&args)
        .output()
        .map_err(|e| format!("failed to launch shanny-helper: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("shanny-helper failed: {stderr}"));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let resp = HelperResponse::parse(&stdout)?;

    if !resp.ok {
        return Err(resp.message);
    }

    Ok(resp.data)
}

// ─── 公开 API ─────────────────────────────────────────────────────

/// 获取完整 capture descriptor（info 命令）
pub fn get_info(rdc_path: &str) -> Result<CaptureDescriptor, String> {
    let data = exec_command(&HelperCommand::Info, rdc_path)?;
    serde_json::from_value(data).map_err(|e| format!("failed to parse capture descriptor: {e}"))
}

/// 获取 pipeline state
pub fn get_pipeline(rdc_path: &str, event_id: u32) -> Result<PipelineState, String> {
    let data = exec_command(&HelperCommand::Pipeline { event_id }, rdc_path)?;
    serde_json::from_value(data).map_err(|e| format!("failed to parse pipeline state: {e}"))
}

/// 导出 texture 到 PNG
pub fn export_texture(
    rdc_path: &str,
    resource_id: &str,
    mip: u32,
    layer: u32,
    output_path: Option<&str>,
) -> Result<BufferDataResult, String> {
    let data = exec_command(
        &HelperCommand::Texture {
            resource_id: resource_id.to_string(),
            mip,
            layer,
            output_path: output_path.map(|p| p.to_string()),
        },
        rdc_path,
    )?;
    serde_json::from_value(data).map_err(|e| format!("failed to parse texture result: {e}"))
}

/// 读取 buffer 数据（返回 base64）
pub fn get_buffer_data(
    rdc_path: &str,
    resource_id: &str,
    offset: u64,
    size: u64,
) -> Result<BufferDataResult, String> {
    let data = exec_command(
        &HelperCommand::Buffer {
            resource_id: resource_id.to_string(),
            offset,
            size,
        },
        rdc_path,
    )?;
    serde_json::from_value(data).map_err(|e| format!("failed to parse buffer data: {e}"))
}

/// 获取 shader 反汇编
pub fn get_shader(
    rdc_path: &str,
    event_id: u32,
    stage: &str,
) -> Result<ShaderInfoResult, String> {
    let data = exec_command(
        &HelperCommand::Shader {
            event_id,
            stage: stage.to_string(),
        },
        rdc_path,
    )?;
    serde_json::from_value(data).map_err(|e| format!("failed to parse shader result: {e}"))
}

/// 获取 mesh 数据
pub fn get_mesh(
    rdc_path: &str,
    event_id: u32,
    output_path: Option<&str>,
) -> Result<MeshResult, String> {
    let data = exec_command(
        &HelperCommand::Mesh {
            event_id,
            output_path: output_path.map(|p| p.to_string()),
        },
        rdc_path,
    )?;
    serde_json::from_value(data).map_err(|e| format!("failed to parse mesh result: {e}"))
}

/// 获取 pixel 历史
pub fn get_pixel_history(
    rdc_path: &str,
    event_id: u32,
    x: u32,
    y: u32,
) -> Result<PixelHistoryResult, String> {
    let data = exec_command(
        &HelperCommand::Pixel { event_id, x, y },
        rdc_path,
    )?;
    serde_json::from_value(data).map_err(|e| format!("failed to parse pixel history: {e}"))
}

/// diff 两帧
pub fn diff_captures(
    rdc_path: &str,
    other_rdc_path: &str,
) -> Result<DiffResult, String> {
    let data = exec_command(
        &HelperCommand::Diff {
            other_rdc_path: other_rdc_path.to_string(),
        },
        rdc_path,
    )?;
    serde_json::from_value(data).map_err(|e| format!("failed to parse diff result: {e}"))
}
