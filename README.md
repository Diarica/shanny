# Shanny — Shannon-Nyquist GPU Debugging

**RenderDoc extension for LLM-driven graphics debugging.**

自动捕获 GPU 帧 → 结构化摘要 → Agent 按需分析 → 自动修 Bug 的反馈循环。

## Quick Start

```powershell
# 一键构建
build.bat

# 分析一帧
shanny-cli info capture.rdc
shanny-cli timeline capture.rdc
shanny-cli events capture.rdc --filter draw -n 10
shanny-cli read capture.rdc pipeline@2042
shanny-cli diff golden.rdc suspect.rdc
```

## CLI Commands

| 命令 | 功能 |
|---|---|
| `shanny info <rdc>` | 完整 capture descriptor + timeline |
| `shanny resources <rdc>` | 仅列出资源清单（textures + buffers） |
| `shanny events <rdc> [--filter] [--max]` | 按类型过滤事件列表 |
| `shanny timeline <rdc>` | 帧结构概览（pass 分组 + draw count） |
| `shanny read <rdc> <selector>` | 按 selector 读取具体数据 |
| `shanny diff <golden> <suspect>` | 多维度对比两帧 |
| `shanny capture <exe> [args]` | 自动 capture（需 RenderDoc） |

### Read Selectors

| Selector | 示例 | 返回 |
|---|---|---|
| `pipeline@<eid>` | `pipeline@2042` | PipelineState + shader bindings + disasm |
| `shader@<eid>.<stage>` | `shader@2042.vs` | Shader disassembly + reflection |
| `texture@<rid>[:mip:layer]` | `texture@RID:0:0` | BMP export |
| `buffer@<rid>[:offset:size]` | `buffer@RID:0:1024` | Base64 data |
| `mesh@<eid>` | `mesh@2042` | Vertex positions + indices |
| `pixel@<eid>:x<X>:y<Y>` | `pixel@2042:x500:y300` | Pixel modification history |

### Events Filter

```bash
shanny events capture.rdc                  # all events
shanny events capture.rdc --filter draw    # draws + dispatches
shanny events capture.rdc --filter drawonly  # only indexed/non-indexed draws
shanny events capture.rdc --filter dispatch  # only compute/mesh dispatches
shanny events capture.rdc --filter marker    # push/pop/set markers
shanny events capture.rdc --filter pass      # begin/end pass
shanny events capture.rdc --max 5            # limit to first 5
```

## MCP Server (for LLM Agents)

`shanny-mcp.exe` 提供 7 个 MCP tools，通过 stdio JSON-RPC 通信：

| Tool | 用途 |
|---|---|
| `capture_session(exe, args?, frames?)` | 自动 capture + 返回 .rdc 描述符 |
| `read_capture(rdc_path)` | 完整 capture descriptor |
| `read_resource(rdc_path, selector)` | 按 selector 读取 |
| `diff_captures(golden, suspect)` | 两帧对比 |
| `get_resources(rdc_path)` | 仅资源清单 |
| `get_events(rdc_path, filter?, max?)` | 过滤事件 |
| `get_timeline(rdc_path)` | 帧结构概览 |

### Agent Integration

**Cursor:** 项目已自带 `.cursor/mcp.json`，打开即用。

**手动配置:**

```json
{
  "mcpServers": {
    "shanny": {
      "command": "path/to/shanny-mcp.exe",
      "args": []
    }
  }
}
```

## Build

```powershell
# 一键编译所有
build.bat

# 或者分步:
cargo build --release                              # Rust CLI + MCP
cd helper && cmake -B build && cmake --build build  # C++ helper
copy helper\build\Release\shanny-helper.exe target\release\
```

### 依赖

- **Rust** 1.80+
- **RenderDoc** v1.45+（C++ helper 运行时需要 renderdoc.dll）
- **CMake** 3.20+ + **Visual Studio 2022**（仅编译 C++ helper）

## Architecture

```
Agent (MCP client)
    │ stdin/stdout JSON-RPC
    ▼
shanny-mcp.exe
    │ 调用 shanny-rdc
    ▼
shanny-cli.exe                    shanny-helper.exe
    │ spawn + JSON pipe                │ link renderdoc.dll
    ▼                                  ▼
shanny-core (types)              RenderDoc Replay API
                                      │
                                      ▼
                                 .rdc capture files
```

## Data Flow

```
agent: capture_session("game.exe", frames=5)
  → shanny launch + auto-capture → 5 × .rdc
  → agent 遍历 descriptor，发现可疑 draw call
  → read_resource("pipeline@2042") → pipeline state
  → read_resource("shader@2042.ps") → shader disasm
  → diff_captures("golden.rdc", "suspect.rdc") → 差异
  → 改代码 → 重新 capture → 直到修好
```

## License

MIT
