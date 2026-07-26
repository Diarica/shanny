//! Helper 进程通信协议
//!
//! Rust CLI → spawn → C++ helper (shanny-helper.exe <rdc-path> <command> [args...])
//! helper → stdout → 单行 JSON（含换行）
//!
//! Success: {"ok": true, "data": {...}}
//! Error:   {"ok": false, "message": "..."}

use serde::{Deserialize, Serialize};

// ─── 请求命令（CLI 参数枚举）───────────────────────────────────────

/// helper 支持的每条命令
#[derive(Debug, Clone, PartialEq)]
pub enum HelperCommand {
    /// 完整 descriptor
    Info,
    /// Pipeline state at event
    Pipeline { event_id: u32 },
    /// 导出 texture 到 PNG 文件
    Texture {
        resource_id: String,
        mip: u32,
        layer: u32,
        output_path: Option<String>,
    },
    /// 读取 buffer 数据
    Buffer {
        resource_id: String,
        offset: u64,
        size: u64,
    },
    /// Shader 反汇编
    Shader {
        event_id: u32,
        stage: String,
    },
    /// Mesh 数据（post-VS）
    Mesh {
        event_id: u32,
        output_path: Option<String>,
    },
    /// Pixel 历史
    Pixel {
        event_id: u32,
        x: u32,
        y: u32,
    },
    /// 两帧 diff
    Diff {
        other_rdc_path: String,
    },
}

impl HelperCommand {
    /// 转为 CLI args，传给 helper 进程
    pub fn to_cli_args(&self, rdc_path: &str) -> Vec<String> {
        let mut args = vec![rdc_path.to_string()];
        match self {
            HelperCommand::Info => {
                args.push("info".to_string());
            }
            HelperCommand::Pipeline { event_id } => {
                args.push("pipeline".to_string());
                args.push(event_id.to_string());
            }
            HelperCommand::Texture {
                resource_id,
                mip,
                layer,
                output_path,
            } => {
                args.push("texture".to_string());
                args.push(resource_id.clone());
                args.push(mip.to_string());
                args.push(layer.to_string());
                if let Some(path) = output_path {
                    args.push(path.clone());
                }
            }
            HelperCommand::Buffer {
                resource_id,
                offset,
                size,
            } => {
                args.push("buffer".to_string());
                args.push(resource_id.clone());
                args.push(offset.to_string());
                args.push(size.to_string());
            }
            HelperCommand::Shader { event_id, stage } => {
                args.push("shader".to_string());
                args.push(event_id.to_string());
                args.push(stage.clone());
            }
            HelperCommand::Mesh {
                event_id,
                output_path,
            } => {
                args.push("mesh".to_string());
                args.push(event_id.to_string());
                if let Some(path) = output_path {
                    args.push(path.clone());
                }
            }
            HelperCommand::Pixel { event_id, x, y } => {
                args.push("pixel".to_string());
                args.push(event_id.to_string());
                args.push(x.to_string());
                args.push(y.to_string());
            }
            HelperCommand::Diff { other_rdc_path } => {
                args.push("diff".to_string());
                args.push(other_rdc_path.clone());
            }
        }
        args
    }
}

// ─── 响应（helper → stdout）───────────────────────────────────────

#[derive(Serialize, Deserialize, Debug)]
pub struct HelperResponse {
    pub ok: bool,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub data: serde_json::Value,
}

impl HelperResponse {
    pub fn ok<T: Serialize>(data: &T) -> Self {
        Self {
            ok: true,
            message: String::new(),
            data: serde_json::to_value(data).unwrap_or_default(),
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: msg.into(),
            data: serde_json::Value::Null,
        }
    }

    pub fn parse(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("failed to parse helper response: {e}"))
    }
}
