#include <iostream>
#include <string>
#include <memory>
#include <nlohmann/json.hpp>

#include "renderdoc_wrapper.hpp"
#include "commands/info.hpp"
#include "commands/commands.hpp"

using json = nlohmann::json;

void print_ok(const json& data) {
    json resp = {{"ok", true}, {"data", data}};
    std::cout << resp.dump() << std::endl;
}

void print_error(const std::string& msg) {
    json resp = {{"ok", false}, {"message", msg}};
    std::cout << resp.dump() << std::endl;
}

// Usage: shanny-helper.exe <rdc-path> <command> [args...]
// Commands:
//   info
//   pipeline <eventId>
//   texture <resourceId> <mip> <layer> [outputPath]
//   buffer <resourceId> <offset> <size>
//   shader <eventId> <stage>
//   mesh <eventId> [outputPath]
//   pixel <eventId> <x> <y>
//   diff <other_rdc_path>

int main(int argc, char* argv[]) {
    if (argc < 3) {
        print_error("usage: shanny-helper <rdc-path> <command> [args...]");
        return 1;
    }

    std::string rdc_path = argv[1];
    std::string command = argv[2];

    // Lambda: open a capture session, returns nullptr on failure
    auto open_session = [&]() -> std::unique_ptr<RenderDocSession> {
        auto session = std::make_unique<RenderDocSession>();
        std::string err;
        if (!session->open(rdc_path, err)) {
            print_error(err);
            return nullptr;
        }
        return session;
    };

    if (command == "info") {
        auto session = open_session();
        if (!session) return 1;
        handle_info(*session);
        return 0;
    }

    if (command == "pipeline") {
        if (argc < 4) { print_error("usage: shanny-helper <rdc> pipeline <eventId>"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        handle_pipeline(*session, std::stoul(argv[3]));
        return 0;
    }

    if (command == "texture") {
        if (argc < 5) { print_error("usage: shanny-helper <rdc> texture <rid> <mip> <layer> [path]"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        std::string out_path = (argc > 6) ? argv[6] : "";
        handle_texture(*session, argv[3], std::stoul(argv[4]), std::stoul(argv[5]), out_path);
        return 0;
    }

    if (command == "buffer") {
        if (argc < 6) { print_error("usage: shanny-helper <rdc> buffer <rid> <offset> <size>"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        handle_buffer(*session, argv[3], std::stoull(argv[4]), std::stoull(argv[5]));
        return 0;
    }

    if (command == "shader") {
        if (argc < 5) { print_error("usage: shanny-helper <rdc> shader <eventId> <stage>"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        handle_shader(*session, std::stoul(argv[3]), argv[4]);
        return 0;
    }

    if (command == "mesh") {
        if (argc < 4) { print_error("usage: shanny-helper <rdc> mesh <eventId> [path]"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        std::string out_path = (argc > 4) ? argv[4] : "";
        handle_mesh(*session, std::stoul(argv[3]), out_path);
        return 0;
    }

    if (command == "pixel") {
        if (argc < 5) { print_error("usage: shanny-helper <rdc> pixel <eventId> <x> <y>"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        handle_pixel(*session, std::stoul(argv[3]), std::stoul(argv[4]), std::stoul(argv[5]));
        return 0;
    }

    if (command == "pickpixel") {
        if (argc < 5) { print_error("usage: shanny-helper <rdc> pickpixel <eventId> <x> <y>"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        handle_pickpixel(*session, std::stoul(argv[3]), std::stoul(argv[4]), std::stoul(argv[5]));
        return 0;
    }

    if (command == "rt") {
        if (argc < 4) { print_error("usage: shanny-helper <rdc> rt <eventId> [outputPath]"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        std::string out_path = (argc > 4) ? argv[4] : "";
        handle_rt(*session, std::stoul(argv[3]), out_path);
        return 0;
    }

    if (command == "debugpixel") {
        if (argc < 5) { print_error("usage: shanny-helper <rdc> debugpixel <eventId> <x> <y>"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        handle_debugpixel(*session, std::stoul(argv[3]), std::stoul(argv[4]), std::stoul(argv[5]));
        return 0;
    }

    if (command == "debugvertex") {
        if (argc < 5) { print_error("usage: shanny-helper <rdc> debugvertex <eventId> <vertId>"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        handle_debugvertex(*session, std::stoul(argv[3]), std::stoul(argv[4]));
        return 0;
    }

    if (command == "cb") {
        if (argc < 5) { print_error("usage: shanny-helper <rdc> cb <eventId> <stage>"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        handle_cb(*session, std::stoul(argv[3]), argv[4]);
        return 0;
    }

    if (command == "counters") {
        auto session = open_session();
        if (!session) return 1;
        handle_counters(*session);
        return 0;
    }

    if (command == "structured") {
        uint32_t chunk = (argc > 3) ? std::stoul(argv[3]) : UINT32_MAX;
        auto session = open_session();
        if (!session) return 1;
        handle_structured(*session, chunk);
        return 0;
    }

    if (command == "diff") {
        if (argc < 4) { print_error("usage: shanny-helper <rdc> diff <other-rdc-path>"); return 1; }
        auto session = open_session();
        if (!session) return 1;
        handle_diff(*session, rdc_path, argv[3]);
        return 0;
    }

    print_error("unknown command: " + command);
    return 1;
}
