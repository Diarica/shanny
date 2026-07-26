use serde::{Deserialize, Serialize};

// ─── Capture Entry Point ─────────────────────────────────────────

/// 完整的一帧描述符：agent 拿到这个就知道整帧地图
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CaptureDescriptor {
    pub capture_info: CaptureInfo,
    pub resources: ResourceList,
    pub passes: Vec<PassInfo>,
    pub actions: Vec<ActionInfo>,
    pub debug_messages: Vec<DebugMessage>,
    #[serde(default)]
    pub timeline: Option<serde_json::Value>,
}

// ─── Capture Info ─────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CaptureInfo {
    pub api: String,
    pub gpu_name: String,
    pub frame_number: u32,
    pub timestamp: String,
    pub total_events: u32,
    pub total_draws: u32,
    #[serde(default)]
    pub total_dispatches: u32,
    pub width: u32,
    pub height: u32,
    pub file_path: String,
    pub file_size: u64,
}

// ─── Resources ────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResourceList {
    pub textures: Vec<TextureInfo>,
    pub buffers: Vec<BufferInfo>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TextureInfo {
    pub resource_id: String,
    pub name: String,
    pub dimensions: [u32; 3], // [width, height, depth]
    pub mips: u32,
    pub layers: u32,
    pub samples: u32,
    pub format: String,
    pub category: Vec<String>,
    pub size_bytes: u64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BufferInfo {
    pub resource_id: String,
    pub name: String,
    pub size: u64,
    pub stride: u32,
    pub category: Vec<String>,
}

// ─── Passes ───────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PassInfo {
    pub name: String,
    pub event_start: u32,
    pub event_end: u32,
    pub draw_count: u32,
}

// ─── Actions (Draw/Dispatches/Markers) ────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ActionInfo {
    pub event_id: u32,
    pub parent_event_id: u32,
    pub depth: u32,
    pub action_type: ActionType,
    pub name: String,
    /// draw-specific
    pub index_count: Option<u32>,
    pub instance_count: Option<u32>,
    pub vertex_offset: Option<i32>,
    pub dispatch_size: Option<[u32; 3]>,
    pub marker: Option<String>,
    /// draw call timing
    pub duration_micro: Option<u64>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum ActionType {
    Draw,
    DrawIndexed,
    Dispatch,
    DispatchMesh,
    DispatchRay,
    Clear,
    Copy,
    Resolve,
    Present,
    SetMarker,
    PushMarker,
    PopMarker,
    BeginPass,
    EndPass,
    BuildAccStruct,
    Other,
}

// ─── Pipeline State ───────────────────────────────────────────────

/// agent 查 pipeline state 时返回
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PipelineState {
    pub event_id: u32,
    pub stages: Vec<ShaderStageState>,
    pub ia: IAState,
    pub rasterizer: RasterizerState,
    pub depth_stencil: DepthStencilState,
    pub blend: BlendState,
    pub render_targets: Vec<RenderTargetInfo>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ShaderStageState {
    pub stage: ShaderStage,
    pub entry_point: String,
    pub disassembly: Option<String>,
    pub reflection: Option<ShaderReflection>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum ShaderStage {
    Vertex,
    Hull,
    Domain,
    Geometry,
    Pixel,
    Compute,
    Task,
    Mesh,
    RayGen,
    Intersection,
    AnyHit,
    ClosestHit,
    Miss,
    Callable,
    Unknown,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ShaderReflection {
    pub inputs: Vec<SignatureParam>,
    pub outputs: Vec<SignatureParam>,
    pub constant_buffers: Vec<ConstantBufferInfo>,
    pub resources: Vec<ResourceBinding>,
    pub samplers: Vec<SamplerInfo>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SignatureParam {
    pub name: String,
    pub semantic: String,
    pub format: String,
    pub register: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ConstantBufferInfo {
    pub slot: u32,
    pub size: u32,
    pub resource_id: Option<String>,
    pub variables: Vec<ShaderVariable>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ShaderVariable {
    pub name: String,
    pub var_type: String,
    pub offset: u32,
    pub size: u32,
    pub rows: u32,
    pub columns: u32,
    pub elements: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResourceBinding {
    pub slot: u32,
    pub resource_type: String, // SRV, UAV, etc.
    pub resource_id: Option<String>,
    pub name: String,
    pub format: Option<String>,
    pub dimensions: Option<u32>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SamplerInfo {
    pub slot: u32,
    pub filter: String,
    pub address_u: String,
    pub address_v: String,
    pub address_w: String,
    pub resource_id: Option<String>,
}

// ─── Fixed-Function State ─────────────────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct IAState {
    pub topology: String,
    pub index_buffer: Option<String>,
    pub vertex_buffers: Vec<VertexBufferInfo>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct VertexBufferInfo {
    pub slot: u32,
    pub resource_id: String,
    pub stride: u32,
    pub offset: u64,
    pub elements: Vec<VertexElement>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct VertexElement {
    pub semantic: String,
    pub format: String,
    pub slot: u32,
    pub offset: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RasterizerState {
    pub cull_mode: String,
    pub fill_mode: String,
    pub front_ccw: bool,
    pub depth_bias: Option<i32>,
    pub depth_clip: bool,
    pub multisample: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DepthStencilState {
    pub depth_test: bool,
    pub depth_write: bool,
    pub depth_func: String,
    pub stencil_enabled: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BlendState {
    pub alpha_to_coverage: bool,
    pub independent_blend: bool,
    pub targets: Vec<BlendTarget>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BlendTarget {
    pub enabled: bool,
    pub src_blend: String,
    pub dst_blend: String,
    pub blend_op: String,
    pub src_blend_alpha: String,
    pub dst_blend_alpha: String,
    pub blend_op_alpha: String,
    pub write_mask: u8,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RenderTargetInfo {
    pub slot: u32,
    pub resource_id: String,
    pub format: String,
    pub dimensions: [u32; 2],
    pub is_depth: bool,
}

// ─── Debug Messages ───────────────────────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DebugMessage {
    pub severity: String, // "Error", "Warning", "Info"
    pub event_id: u32,
    pub message: String,
    pub source: Option<String>,
}

// ─── Pixel History ────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PixelHistoryResult {
    pub event_id: u32,
    pub x: u32,
    pub y: u32,
    pub modifications: Vec<PixelModification>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PixelModification {
    pub event_id: u32,
    pub primitive_id: u32,
    pub frag_index: u32,
    pub pre_color: Option<[f32; 4]>,
    pub shader_out: Option<[f32; 4]>,
    pub post_color: Option<[f32; 4]>,
    pub depth: Option<f32>,
    pub stencil: Option<i32>,
    pub passed: bool,
    pub failure_reason: Option<String>,
}

// ─── Diff ─────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DiffResult {
    pub summary: DiffSummary,
    pub resource_diffs: Vec<ResourceDiff>,
    pub pipeline_changes: Vec<PipelineDiff>,
    pub pixel_diffs: Vec<PixelDiff>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DiffSummary {
    #[serde(default)]
    pub total_pipeline_diffs: u32,
    #[serde(default)]
    pub total_pixel_diffs: u32,
    #[serde(default)]
    pub new_resources: u32,
    #[serde(default)]
    pub removed_resources: u32,
    #[serde(default)]
    pub total_resource_diffs: u32,
    #[serde(default)]
    pub draw_a: u32,
    #[serde(default)]
    pub draw_b: u32,
    #[serde(default)]
    pub draw_delta: i32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResourceDiff {
    pub resource_id: String,
    #[serde(default)]
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub change: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PipelineDiff {
    pub event_id: u32,
    pub field_path: String,
    pub golden: String,
    pub suspect: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PixelDiff {
    pub x: u32,
    pub y: u32,
    pub golden: [f32; 4],
    pub suspect: [f32; 4],
    pub diff: f32,
}

// ─── Buffer Data (按需读取) ───────────────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BufferDataResult {
    pub resource_id: String,
    pub offset: u64,
    pub size: u64,
    pub data_base64: Option<String>, // None if exported to file
    pub file_path: Option<String>,
    pub format: Option<String>,
}

// ─── Shader Disassembly ───────────────────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ShaderInfoResult {
    pub event_id: u32,
    pub stage: ShaderStage,
    pub entry_point: String,
    pub disassembly: String,
    pub reflection: ShaderReflection,
}

// ─── Mesh Result ──────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MeshResult {
    pub event_id: u32,
    pub vertex_count: u32,
    pub index_count: u32,
    pub topology: String,
    pub positions: Vec<[f32; 3]>,
    pub indices: Option<Vec<u32>>,
    pub file_path: Option<String>,
}
