cmake_minimum_required(VERSION 3.16)
project(desk_panel LANGUAGES C CXX)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

option(DESK_PANEL_STATIC "Link statico del binario Linux ARM per portabilita' totale" OFF)

set(LV_CONF_BUILD_DISABLE_THORVG_INTERNAL ON CACHE BOOL "" FORCE)
set(LV_CONF_BUILD_DISABLE_EXAMPLES ON CACHE BOOL "" FORCE)
set(LV_CONF_BUILD_DISABLE_DEMOS ON CACHE BOOL "" FORCE)
set(LV_CONF_PATH "${CMAKE_CURRENT_SOURCE_DIR}/lv_conf.h" CACHE STRING "" FORCE)

add_subdirectory(lib/lvgl)

set(APP_SOURCES
    src/main.c
    src/drm_disp.c
    src/fw_ota.c
    src/protocol.c
    src/net_rx.c
    src/settings.c
    src/ui_i18n.c
    src/ui_theme.c
    src/ui_cover.c
    src/ui_shell.c
    src/ui_home.c
    src/assets/inter_fonts_data.c
    src/assets/icons_data.c
)

add_executable(desk_panel ${APP_SOURCES})

target_include_directories(desk_panel PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}
    ${CMAKE_CURRENT_SOURCE_DIR}/src
    ${CMAKE_CURRENT_SOURCE_DIR}/src/assets
)

target_compile_options(desk_panel PRIVATE -Wall -Wextra -Wno-unused-parameter -O2)

if(WIN32)
    target_link_libraries(desk_panel PRIVATE lvgl ws2_32 gdi32 user32 imm32 winmm)
else()
    enable_language(ASM)
    find_package(Threads REQUIRED)
    target_link_libraries(desk_panel PRIVATE lvgl Threads::Threads m)
    target_link_options(desk_panel PRIVATE -Wl,-z,noexecstack)
    if(DESK_PANEL_STATIC)
        target_link_options(desk_panel PRIVATE -static)
    endif()
    if(DESK_PANEL_USE_DRM)
        target_compile_definitions(desk_panel PUBLIC DESK_PANEL_USE_DRM=1)
        target_compile_definitions(lvgl PUBLIC DESK_PANEL_USE_DRM=1)
        find_package(PkgConfig REQUIRED)
        pkg_check_modules(DRM REQUIRED libdrm)
        target_include_directories(lvgl PUBLIC ${DRM_INCLUDE_DIRS})
        target_link_libraries(desk_panel PRIVATE ${DRM_LIBRARIES})
    endif()
endif()
