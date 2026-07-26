#pragma once
#include <nlohmann/json.hpp>
#include "renderdoc_wrapper.hpp"

void handle_info(RenderDocSession& session);
void handle_pipeline(RenderDocSession& session, uint32_t event_id);
void handle_texture(RenderDocSession& session, const std::string& rid, uint32_t mip, uint32_t layer, const std::string& out_path);
void handle_buffer(RenderDocSession& session, const std::string& rid, uint64_t offset, uint64_t size);
void handle_shader(RenderDocSession& session, uint32_t event_id, const std::string& stage);
void handle_cb(RenderDocSession& session, uint32_t event_id, const std::string& stage);
void handle_counters(RenderDocSession& session);
void handle_structured(RenderDocSession& session, uint32_t chunk_index);
void handle_mesh(RenderDocSession& session, uint32_t event_id, const std::string& out_path);
void handle_pixel(RenderDocSession& session, uint32_t event_id, uint32_t x, uint32_t y);
void handle_pickpixel(RenderDocSession& session, uint32_t event_id, uint32_t x, uint32_t y);
void handle_rt(RenderDocSession& session, uint32_t event_id, const std::string& out_path);
void handle_debugpixel(RenderDocSession& session, uint32_t event_id, uint32_t x, uint32_t y);
void handle_debugvertex(RenderDocSession& session, uint32_t event_id, uint32_t vertid);
void handle_diff(RenderDocSession& session, const std::string& path_a, const std::string& path_b);
