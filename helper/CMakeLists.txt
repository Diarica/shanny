cmake_minimum_required(VERSION 3.20)
project(shanny-helper VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# ─── 源文件 ────────────────────────────────────────────────────────
add_executable(shanny-helper
    src/main.cpp
    src/renderdoc_wrapper.cpp
    src/commands/info.cpp
    src/commands/commands.cpp
)

target_include_directories(shanny-helper PRIVATE src)

# ─── nlohmann/json（single header）────────────────────────────────
include(FetchContent)
FetchContent_Declare(
    nlohmann_json
    GIT_REPOSITORY https://github.com/nlohmann/json.git
    GIT_TAG v3.11.3
)
FetchContent_MakeAvailable(nlohmann_json)
target_include_directories(shanny-helper PRIVATE "${nlohmann_json_SOURCE_DIR}/include")

# ─── RenderDoc SDK 查找────────────────────────────────────────────
# 优先找 helper/include/renderdoc/ (通过 download_sdk.sh 下载)
set(RENDERDOC_LOCAL_INCLUDE "${CMAKE_CURRENT_SOURCE_DIR}/include/renderdoc")
if(EXISTS "${RENDERDOC_LOCAL_INCLUDE}/renderdoc_replay.h")
    message(STATUS "RenderDoc headers: ${RENDERDOC_LOCAL_INCLUDE}")
    target_include_directories(shanny-helper PRIVATE "${RENDERDOC_LOCAL_INCLUDE}")
    # RenderDoc SDK 需要平台宏定义
    target_compile_definitions(shanny-helper PRIVATE RENDERDOC_PLATFORM_WIN32)
else()
    message(WARNING "RenderDoc headers not found. Run: bash helper/download_sdk.sh")
    message(WARNING "Or install RenderDoc SDK and set RENDERDOC_SDK_DIR")
endif()

# 链接 renderdoc.lib (从 renderdoc.def 生成)
set(RENDERDOC_LIB "${CMAKE_CURRENT_SOURCE_DIR}/renderdoc.lib")
if(WIN32 AND EXISTS "${RENDERDOC_LIB}")
    message(STATUS "RenderDoc lib: ${RENDERDOC_LIB}")
    target_link_libraries(shanny-helper PRIVATE "${RENDERDOC_LIB}")
elseif(WIN32 AND EXISTS "C:/Program Files/RenderDoc/renderdoc.dll")
    message(STATUS "RenderDoc DLL: C:/Program Files/RenderDoc/renderdoc.dll")
    target_link_libraries(shanny-helper PRIVATE "C:/Program Files/RenderDoc/renderdoc.dll")
endif()
