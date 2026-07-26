#include "commands/commands.hpp"
#include "renderdoc_replay.h"
#include "rdcstr.h"
#include <nlohmann/json.hpp>
#include <iostream>
#include <fstream>
#include <vector>
#include <cstring>
#include <functional>

using json = nlohmann::json;

extern void print_ok(const json& data);
extern void print_error(const std::string& message);
extern std::string api_name(GraphicsAPI api);

static ShaderStage stage_from_string(const std::string& s) {
    if (s=="vs"||s=="vertex") return ShaderStage::Vertex;
    if (s=="hs"||s=="hull") return ShaderStage::Hull;
    if (s=="ds"||s=="domain") return ShaderStage::Domain;
    if (s=="gs"||s=="geometry") return ShaderStage::Geometry;
    if (s=="ps"||s=="pixel") return ShaderStage::Pixel;
    if (s=="cs"||s=="compute") return ShaderStage::Compute;
    if (s=="ms"||s=="mesh") return ShaderStage::Mesh;
    if (s=="as"||s=="task") return ShaderStage::Task;
    return ShaderStage::Vertex;
}
static std::string stage_str(ShaderStage s) {
    switch(s) {
        case ShaderStage::Vertex: return "Vertex"; case ShaderStage::Pixel: return "Pixel";
        case ShaderStage::Compute: return "Compute"; case ShaderStage::Mesh: return "Mesh";
        case ShaderStage::Task: return "Task"; case ShaderStage::Geometry: return "Geometry";
        case ShaderStage::Hull: return "Hull"; case ShaderStage::Domain: return "Domain";
        default: return ToStr(s).c_str();
    }
}

// ─── Pipeline ───────────────────────────────────────────────────
void handle_pipeline(RenderDocSession& session, uint32_t event_id) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    ctrl->SetFrameEvent(event_id, true);
    auto props = ctrl->GetAPIProperties();

    json r;
    r["event_id"] = event_id;
    r["api"] = api_name(props.pipelineType);
    r["ia"] = json::object({{"topology", ""}, {"index_buffer", nullptr}, {"vertex_buffers", json::array()}});
    r["blend"] = json::object({{"alpha_to_coverage", false}, {"independent_blend", false}, {"targets", json::array()}});

    json stages = json::array();
    auto add_bindings = [](const ShaderReflection* refl) -> json {
        json b;
        json cbs = json::array();
        for (auto& cb : refl->constantBlocks) { json c; c["slot"]=cb.fixedBindNumber; c["size"]=cb.byteSize; c["name"]=cb.name.c_str(); cbs.push_back(c); }
        b["constant_buffers"] = cbs;
        json res = json::array();
        for (auto& r : refl->readOnlyResources) { json rr; rr["slot"]=r.fixedBindNumber; rr["name"]=r.name.c_str(); rr["type"]=ToStr(r.descriptorType).c_str(); res.push_back(rr); }
        for (auto& r : refl->readWriteResources) { json rr; rr["slot"]=r.fixedBindNumber; rr["name"]=r.name.c_str(); rr["type"]=ToStr(r.descriptorType).c_str(); res.push_back(rr); }
        b["resources"] = res;
        json samps = json::array();
        for (auto& sm : refl->samplers) { json s; s["slot"]=sm.fixedBindNumber; s["name"]=sm.name.c_str(); samps.push_back(s); }
        b["samplers"] = samps;
        return b;
    };
    auto add_stage = [&](const rdcstr& stage_name, const rdcstr& entry, const ShaderReflection* refl, ResourceId pipe) {
        if (!entry.empty() && refl) {
            json s;
            s["stage"] = stage_name.c_str();
            s["entry_point"] = entry.c_str();
            s["bindings"] = add_bindings(refl);
            auto targets = ctrl->GetDisassemblyTargets(false);
            if (!targets.empty() && pipe != ResourceId())
                s["disassembly"] = ctrl->DisassembleShader(pipe, refl, targets[0]).c_str();
            stages.push_back(s);
        }
    };
    ResourceId pipe_id;
    if (props.pipelineType == GraphicsAPI::Vulkan) {
        auto* vk = ctrl->GetVulkanPipelineState();
        if (vk) {
            pipe_id = vk->graphics.pipelineResourceId;
            add_stage("Vertex", vk->vertexShader.entryPoint, vk->vertexShader.reflection, pipe_id);
            add_stage("Pixel", vk->fragmentShader.entryPoint, vk->fragmentShader.reflection, pipe_id);
            json rs; rs["cull_mode"]=ToStr(vk->rasterizer.cullMode).c_str(); rs["fill_mode"]=ToStr(vk->rasterizer.fillMode).c_str(); rs["front_ccw"]=vk->rasterizer.frontCCW; rs["depth_clip"]=!vk->rasterizer.depthClampEnable; rs["depth_bias"]=nullptr; rs["multisample"]=false; r["rasterizer"]=rs;
            json ds; ds["depth_test"]=vk->depthStencil.depthTestEnable; ds["depth_write"]=vk->depthStencil.depthWriteEnable; ds["depth_func"]=ToStr(vk->depthStencil.depthFunction).c_str(); ds["stencil_enabled"]=vk->depthStencil.stencilTestEnable; r["depth_stencil"]=ds;
            json rts = json::array();
            for (const auto& att : vk->currentPass.framebuffer.attachments) {
                json rt; rt["resource_id"]=ToStr(att.resource).c_str(); rt["format"]=att.format.Name().c_str(); rt["is_depth"]=false; rts.push_back(rt);
            }
            r["render_targets"] = rts;

            // Vertex input
            json vtx_attrs = json::array();
            for (const auto& attr : vk->vertexInput.attributes) {
                json a; a["location"]=attr.location; a["binding"]=attr.binding; a["format"]=attr.format.Name().c_str(); a["offset"]=attr.byteOffset; vtx_attrs.push_back(a);
            }
            json vtx_binds = json::array();
            for (const auto& bind : vk->vertexInput.bindings) {
                json b; b["binding"]=bind.vertexBufferBinding; b["per_instance"]=bind.perInstance; b["divisor"]=bind.instanceDivisor; vtx_binds.push_back(b);
            }
            json vtx_bufs = json::array();
            for (const auto& vb : vk->vertexInput.vertexBuffers) {
                json b; b["resource_id"]=ToStr(vb.resourceId).c_str(); b["offset"]=vb.byteOffset; b["stride"]=vb.byteStride; vtx_bufs.push_back(b);
            }
            r["vertex_input"] = {{"attributes", vtx_attrs}, {"bindings", vtx_binds}, {"buffers", vtx_bufs}};
            r["ia"]["topology"] = ToStr(vk->inputAssembly.topology).c_str();
        }
    } else if (props.pipelineType == GraphicsAPI::D3D12) {
        auto* d = ctrl->GetD3D12PipelineState();
        if (d) {
            pipe_id = d->pipelineResourceId;
            // D3D12 Shader doesn't have entryPoint; use stage name
            if (d->vertexShader.reflection) { json s; s["stage"]="Vertex"; s["entry_point"]=""; stages.push_back(s); }
            if (d->pixelShader.reflection) { json s; s["stage"]="Pixel"; s["entry_point"]=""; stages.push_back(s); }
        }
    }
    r["stages"] = stages;
    print_ok(r);
}

// ─── Shader ─────────────────────────────────────────────────────
void handle_shader(RenderDocSession& session, uint32_t event_id, const std::string& stage) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    ctrl->SetFrameEvent(event_id, true);
    auto props = ctrl->GetAPIProperties();
    auto s = stage_from_string(stage);

    ResourceId shader_id, pipe_id;
    const ShaderReflection* refl = nullptr;
    rdcstr entry;

    if (props.pipelineType == GraphicsAPI::Vulkan) {
        auto* vk = ctrl->GetVulkanPipelineState();
        if (vk) {
            pipe_id = vk->graphics.pipelineResourceId;
            auto get = [&](const VKPipe::Shader& sh) { shader_id=sh.resourceId; refl=sh.reflection; entry=sh.entryPoint; };
            switch(s) {
                case ShaderStage::Vertex: get(vk->vertexShader); break;
                case ShaderStage::Pixel: get(vk->fragmentShader); break;
                case ShaderStage::Compute: get(vk->computeShader); break;
                default: break;
            }
        }
    } else if (props.pipelineType == GraphicsAPI::D3D12) {
        auto* d = ctrl->GetD3D12PipelineState();
        if (d) {
            pipe_id = d->pipelineResourceId;
            if (s==ShaderStage::Vertex && d->vertexShader.reflection) { shader_id=d->vertexShader.resourceId; refl=d->vertexShader.reflection; }
            if (s==ShaderStage::Pixel && d->pixelShader.reflection) { shader_id=d->pixelShader.resourceId; refl=d->pixelShader.reflection; }
        }
    }
    if (!refl) { print_error("No shader bound for " + stage); return; }

    json r;
    r["event_id"] = event_id;
    r["stage"] = stage_str(s);
    r["entry_point"] = entry.c_str();

    auto targets = ctrl->GetDisassemblyTargets(false);
    if (!targets.empty() && shader_id != ResourceId())
        r["disassembly"] = ctrl->DisassembleShader(pipe_id, refl, targets[0]).c_str();

    json ref;
    json inputs = json::array();
    for (auto& in : refl->inputSignature) {
        json i; i["name"]=in.varName.c_str(); i["semantic"]=in.semanticName.c_str(); i["register"]=in.regIndex; i["format"]=ToStr(in.varType).c_str(); inputs.push_back(i);
    }
    ref["inputs"] = inputs;
    json outputs = json::array();
    for (auto& out : refl->outputSignature) {
        json o; o["name"]=out.varName.c_str(); o["semantic"]=out.semanticName.c_str(); o["register"]=out.regIndex; o["format"]=ToStr(out.varType).c_str(); outputs.push_back(o);
    }
    ref["outputs"] = outputs;
    json cbs = json::array();
    for (auto& cb : refl->constantBlocks) {
        json c; c["slot"]=cb.fixedBindNumber; c["size"]=cb.byteSize; c["name"]=cb.name.c_str(); cbs.push_back(c);
    }
    ref["constant_buffers"] = cbs;
    json res = json::array();
    for (auto& rsrc : refl->readOnlyResources) {
        json rr; rr["slot"]=rsrc.fixedBindNumber; rr["name"]=rsrc.name.c_str(); rr["resource_type"]=ToStr(rsrc.descriptorType).c_str(); res.push_back(rr);
    }
    ref["resources"] = res;
    json samps = json::array();
    for (auto& sm : refl->samplers) {
        json s; s["slot"]=sm.fixedBindNumber; s["name"]=sm.name.c_str(); samps.push_back(s);
    }
    ref["samplers"] = samps;
    r["reflection"] = ref;
    print_ok(r);
}

// ─── Constant Buffer Values ──────────────────────────────────────
void handle_cb(RenderDocSession& session, uint32_t event_id, const std::string& stage) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    ctrl->SetFrameEvent(event_id, true);
    auto props = ctrl->GetAPIProperties();
    auto s = stage_from_string(stage);

    const ShaderReflection* refl = nullptr;
    if (props.pipelineType == GraphicsAPI::Vulkan) {
        auto* vk = ctrl->GetVulkanPipelineState();
        if (vk) {
            auto get_refl = [&](const VKPipe::Shader& sh) { refl = sh.reflection; };
            switch(s) {
                case ShaderStage::Vertex: get_refl(vk->vertexShader); break;
                case ShaderStage::Pixel: get_refl(vk->fragmentShader); break;
                case ShaderStage::Compute: get_refl(vk->computeShader); break;
                default: break;
            }
        }
    }

    if (!refl || refl->constantBlocks.empty()) {
        print_error("No constant blocks for " + stage);
        return;
    }

    json result;
    result["event_id"] = event_id;
    result["stage"] = stage_str(s);
    json blocks = json::array();

    // Use DescriptorAccess to find bound CB buffer IDs
    auto& desc_access = ctrl->GetDescriptorAccess();

    for (auto& cb : refl->constantBlocks) {
        json block;
        block["name"] = cb.name.c_str();
        block["slot"] = cb.fixedBindNumber;
        block["size"] = cb.byteSize;

        // Find the bound buffer for this CB via descriptor access
        ResourceId buf_id;
        for (auto& da : desc_access) {
            // Check if descriptor access matches this shader stage
            ShaderStageMask stage_bit = ShaderStageMask::Vertex;
            switch (s) {
                case ShaderStage::Vertex: stage_bit = ShaderStageMask::Vertex; break;
                case ShaderStage::Pixel: stage_bit = ShaderStageMask::Pixel; break;
                case ShaderStage::Compute: stage_bit = ShaderStageMask::Compute; break;
                case ShaderStage::Mesh: stage_bit = ShaderStageMask::Mesh; break;
                default: break;
            }
            if (((uint16_t)(da.stage) & (uint16_t)(stage_bit)) != 0 &&
                da.type == DescriptorType::ConstantBuffer &&
                da.index == cb.fixedBindNumber) {
                // Get the actual descriptor from the pipeline state
                auto* vk = ctrl->GetVulkanPipelineState();
                if (vk) {
                    for (auto& ds : vk->graphics.descriptorSets) {
                        rdcarray<DescriptorRange> ranges;
                        DescriptorRange r;
                        r.offset = (uint32_t)da.byteOffset;
                        r.descriptorSize = (uint32_t)da.byteSize;
                        r.count = 1;
                        ranges.push_back(r);
                        auto descs = ctrl->GetDescriptors(ds.descriptorSetResourceId, ranges);
                        for (auto& d : descs) {
                            if (d.type == DescriptorType::ConstantBuffer) {
                                buf_id = d.resource;
                                break;
                            }
                        }
                        if (buf_id != ResourceId()) break;
                    }
                }
                break;
            }
        }

        if (buf_id != ResourceId()) {
            auto data = ctrl->GetBufferData(buf_id, 0, cb.byteSize);
            json vars = json::array();
            for (auto& var : cb.variables) {
                json v;
                v["name"] = var.name.c_str();
                v["offset"] = var.byteOffset;
                v["size"] = var.type.rows * var.type.columns * 4;
                v["type"] = ToStr(var.type.baseType).c_str();
                v["default_value"] = var.defaultValue;

                // Read value at offset
                uint32_t off = var.byteOffset;
                uint32_t sz = std::min((uint32_t)4, (uint32_t)(data.size() > off ? data.size() - off : 0));
                if (sz > 0 && (off + sz) <= data.size()) {
                    float val = *(float*)(data.data() + off);
                    // Format based on type
                    if (var.type.baseType == VarType::Float) {
                        v["value"] = val;
                    } else if (var.type.baseType == VarType::UInt) {
                        v["value"] = (uint32_t)val;
                    } else if (var.type.baseType == VarType::SInt) {
                        v["value"] = (int32_t)val;
                    } else if (var.type.baseType == VarType::Bool) {
                        v["value"] = val != 0.0f;
                    } else {
                        char hex[32]; snprintf(hex, sizeof(hex), "0x%08x", *(uint32_t*)(data.data() + off));
                        v["value"] = hex;
                    }
                }
                vars.push_back(v);
            }
            block["variables"] = vars;
            block["buffer_resource_id"] = ToStr(buf_id).c_str();
            block["raw_size"] = data.size();
        } else {
            block["variables"] = json::array();
            block["note"] = "buffer not bound or not accessible";
        }
        blocks.push_back(block);
    }
    result["constant_buffers"] = blocks;
    print_ok(result);
}

// ─── GPU Counters ────────────────────────────────────────────────
void handle_counters(RenderDocSession& session) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }

    auto available = ctrl->EnumerateCounters();
    if (available.empty()) {
        print_error("No GPU counters available");
        return;
    }

    json result;
    json counters = json::array();

    // Enumerate all counters with descriptions (no fetch — too slow)
    for (size_t i = 0; i < available.size() && i < 100; i++) {
        auto desc = ctrl->DescribeCounter(available[i]);
        json c;
        c["name"] = desc.name.c_str();
        c["category"] = desc.category.c_str();
        c["description"] = desc.description.c_str();
        c["counter_id"] = (uint32_t)available[i];
        counters.push_back(c);
    }

    result["counters"] = counters;
    result["total"] = (uint32_t)counters.size();
    result["note"] = "Counters listed only. Use 'counters fetch' to measure (may be slow).";
    print_ok(result);
}

// ─── Structured Data ─────────────────────────────────────────────
static json sd_object_to_json(const SDObject* obj, int depth = 0) {
    if (!obj) return json();
    if (depth > 4) return {{"truncated", true}};

    json j;
    j["name"] = obj->name.c_str();
    j["type"] = (int)obj->type.basetype;

    switch (obj->type.basetype) {
        case SDBasic::UnsignedInteger: j["value"] = obj->AsUInt64(); break;
        case SDBasic::SignedInteger:   j["value"] = obj->AsInt64(); break;
        case SDBasic::Float:           j["value"] = obj->AsDouble(); break;
        case SDBasic::Boolean:         j["value"] = obj->AsBool(); break;
        case SDBasic::Character:       j["value"] = std::string(1, obj->AsChar()); break;
        case SDBasic::String:          j["value"] = obj->AsString().c_str(); break;
        case SDBasic::Resource:        j["value"] = ToStr(obj->AsResourceId()).c_str(); break;
        case SDBasic::Null:            j["value"] = nullptr; break;
        case SDBasic::Array: {
            json arr = json::array();
            uint32_t shown = 0;
            for (size_t i = 0; i < obj->NumChildren() && shown < 5; i++, shown++)
                arr.push_back(sd_object_to_json(obj->GetChild(i), depth + 1));
            j["children"] = arr;
            if (obj->NumChildren() > 5)
                j["_summary"] = {{"total_elements", obj->NumChildren()}};
            break;
        }
        case SDBasic::Struct:
        case SDBasic::Chunk: {
            json children = json::object();
            for (size_t i = 0; i < obj->NumChildren(); i++) {
                auto* child = obj->GetChild(i);
                children[child->name.c_str()] = sd_object_to_json(child, depth + 1);
            }
            j["children"] = children;
            break;
        }
        default: break;
    }

    return j;
}

void handle_structured(RenderDocSession& session, uint32_t chunk_index) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }

    auto& sd = ctrl->GetStructuredFile();

    json result;
    json chunks = json::array();

    if (chunk_index == UINT32_MAX) {
        // List all chunks (summary only)
        for (size_t i = 0; i < sd.chunks.size(); i++) {
            json c;
            c["index"] = (uint32_t)i;
            c["name"] = sd.chunks[i]->name.c_str();
            c["type"] = sd.chunks[i]->type.basetype == SDBasic::Chunk ? "Chunk" : "Struct";
            c["child_count"] = (uint32_t)sd.chunks[i]->NumChildren();
            // Show meta data thread and section
            auto& meta = sd.chunks[i]->metadata;
            c["chunk_id"] = meta.chunkID;
            c["thread"] = meta.threadID;
            chunks.push_back(c);
        }
        result["chunks"] = chunks;
        result["total"] = (uint32_t)chunks.size();
        result["note"] = "Use 'structured <chunk_index>' to drill into a specific chunk";
    } else {
        // Drill into specific chunk
        if (chunk_index >= sd.chunks.size()) {
            print_error("Chunk index out of range");
            return;
        }
        result["chunk"] = sd_object_to_json(sd.chunks[chunk_index]);
        result["index"] = chunk_index;
        result["name"] = sd.chunks[chunk_index]->name.c_str();
    }

    print_ok(result);
}

// ─── Texture ────────────────────────────────────────────────────
void handle_texture(RenderDocSession& session, const std::string& rid, uint32_t mip, uint32_t layer, const std::string& out_path) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    const auto& textures = ctrl->GetTextures();
    ResourceId found_id;
    const TextureDescription* found = nullptr;
    for (auto& t : textures) {
        if (ToStr(t.resourceId) == rdcstr(rid.c_str())) { found_id=t.resourceId; found=&t; break; }
    }
    if (!found) { print_error("Texture not found: " + rid); return; }
    Subresource sub = {}; sub.mip = mip; sub.slice = layer;
    auto data = ctrl->GetTextureData(found_id, sub);
    uint32_t w = found->width >> mip, h = found->height >> mip;

    // Write BMP
    std::string path = out_path.empty() ? (rid + ".bmp") : out_path;
    std::ofstream f(path, std::ios::binary);
    uint32_t row_size = w * 4, pad = (4 - (row_size % 4)) % 4, file_size = 14 + 40 + (row_size + pad) * h;
    uint16_t bfType = 0x4D42; f.write((char*)&bfType, 2);
    uint32_t bfsz = file_size; f.write((char*)&bfsz, 4);
    uint16_t z = 0; f.write((char*)&z, 2); f.write((char*)&z, 2);
    uint32_t bfOffBits = 14 + 40; f.write((char*)&bfOffBits, 4);
    uint32_t biSize=40; f.write((char*)&biSize, 4);
    int32_t iw=w, ih=-(int32_t)h; f.write((char*)&iw,4); f.write((char*)&ih,4);
    uint16_t biPlanes=1, biBitCount=32; f.write((char*)&biPlanes,2); f.write((char*)&biBitCount,2);
    uint32_t biCompression=0; f.write((char*)&biCompression,4);
    uint32_t biSizeImage=(row_size+pad)*h; f.write((char*)&biSizeImage,4);
    uint32_t zero=0; f.write((char*)&zero,4); f.write((char*)&zero,4); f.write((char*)&zero,4); f.write((char*)&zero,4);
    std::vector<uint8_t> row(row_size + pad, 0);
    for (uint32_t y = 0; y < h; y++) {
        for (uint32_t x = 0; x < w; x++) {
            size_t si = (y * w + x) * 4, di = x * 4;
            if (si + 3 < data.size()) { row[di+0]=data[si+2]; row[di+1]=data[si+1]; row[di+2]=data[si+0]; row[di+3]=data[si+3]; }
        }
        f.write((char*)row.data(), row.size());
    }
    json r; r["resource_id"]=rid; r["file_path"]=path; r["width"]=w; r["height"]=h; r["size"]=data.size();
    print_ok(r);
}

// ─── Buffer ─────────────────────────────────────────────────────
void handle_buffer(RenderDocSession& session, const std::string& rid, uint64_t offset, uint64_t size) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    ResourceId found;
    for (auto& b : ctrl->GetBuffers()) {
        if (ToStr(b.resourceId) == rdcstr(rid.c_str())) { found = b.resourceId; break; }
    }
    if (found == ResourceId()) { print_error("Buffer not found: " + rid); return; }
    auto data = ctrl->GetBufferData(found, offset, size);
    static const char b64[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    std::string enc; size_t i = 0;
    while (i < data.size()) {
        uint32_t t = (uint32_t)data[i++] << 16;
        if (i < data.size()) t |= (uint32_t)data[i++] << 8;
        if (i < data.size()) t |= (uint32_t)data[i++];
        enc += b64[(t>>18)&0x3F]; enc += b64[(t>>12)&0x3F];
        enc += (i-1 < data.size()-1) ? b64[(t>>6)&0x3F] : '=';
        enc += (i-1 < data.size()-1) ? b64[t&0x3F] : '=';
    }
    json r; r["resource_id"]=rid; r["offset"]=offset; r["size"]=data.size(); r["data_base64"]=enc;
    print_ok(r);
}

// ─── Pixel ──────────────────────────────────────────────────────
void handle_pixel(RenderDocSession& session, uint32_t event_id, uint32_t x, uint32_t y) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    ctrl->SetFrameEvent(event_id, true);
    auto props = ctrl->GetAPIProperties();
    ResourceId out_tex;
    if (props.pipelineType == GraphicsAPI::Vulkan) {
        auto* vk = ctrl->GetVulkanPipelineState();
        if (vk) {
            // Try framebuffer attachments first
            if (!vk->currentPass.framebuffer.attachments.empty())
                out_tex = vk->currentPass.framebuffer.attachments[0].resource;
            // Fallback: try swapchain images
            if (out_tex == ResourceId()) {
                for (auto& t : ctrl->GetTextures()) {
                    if (t.creationFlags & TextureCategory::SwapBuffer) {
                        out_tex = t.resourceId;
                        break;
                    }
                }
            }
            // Fallback: try color target textures
            if (out_tex == ResourceId()) {
                for (auto& t : ctrl->GetTextures()) {
                    if (t.creationFlags & TextureCategory::ColorTarget) {
                        out_tex = t.resourceId;
                        break;
                    }
                }
            }
        }
    }
    if (out_tex == ResourceId()) { print_error("No render target available"); return; }
    Subresource sub = {};
    auto history = ctrl->PixelHistory(out_tex, x, y, sub, CompType::Typeless);
    json mods = json::array();
    for (auto& h : history) {
        json m; m["event_id"]=h.eventId; m["primitive_id"]=h.primitiveID; m["frag_index"]=h.fragIndex; m["passed"]=h.Passed();
        m["pre_color"]={h.preMod.col.floatValue[0],h.preMod.col.floatValue[1],h.preMod.col.floatValue[2],h.preMod.col.floatValue[3]};
        m["shader_out"]={h.shaderOut.col.floatValue[0],h.shaderOut.col.floatValue[1],h.shaderOut.col.floatValue[2],h.shaderOut.col.floatValue[3]};
        m["post_color"]={h.postMod.col.floatValue[0],h.postMod.col.floatValue[1],h.postMod.col.floatValue[2],h.postMod.col.floatValue[3]};
        std::string reason;
        if (h.sampleMasked) reason="sampleMasked"; else if (h.backfaceCulled) reason="backfaceCulled";
        else if (h.depthTestFailed) reason="depthTestFailed"; else if (h.stencilTestFailed) reason="stencilTestFailed";
        m["failure_reason"]=reason;
        mods.push_back(m);
    }
    json r; r["event_id"]=event_id; r["x"]=x; r["y"]=y; r["modifications"]=mods;
    print_ok(r);
}

// ─── Pick Pixel ─────────────────────────────────────────────────
// Read the raw pixel color value from the output texture at (x, y)
static ResourceId find_output_rt(IReplayController* ctrl) {
    auto props = ctrl->GetAPIProperties();
    if (props.pipelineType == GraphicsAPI::Vulkan) {
        auto* vk = ctrl->GetVulkanPipelineState();
        if (vk) {
            if (!vk->currentPass.framebuffer.attachments.empty())
                return vk->currentPass.framebuffer.attachments[0].resource;
            for (auto& t : ctrl->GetTextures()) {
                if (t.creationFlags & TextureCategory::SwapBuffer) return t.resourceId;
                if (t.creationFlags & TextureCategory::ColorTarget) return t.resourceId;
            }
        }
    }
    return ResourceId();
}

void handle_pickpixel(RenderDocSession& session, uint32_t event_id, uint32_t x, uint32_t y) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    ctrl->SetFrameEvent(event_id, true);
    auto out_tex = find_output_rt(ctrl);
    if (out_tex == ResourceId()) { print_error("No render target"); return; }
    Subresource sub = {};
    auto val = ctrl->PickPixel(out_tex, x, y, sub, CompType::Typeless);
    json r;
    r["event_id"] = event_id;
    r["x"] = x; r["y"] = y;
    r["color"] = {val.floatValue[0], val.floatValue[1], val.floatValue[2], val.floatValue[3]};
    r["uint"] = {val.uintValue[0], val.uintValue[1], val.uintValue[2], val.uintValue[3]};
    r["int"] = {val.intValue[0], val.intValue[1], val.intValue[2], val.intValue[3]};
    print_ok(r);
}

// ─── Export Render Target ────────────────────────────────────────
void handle_rt(RenderDocSession& session, uint32_t event_id, const std::string& out_path) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    ctrl->SetFrameEvent(event_id, true);
    auto out_tex = find_output_rt(ctrl);
    if (out_tex == ResourceId()) { print_error("No render target"); return; }

    // Find texture dimensions
    for (auto& t : ctrl->GetTextures()) {
        if (t.resourceId == out_tex) {
            Subresource sub = {};
            auto data = ctrl->GetTextureData(out_tex, sub);
            std::string path = out_path.empty() ? (ToStr(out_tex).c_str() + std::string("_rt.bmp")) : out_path;
            // Write BMP (same as handle_texture)
            std::ofstream f(path, std::ios::binary);
            uint32_t w = t.width, h = t.height;
            uint32_t row_size = w * 4, pad = (4 - (row_size % 4)) % 4, file_size = 14 + 40 + (row_size + pad) * h;
            uint16_t bfType = 0x4D42; f.write((char*)&bfType, 2);
            uint32_t bfsz = file_size; f.write((char*)&bfsz, 4);
            uint16_t z = 0; f.write((char*)&z, 2); f.write((char*)&z, 2);
            uint32_t bfOffBits = 14 + 40; f.write((char*)&bfOffBits, 4);
            uint32_t biSize=40; f.write((char*)&biSize, 4);
            int32_t iw=w, ih=-(int32_t)h; f.write((char*)&iw,4); f.write((char*)&ih,4);
            uint16_t biPlanes=1, biBitCount=32; f.write((char*)&biPlanes,2); f.write((char*)&biBitCount,2);
            uint32_t biCompression=0; f.write((char*)&biCompression,4);
            uint32_t biSizeImage=(row_size+pad)*h; f.write((char*)&biSizeImage,4);
            uint32_t zero=0; f.write((char*)&zero,4); f.write((char*)&zero,4); f.write((char*)&zero,4); f.write((char*)&zero,4);
            std::vector<uint8_t> row(row_size + pad, 0);
            for (uint32_t y = 0; y < h; y++) {
                for (uint32_t x = 0; x < w; x++) {
                    size_t si = (y * w + x) * 4, di = x * 4;
                    if (si + 3 < data.size()) { row[di+0]=data[si+2]; row[di+1]=data[si+1]; row[di+2]=data[si+0]; row[di+3]=data[si+3]; }
                }
                f.write((char*)row.data(), row.size());
            }
            json r; r["file_path"]=path; r["width"]=w; r["height"]=h; r["size"]=data.size();
            print_ok(r);
            return;
        }
    }
    print_error("Texture data not found");
}

// ─── Export Mesh as OBJ ──────────────────────────────────────────
void handle_mesh(RenderDocSession& session, uint32_t event_id, const std::string& out_path) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    ctrl->SetFrameEvent(event_id, true);
    auto fmt = ctrl->GetPostVSData(0, 0, MeshDataStage::VSOut);
    if (fmt.vertexResourceId == ResourceId()) { print_error("No mesh data"); return; }
    auto vd = ctrl->GetBufferData(fmt.vertexResourceId, fmt.vertexByteOffset, fmt.vertexByteSize);
    uint32_t vcount = fmt.numIndices;
    size_t stride = fmt.vertexByteStride ? fmt.vertexByteStride : 12;

    // Write OBJ if output path given, otherwise return JSON
    if (!out_path.empty()) {
        std::ofstream f(out_path);
        f << "# Mesh from event " << event_id << "\n";
        f << "# Topology: " << ToStr(fmt.topology).c_str() << "\n";
        for (uint32_t i = 0; i < vcount && (i*stride+12) <= vd.size(); i++) {
            float* v = (float*)&vd[i*stride];
            f << "v " << v[0] << " " << v[1] << " " << v[2] << "\n";
        }
        // Write indices as triangle faces
        if (fmt.indexResourceId != ResourceId()) {
            auto id = ctrl->GetBufferData(fmt.indexResourceId, fmt.indexByteOffset, fmt.indexByteSize);
            size_t is = fmt.indexByteStride ? fmt.indexByteStride : 4;
            // Wavefront OBJ uses 1-based indexing
            if (is == 2) {
                for (uint32_t i = 0; i + 2 < id.size()/2; i += 3)
                    f << "f " << (((uint16_t*)id.data())[i]+1) << " " << (((uint16_t*)id.data())[i+1]+1) << " " << (((uint16_t*)id.data())[i+2]+1) << "\n";
            } else {
                for (uint32_t i = 0; i + 2 < id.size()/4; i += 3)
                    f << "f " << (((uint32_t*)id.data())[i]+1) << " " << (((uint32_t*)id.data())[i+1]+1) << " " << (((uint32_t*)id.data())[i+2]+1) << "\n";
            }
        } else {
            // Non-indexed: each 3 consecutive verts form a face
            for (uint32_t i = 0; i + 2 < vcount; i += 3)
                f << "f " << (i+1) << " " << (i+2) << " " << (i+3) << "\n";
        }
        json r; r["file_path"]=out_path; r["vertex_count"]=vcount;
        print_ok(r);
    } else {
        json r; r["event_id"]=event_id; r["vertex_count"]=vcount;
        json pos = json::array();
        for (uint32_t i = 0; i < vcount && (i*stride+12) <= vd.size(); i++) {
            float* v = (float*)&vd[i*stride]; pos.push_back({v[0], v[1], v[2]});
        }
        r["positions"] = pos;
        json idx = json::array();
        if (fmt.indexResourceId != ResourceId()) {
            auto id = ctrl->GetBufferData(fmt.indexResourceId, fmt.indexByteOffset, fmt.indexByteSize);
            size_t is = fmt.indexByteStride ? fmt.indexByteStride : 4;
            for (uint32_t i = 0; i < id.size()/is; i++)
                idx.push_back(is==2?(uint32_t)((uint16_t*)id.data())[i]:((uint32_t*)id.data())[i]);
        }
        r["indices"] = idx;
        r["topology"] = ToStr(fmt.topology).c_str();
        print_ok(r);
    }
}

// ─── Debug Pixel ─────────────────────────────────────────────────
static json shader_var_to_json(const ShaderVariable& var) {
    json j;
    j["name"] = var.name.c_str();
    j["rows"] = var.rows;
    j["columns"] = var.columns;
    j["type"] = ToStr(var.type).c_str();
    // Format value based on type
    if (var.type == VarType::Float) {
        json vals = json::array();
        for (int i = 0; i < var.rows * var.columns && i < 16; i++) vals.push_back(var.value.f32v[i]);
        j["value"] = vals;
    } else if (var.type == VarType::UInt) {
        json vals = json::array();
        for (int i = 0; i < var.rows * var.columns && i < 16; i++) vals.push_back(var.value.u32v[i]);
        j["value"] = vals;
    } else if (var.type == VarType::SInt) {
        json vals = json::array();
        for (int i = 0; i < var.rows * var.columns && i < 16; i++) vals.push_back(var.value.s32v[i]);
        j["value"] = vals;
    } else if (var.type == VarType::Bool) {
        json vals = json::array();
        for (int i = 0; i < var.rows * var.columns && i < 16; i++) vals.push_back((bool)var.value.u32v[i]);
        j["value"] = vals;
    }
    // Recursively process members
    if (!var.members.empty()) {
        json m = json::array();
        for (auto& mb : var.members) m.push_back(shader_var_to_json(mb));
        j["members"] = m;
    }
    return j;
}

void handle_debugpixel(RenderDocSession& session, uint32_t event_id, uint32_t x, uint32_t y) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    ctrl->SetFrameEvent(event_id, true);
    DebugPixelInputs inputs;
    inputs.sample = ~0U;
    inputs.primitive = ~0U;

    auto* trace = ctrl->DebugPixel(x, y, inputs);
    if (!trace) { print_error("DebugPixel returned null"); return; }

    json r;
    r["event_id"] = event_id;
    r["x"] = x; r["y"] = y;
    r["stage"] = stage_str(trace->stage);

    json inputs_json = json::array();
    for (auto& v : trace->inputs) inputs_json.push_back(shader_var_to_json(v));
    r["inputs"] = inputs_json;

    json cbs_json = json::array();
    for (auto& cb : trace->constantBlocks) cbs_json.push_back(shader_var_to_json(cb));
    r["constant_blocks"] = cbs_json;

    json res_json = json::array();
    for (auto& rsrc : trace->readOnlyResources) res_json.push_back(shader_var_to_json(rsrc));
    r["read_only_resources"] = res_json;

    json samps_json = json::array();
    for (auto& sm : trace->samplers) samps_json.push_back(shader_var_to_json(sm));
    r["samplers"] = samps_json;

    ctrl->FreeTrace(trace);
    print_ok(r);
}

// ─── Debug Vertex ────────────────────────────────────────────────
void handle_debugvertex(RenderDocSession& session, uint32_t event_id, uint32_t vertid) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    ctrl->SetFrameEvent(event_id, true);

    auto* trace = ctrl->DebugVertex(vertid, 0, vertid, 0);
    if (!trace) { print_error("DebugVertex returned null"); return; }

    json r;
    r["event_id"] = event_id;
    r["vertex_id"] = vertid;
    r["stage"] = stage_str(trace->stage);

    json inputs_json = json::array();
    for (auto& v : trace->inputs) inputs_json.push_back(shader_var_to_json(v));
    r["inputs"] = inputs_json;

    json outputs_json = json::array();
    for (auto& v : trace->constantBlocks) outputs_json.push_back(shader_var_to_json(v));
    r["constant_blocks"] = outputs_json;

    ctrl->FreeTrace(trace);
    print_ok(r);
}

// ─── Diff ───────────────────────────────────────────────────────
void handle_diff(RenderDocSession& session, const std::string& path_a, const std::string& path_b) {
    auto* ctrl = session.controller();
    if (!ctrl) { print_error("No controller"); return; }
    auto* fb = RENDERDOC_OpenCaptureFile();
    if (!fb) { print_error("Failed to open second capture"); return; }
    ResultDetails or_ = fb->OpenFile(path_b.c_str(), "rdc", nullptr);
    if (!or_.OK()) { print_error("Failed: "+std::string(or_.Message().c_str())); return; }
    ReplayOptions opts = {};
    auto [rb, cb] = fb->OpenCapture(opts, nullptr);
    if (!rb.OK() || !cb) { print_error("Failed to replay second"); fb->Shutdown(); return; }

    json diff;
    diff["summary"] = json::object();
    diff["resource_diffs"] = json::array();
    diff["pipeline_changes"] = json::array();
    diff["pixel_diffs"] = json::array();

    // ── Resource comparison ──
    auto ta = ctrl->GetTextures(), tb = cb->GetTextures();
    auto ba = ctrl->GetBuffers(), bb = cb->GetBuffers();

    // Find changed textures (same resourceId but different size/format)
    json rd = json::array();
    auto find_tex = [&](const rdcarray<TextureDescription>& haystack, const TextureDescription& needle, bool check_change) -> json {
        for (auto& h : haystack) {
            if (h.resourceId == needle.resourceId) {
                if (check_change) {
                    json r; r["resource_id"] = ToStr(h.resourceId).c_str(); r["status"] = "unchanged";
                    if (h.width != needle.width || h.height != needle.height || h.mips != needle.mips) {
                        r["status"] = "resized";
                        r["before"] = {{"w", needle.width}, {"h", needle.height}, {"mips", needle.mips}};
                        r["after"] = {{"w", h.width}, {"h", h.height}, {"mips", h.mips}};
                    } else if (h.byteSize != needle.byteSize) {
                        r["status"] = "content_changed";
                        r["size_before"] = needle.byteSize; r["size_after"] = h.byteSize;
                    }
                    return r;
                }
                json r; r["resource_id"] = ToStr(h.resourceId).c_str(); r["status"] = "exists"; return r;
            }
        }
        return json();
    };

    for (auto& t : ta) {
        auto r = find_tex(tb, t, false);
        if (r.is_null()) { json x; x["resource_id"]=ToStr(t.resourceId).c_str(); x["status"]="removed"; x["format"]=t.format.Name().c_str(); rd.push_back(x); }
        else { auto r2 = find_tex(tb, t, true); if (!r2.is_null() && r2["status"] != "unchanged") rd.push_back(r2); }
    }
    for (auto& t : tb) {
        bool f=false; for (auto& t2 : ta) { if (t.resourceId==t2.resourceId) { f=true; break; } }
        if (!f) { json x; x["resource_id"]=ToStr(t.resourceId).c_str(); x["status"]="new"; x["format"]=t.format.Name().c_str(); rd.push_back(x); }
    }

    // Buffer changes
    for (auto& b : ba) {
        bool f=false; for (auto& b2 : bb) { if (b.resourceId==b2.resourceId) { f=true; break; } }
        if (!f) { json x; x["resource_id"]=ToStr(b.resourceId).c_str(); x["status"]="removed"; x["type"]="buffer"; rd.push_back(x); }
    }
    for (auto& b : bb) {
        bool f=false; for (auto& b2 : ba) { if (b.resourceId==b2.resourceId) { f=true; break; } }
        if (!f) { json x; x["resource_id"]=ToStr(b.resourceId).c_str(); x["status"]="new"; x["type"]="buffer"; rd.push_back(x); }
    }
    diff["resource_diffs"] = rd;

    // ── Draw count ──
    uint32_t ca=0, cb_=0;
    std::function<void(const ActionDescription&,uint32_t&)> cnt = [&](const ActionDescription& a, uint32_t& c){
        if (a.flags & ActionFlags::Drawcall) c++;
        for (auto& ch : a.children) cnt(ch, c);
    };
    for (auto& a : ctrl->GetRootActions()) cnt(a, ca);
    for (auto& a : cb->GetRootActions()) cnt(a, cb_);
    diff["summary"]["draw_a"] = ca;
    diff["summary"]["draw_b"] = cb_;
    diff["summary"]["draw_delta"] = (int32_t)cb_ - (int32_t)ca;

    // ── Pipeline comparison at first draw call ──
    auto find_first_draw = [](IReplayController* c) -> uint32_t {
        std::function<uint32_t(const ActionDescription&)> find = [&](const ActionDescription& a) -> uint32_t {
            if (a.flags & ActionFlags::Drawcall) return a.eventId;
            for (auto& ch : a.children) { uint32_t e = find(ch); if (e) return e; }
            return 0;
        };
        for (auto& a : c->GetRootActions()) { uint32_t e = find(a); if (e) return e; }
        return 0;
    };

    uint32_t first_a = find_first_draw(ctrl);
    uint32_t first_b = find_first_draw(cb);
    json pc = json::array();
    if (first_a && first_b) {
        ctrl->SetFrameEvent(first_a, true);
        cb->SetFrameEvent(first_b, true);
        auto pa = ctrl->GetAPIProperties();
        auto pb = cb->GetAPIProperties();
        if (ToStr(pa.pipelineType) != ToStr(pb.pipelineType)) {
            json x; x["field"] = "api"; x["golden"] = api_name(pa.pipelineType); x["suspect"] = api_name(pb.pipelineType); pc.push_back(x);
        }
        // Compare shader entry points
        auto cmp_vk_stage = [&](IReplayController* c, const char* stage_name) -> std::string {
            auto* vk = c->GetVulkanPipelineState();
            if (!vk) return "";
            if (strcmp(stage_name, "vs")==0) return vk->vertexShader.entryPoint.c_str();
            if (strcmp(stage_name, "ps")==0) return vk->fragmentShader.entryPoint.c_str();
            return "";
        };
        if (pa.pipelineType == GraphicsAPI::Vulkan) {
            std::string vs_a = cmp_vk_stage(ctrl, "vs");
            std::string vs_b = cmp_vk_stage(cb, "vs");
            if (vs_a != vs_b) {
                json x; x["field"] = "vs_entry_point"; x["golden"] = vs_a; x["suspect"] = vs_b; pc.push_back(x);
            }
            std::string ps_a = cmp_vk_stage(ctrl, "ps");
            std::string ps_b = cmp_vk_stage(cb, "ps");
            if (ps_a != ps_b) {
                json x; x["field"] = "ps_entry_point"; x["golden"] = ps_a; x["suspect"] = ps_b; pc.push_back(x);
            }
        }
    }
    diff["pipeline_changes"] = pc;
    diff["summary"]["total_pipeline_diffs"] = (uint32_t)pc.size();
    diff["summary"]["total_resource_diffs"] = (uint32_t)rd.size();
    diff["summary"]["total_pixel_diffs"] = 0;

    cb->Shutdown();
    fb->Shutdown();
    print_ok(diff);
}
