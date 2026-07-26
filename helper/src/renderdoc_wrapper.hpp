#pragma once

#include <string>

struct IReplayController;
struct ICaptureFile;

class RenderDocSession {
public:
    RenderDocSession();
    ~RenderDocSession();

    bool open(const std::string& path, std::string& error);
    IReplayController* controller() const { return m_ctrl; }
    bool is_open() const { return m_ctrl != nullptr; }

private:
    IReplayController* m_ctrl = nullptr;
    ICaptureFile* m_file = nullptr;
    bool m_initialised = false;
};
