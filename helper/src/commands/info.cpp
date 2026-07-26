#include "commands/info.hpp"
#include "renderdoc_replay.h"
#include <nlohmann/json.hpp>
#include <iostream>

using json = nlohmann::json;

extern void print_ok(const json& data);
extern void print_error(const std::string& message);

// ─── Helper: render RDC array to JSON array ──────────────────────
template<typename T>
json to_json_array(const rdcarray<T>& arr) {
    json j = json::array();
    for (const auto& item : arr) {
        j.push_back(item);
    }
    return j;
}

// ─── Helper: convert GraphicsAPI to string ────────────────────────
std::string api_name(GraphicsAPI api) {
    switch (api) {
        case GraphicsAPI::D3D11: return "D3D11";
        case GraphicsAPI::D3D12: return "D3D12";
        case GraphicsAPI::Vulkan: return "Vulkan";
        case GraphicsAPI::OpenGL: return "OpenGL";
        default: return ToStr(api).c_str();
    }
}

// ─── Helper: convert ActionFlags to action type string ────────────
static std::string action_type(ActionFlags flags) {
    if (flags & ActionFlags::Drawcall) {
        if (flags & ActionFlags::Indexed) return "DrawIndexed";
        return "Draw";
    }
    if (flags & ActionFlags::Dispatch) return "Dispatch";
    if (flags & ActionFlags::MeshDispatch) return "DispatchMesh";
    if (flags & ActionFlags::DispatchRay) return "DispatchRay";
    if (flags & ActionFlags::Clear) return "Clear";
    if (flags & ActionFlags::Copy) return "Copy";
    if (flags & ActionFlags::Resolve) return "Resolve";
    if (flags & ActionFlags::Present) return "Present";
    if (flags & ActionFlags::SetMarker) return "SetMarker";
    if (flags & ActionFlags::PushMarker) return "PushMarker";
    if (flags & ActionFlags::PopMarker) return "PopMarker";
    if (flags & ActionFlags::BeginPass) return "BeginPass";
    if (flags & ActionFlags::EndPass) return "EndPass";
    if (flags & ActionFlags::BuildAccStruct) return "BuildAccStruct";
    if (flags & ActionFlags::MultiAction) return "MultiAction";
    return "Other";
}

// ─── Flatten action tree into JSON array ─────────────────────────
static void flatten_actions(const ActionDescription* action, json& arr, int depth = 0, uint32_t parent_event_id = 0) {
    if (!action) return;

    json j;
    j["event_id"] = action->eventId;
    j["parent_event_id"] = parent_event_id;
    j["action_type"] = action_type(action->flags);
    j["depth"] = depth;
    j["name"] = action->customName.c_str();
    j["marker"] = nullptr;
    j["duration_micro"] = nullptr;

    if (action->flags & ActionFlags::Drawcall) {
        j["index_count"] = action->numIndices;
        j["instance_count"] = action->numInstances;
        j["vertex_offset"] = action->baseVertex;
    }

    if (action->flags & ActionFlags::Dispatch) {
        j["dispatch_size"] = {
            action->dispatchDimension[0],
            action->dispatchDimension[1],
            action->dispatchDimension[2]
        };
    }

    arr.push_back(j);

    // Recurse into children
    for (const auto& child : action->children) {
        flatten_actions(&child, arr, depth + 1, action->eventId);
    }
}

// ─── Build pass list from marker hierarchy ────────────────────────
static void extract_passes(const ActionDescription* action, json& passes) {
    if (!action) return;

    // Recursive draw counter
    std::function<uint32_t(const ActionDescription*)> count_draws_recursive = [&](const ActionDescription* a) -> uint32_t {
        if (!a) return 0;
        uint32_t c = 0;
        if (a->flags & ActionFlags::Drawcall) c++;
        if (a->flags & ActionFlags::MeshDispatch) c++;
        for (const auto& ch : a->children) c += count_draws_recursive(&ch);
        return c;
    };

    if (action->flags & ActionFlags::PushMarker) {
        if (!action->customName.empty()) {
            json pass;
            pass["name"] = action->customName.c_str();
            pass["event_start"] = action->eventId;
            // Find the end marker
            if (action->next) {
                const ActionDescription* walk = action->next;
                while (walk) {
                    if (walk->flags & ActionFlags::PopMarker) {
                        pass["event_end"] = walk->eventId;
                        break;
                    }
                    if (walk->flags & ActionFlags::EndPass) {
                        pass["event_end"] = walk->eventId;
                        break;
                    }
                    walk = walk->next;
                }
            }
            // Count draws in this pass (recursively)
            uint32_t draw_count = 0;
            for (const auto& child : action->children) draw_count += count_draws_recursive(&child);
            pass["draw_count"] = draw_count;
            passes.push_back(pass);
        }
    }

    // Also handle BeginPass/EndPass
    if (action->flags & ActionFlags::BeginPass) {
        json pass;
        pass["name"] = "RenderPass";
        pass["event_start"] = action->eventId;
        const ActionDescription* walk = action->next;
        while (walk) {
            if (walk->flags & ActionFlags::EndPass) {
                pass["event_end"] = walk->eventId;
                break;
            }
            walk = walk->next;
        }
        pass["draw_count"] = 0;
        for (const auto& child : action->children) pass["draw_count"] = pass["draw_count"].get<uint32_t>() + count_draws_recursive(&child);
        passes.push_back(pass);
    }

    // Recurse
    for (const auto& child : action->children) {
        extract_passes(&child, passes);
    }
}

// ─── Build resource list ─────────────────────────────────────────
static json build_resources(IReplayController* ctrl) {
    json resources;
    resources["textures"] = json::array();
    resources["buffers"] = json::array();

    // Textures
    const auto& textures = ctrl->GetTextures();
    for (const auto& tex : textures) {
        json j;
        j["resource_id"] = ToStr(tex.resourceId).c_str();
        j["name"] = "";
        j["dimensions"] = {tex.width, tex.height, tex.depth};
        j["mips"] = tex.mips;
        j["layers"] = tex.arraysize;
        j["samples"] = tex.msSamp;
        j["format"] = tex.format.Name().c_str();
        j["size_bytes"] = tex.byteSize;

        json cats = json::array();
        if (tex.creationFlags & TextureCategory::ShaderRead) cats.push_back("ShaderRead");
        if (tex.creationFlags & TextureCategory::ColorTarget) cats.push_back("ColorTarget");
        if (tex.creationFlags & TextureCategory::DepthTarget) cats.push_back("DepthTarget");
        if (tex.creationFlags & TextureCategory::ShaderReadWrite) cats.push_back("ShaderReadWrite");
        if (tex.creationFlags & TextureCategory::SwapBuffer) cats.push_back("SwapBuffer");
        j["category"] = cats;

        resources["textures"].push_back(j);
    }

    // Buffers
    const auto& buffers = ctrl->GetBuffers();
    for (const auto& buf : buffers) {
        json j;
        j["resource_id"] = ToStr(buf.resourceId).c_str();
        j["name"] = "";
        j["size"] = buf.length;
        j["stride"] = 0;

        json cats = json::array();
        if (buf.creationFlags & BufferCategory::Vertex) cats.push_back("Vertex");
        if (buf.creationFlags & BufferCategory::Index) cats.push_back("Index");
        if (buf.creationFlags & BufferCategory::Constants) cats.push_back("Constants");
        if (buf.creationFlags & BufferCategory::ReadWrite) cats.push_back("ReadWrite");
        if (buf.creationFlags & BufferCategory::Indirect) cats.push_back("Indirect");
        j["category"] = cats;

        resources["buffers"].push_back(j);
    }

    return resources;
}

// ─── Build action list + passes ──────────────────────────────────
static void build_actions_and_passes(IReplayController* ctrl, json& actions_out, json& passes_out) {
    const auto& rootActions = ctrl->GetRootActions();

    // Flatten action tree
    for (const auto& child : rootActions) {
        flatten_actions(&child, actions_out, 0);
    }

    // Extract passes
    for (const auto& child : rootActions) {
        extract_passes(&child, passes_out);
    }
}

// ─── Build debug messages ────────────────────────────────────────
static json build_debug_messages(IReplayController* ctrl) {
    json msgs = json::array();
    auto debugMsgs = ctrl->GetDebugMessages();
    for (const auto& msg : debugMsgs) {
        json j;
        j["severity"] = ToStr(msg.severity).c_str();
        j["event_id"] = msg.eventId;
        j["message"] = msg.description.c_str();
        j["source"] = ToStr(msg.source).c_str();
        msgs.push_back(j);
    }
    return msgs;
}

// ─── Build capture info ──────────────────────────────────────────
static json build_capture_info(IReplayController* ctrl) {
    json info;
    auto props = ctrl->GetAPIProperties();
    info["api"] = api_name(props.pipelineType);
    info["gpu_name"] = ToStr(props.vendor).c_str();
    info["frame_number"] = 0;
    info["width"] = 0;
    info["height"] = 0;
    info["timestamp"] = "";
    info["total_events"] = 0;
    info["total_draws"] = 0;
    info["total_dispatches"] = 0;
    info["file_path"] = "";
    info["file_size"] = 0;
    return info;
}

// ─── Main info handler ───────────────────────────────────────────
void handle_info(RenderDocSession& session) {
    auto* ctrl = session.controller();
    if (!ctrl) {
        print_error("No replay controller available (capture may not support replay)");
        return;
    }

    json descriptor;

    descriptor["capture_info"] = build_capture_info(ctrl);
    descriptor["resources"] = build_resources(ctrl);

    json actions = json::array();
    json passes = json::array();
    build_actions_and_passes(ctrl, actions, passes);
    descriptor["actions"] = actions;
    descriptor["passes"] = passes;

    descriptor["debug_messages"] = build_debug_messages(ctrl);

    // Count events and draws
    uint32_t total_events = (uint32_t)actions.size();
    uint32_t total_draws = 0;
    uint32_t total_dispatches = 0;
    for (const auto& a : actions) {
        std::string t = a["action_type"];
        if (t == "Draw" || t == "DrawIndexed") total_draws++;
        if (t == "Dispatch" || t == "DispatchMesh" || t == "DispatchRay") total_dispatches++;
    }
    descriptor["capture_info"]["total_events"] = total_events;
    descriptor["capture_info"]["total_draws"] = total_draws;
    descriptor["capture_info"]["total_dispatches"] = total_dispatches;

    // Timeline summary
    json timeline;
    timeline["passes"] = passes;
    timeline["total_draws"] = total_draws;
    timeline["total_dispatches"] = total_dispatches;
    timeline["total_events"] = total_events;
    timeline["total_passes"] = (uint32_t)passes.size();
    // Find the first and last action event ids
    if (!actions.empty()) {
        auto first = actions[0];
        auto last = actions[actions.size()-1];
        timeline["event_range"] = {first["event_id"], last["event_id"]};
    }
    descriptor["timeline"] = timeline;

    print_ok(descriptor);
}
