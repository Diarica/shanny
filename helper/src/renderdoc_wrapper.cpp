#include "renderdoc_wrapper.hpp"
#include "renderdoc_replay.h"
#include "renderdoc_tostr.inl"
#include <cstring>
#include <string>

// Explicit specializations for types not provided by renderdoc_tostr.inl
template<>
rdcstr DoStringise<uint32_t>(const uint32_t &el) {
    return rdcstr(std::to_string(el).c_str());
}

template<>
rdcstr DoStringise<ResourceId>(const ResourceId &el) {
    // ResourceId is a wrapper around uint64_t, extract via memcpy
    uint64_t val = 0;
    static_assert(sizeof(ResourceId) == sizeof(uint64_t), "ResourceId size mismatch");
    memcpy(&val, &el, sizeof(val));
    // Format as human-readable hex, not raw number
    char buf[32];
    snprintf(buf, sizeof(buf), "ResourceId::%llu", (unsigned long long)val);
    return rdcstr(buf);
}

REPLAY_PROGRAM_MARKER()

RenderDocSession::RenderDocSession() = default;

RenderDocSession::~RenderDocSession() {
    if (m_file) {
        m_file->Shutdown();
    }
    if (m_initialised) {
        RENDERDOC_ShutdownReplay();
    }
}

bool RenderDocSession::open(const std::string& path, std::string& error) {
    if (!m_initialised) {
        GlobalEnvironment env = {};
        rdcarray<rdcstr> args;
        RENDERDOC_InitialiseReplay(env, args);
        m_initialised = true;
    }

    m_file = RENDERDOC_OpenCaptureFile();
    if (!m_file) {
        error = "Failed to create capture file handle";
        return false;
    }

    ResultDetails openResult = m_file->OpenFile(path.c_str(), "rdc", nullptr);
    if (!openResult.OK()) {
        error = "Failed to open capture: ";
        error += openResult.Message().c_str();
        m_file->Shutdown();
        m_file = nullptr;
        return false;
    }

    ReplayOptions opts = {};
    auto [result, ctrl] = m_file->OpenCapture(opts, nullptr);
    if (!result.OK() || !ctrl) {
        error = "OpenCapture failed: ";
        error += result.Message().c_str();
        return false;
    }

    m_ctrl = ctrl;
    return true;
}
