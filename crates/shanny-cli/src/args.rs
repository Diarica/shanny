use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "shanny", version, about = "GPU capture analysis tool (Shannon-Nyquist)")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// 获取完整 capture descriptor
    Info {
        /// .rdc 文件路径
        rdc_path: String,
        /// 帧索引（多帧 .rdc 用，默认 0）
        #[arg(short, long, default_value = "0")]
        frame: u32,
        #[arg(short, long)]
        output: Option<String>,
    },

    /// 仅列出资源（textures + buffers），不加载整帧
    Resources {
        /// .rdc 文件路径
        rdc_path: String,
        #[arg(short, long)]
        output: Option<String>,
    },

    /// 按 selector 读取具体数据
    Read {
        /// .rdc 文件路径
        rdc_path: String,
        /// Selector: pipeline@<eid> | shader@<eid>.<stage> | texture@<rid>[:mip:layer] | buffer@<rid>[:offset:size] | mesh@<eid> | pixel@<eid>:x<X>:y<Y>
        selector: String,
        #[arg(short, long)]
        output: Option<String>,
    },

    /// Diff 两帧
    Diff {
        golden: String,
        suspect: String,
        #[arg(short, long)]
        output: Option<String>,
    },

    /// 列出 events，可按类型过滤
    Events {
        rdc_path: String,
        #[arg(short, long, default_value = "all")]
        filter: String,
        #[arg(short = 'n', long, default_value = "100")]
        max: u32,
        #[arg(short, long)]
        output: Option<String>,
    },

    /// GPU 性能计数器
    Counters {
        rdc_path: String,
        #[arg(short, long)]
        output: Option<String>,
    },

    /// 结构化数据浏览（底层 chunk 信息）
    Structured {
        rdc_path: String,
        /// chunk 索引（留空列出所有 chunk）
        chunk_index: Option<u32>,
        #[arg(short, long)]
        output: Option<String>,
    },

    /// 帧结构 timeline 概览
    Timeline {
        rdc_path: String,
        #[arg(short, long)]
        output: Option<String>,
    },

    /// 诊断检查：验证所有组件是否就绪
    Check {
        /// .rdc 文件路径（可选，用来自动验证 info 命令）
        rdc_path: Option<String>,
    },

    /// 自动 capture（需要 RenderDoc 已安装）
    Capture {
        /// 可执行文件路径
        exe: String,
        /// Capture 帧数 (默认 5)
        #[arg(short = 'n', long, default_value = "5")]
        frames: u32,
        /// 输出目录 (默认当前目录)
        #[arg(short, long, default_value = ".")]
        output_dir: String,
        /// 传给目标程序的参数（用 -- 分隔）
        #[arg(allow_hyphen_values = true)]
        args: Vec<String>,
    },
}
