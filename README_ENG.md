# Shanny — Shannon-Nyquist GPU Debugging

**RenderDoc extension for LLM-driven graphics debugging.**

Automatically capture GPU frames → structured summaries → agent-driven on-demand analysis → automated bug-fixing feedback loop.

## Quick Start

```powershell
# One-click build
build.bat

# Analyze a frame
shanny-cli info capture.rdc
shanny-cli timeline capture.rdc
shanny-cli events capture.rdc --filter draw -n 10
shanny-cli read capture.rdc pipeline@2042
shanny-cli diff golden.rdc suspect.rdc
```

## CLI Commands

| Command | Function |
|---|---|
| `shanny info <rdc>` | Full capture descriptor + timeline |
| `shanny resources <rdc>` | List only resources (textures + buffers) |
| `shanny events <rdc> [--filter] [--max]` | List events filtered by type |
| `shanny timeline <rdc>` | Frame structure overview (pass grouping + draw count) |
| `shanny read <rdc> <selector>` | Read specific data by selector |
| `shanny diff <golden> <suspect>` | Multi-dimensional comparison between two frames |
| `shanny capture <exe> [args]` | Auto-capture (requires RenderDoc) |

### Read Selectors

| Selector | Example | Returns |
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

`shanny-mcp.exe` provides 7 MCP tools communicating via stdio JSON-RPC:

| Tool | Purpose |
|---|---|
| `capture_session(exe, args?, frames?)` | Auto-capture + return .rdc descriptor |
| `read_capture(rdc_path)` | Full capture descriptor |
| `read_resource(rdc_path, selector)` | Read by selector |
| `diff_captures(golden, suspect)` | Compare two frames |
| `get_resources(rdc_path)` | Resource list only |
| `get_events(rdc_path, filter?, max?)` | Filtered events |
| `get_timeline(rdc_path)` | Frame structure overview |

### Agent Integration

**Cursor:** The project includes `.cursor/mcp.json` — ready to use out of the box.

**Manual Configuration:**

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
# One-click build all
build.bat

# Or step by step:
cargo build --release                              # Rust CLI + MCP
cd helper && cmake -B build && cmake --build build  # C++ helper
copy helper\build\Release\shanny-helper.exe target\release\
```

### Dependencies

- **Rust** 1.80+
- **RenderDoc** v1.45+ (renderdoc.dll required at runtime for C++ helper)
- **CMake** 3.20+ + **Visual Studio 2022** (for C++ helper compilation only)

## Architecture

```
Agent (MCP client)
    │ stdin/stdout JSON-RPC
    ▼
shanny-mcp.exe
    │ invokes shanny-rdc
    ▼
shanny-cli.exe                    shanny-helper.exe
    │ spawn + JSON pipe                │ links renderdoc.dll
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
  → agent iterates descriptors, spots suspicious draw call
  → read_resource("pipeline@2042") → pipeline state
  → read_resource("shader@2042.ps") → shader disasm
  → diff_captures("golden.rdc", "suspect.rdc") → differences
  → fix code → re-capture → until resolved
```

## License

MIT