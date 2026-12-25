# Native KDE Frameworks 6 / Qt 6 shell of LumaPrint (lumaprint-kde).
#
# The egui application keeps building with Cargo alone; this CMake project only builds the KDE
# shell: Cargo compiles the Rust core as the static library lumaprint-ffi, CMake links it with
# Qt and KF6. Local install: scripts/install-kde-local.sh
cmake_minimum_required(VERSION 3.22)
# One version for all programs: the workspace version in Cargo.toml.
file(STRINGS "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml" LUMAPRINT_CARGO_VERSION
     REGEX "^version = \"[0-9]+\\.[0-9]+\\.[0-9]+\"" LIMIT_COUNT 1)
string(REGEX MATCH "[0-9]+\\.[0-9]+\\.[0-9]+" LUMAPRINT_CARGO_VERSION "${LUMAPRINT_CARGO_VERSION}")
project(lumaprint-kde VERSION ${LUMAPRINT_CARGO_VERSION}
        DESCRIPTION "LumaPrint fine-art print studio, native KDE Plasma shell"
        LANGUAGES CXX)
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml")

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

include(GNUInstallDirs)

if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
    set(CMAKE_BUILD_TYPE RelWithDebInfo CACHE STRING "Build type" FORCE)
    message(STATUS "No CMAKE_BUILD_TYPE given, using ${CMAKE_BUILD_TYPE}")
endif()

option(LUMAPRINT_CARGO_OFFLINE "Pass --offline to Cargo" OFF)

find_package(Qt6 6.6 REQUIRED COMPONENTS Core Gui Widgets OpenGL)
find_package(KF6XmlGui 6.0 REQUIRED)
find_package(KF6ConfigWidgets 6.0 REQUIRED)
find_package(KF6ColorScheme 6.0 REQUIRED)
find_package(KF6CoreAddons 6.0 REQUIRED)
find_package(KF6I18n 6.0 REQUIRED)
find_package(KF6WidgetsAddons 6.0 REQUIRED)
find_package(PkgConfig REQUIRED)
find_package(Threads REQUIRED)
pkg_check_modules(LCMS2 REQUIRED IMPORTED_TARGET lcms2)
pkg_check_modules(WAYLAND_CLIENT REQUIRED IMPORTED_TARGET wayland-client)

# --- Rust core: crates/ffi -> liblumaprint_ffi.a -------------------------------------------
find_program(CARGO_EXECUTABLE cargo REQUIRED)
if(CMAKE_BUILD_TYPE STREQUAL "Debug")
    set(CARGO_PROFILE_ARGS "")
    set(CARGO_TARGET_SUBDIR "debug")
else()
    set(CARGO_PROFILE_ARGS "--release")
    set(CARGO_TARGET_SUBDIR "release")
endif()
set(CARGO_EXTRA_ARGS "")
if(LUMAPRINT_CARGO_OFFLINE)
    list(APPEND CARGO_EXTRA_ARGS "--offline")
endif()

set(LUMAPRINT_CARGO_TARGET_DIR "${CMAKE_BINARY_DIR}/cargo-target")
set(LUMAPRINT_FFI_LIB "${LUMAPRINT_CARGO_TARGET_DIR}/${CARGO_TARGET_SUBDIR}/liblumaprint_ffi.a")

file(GLOB_RECURSE LUMAPRINT_RUST_SOURCES CONFIGURE_DEPENDS
    "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml"
    "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.lock"
    "${CMAKE_CURRENT_SOURCE_DIR}/crates/*.rs"
    "${CMAKE_CURRENT_SOURCE_DIR}/crates/*.toml"
)

add_custom_command(
    OUTPUT "${LUMAPRINT_FFI_LIB}"
    COMMAND "${CARGO_EXECUTABLE}" build -p lumaprint-ffi ${CARGO_PROFILE_ARGS} ${CARGO_EXTRA_ARGS}
            --target-dir "${LUMAPRINT_CARGO_TARGET_DIR}"
    DEPENDS ${LUMAPRINT_RUST_SOURCES}
    WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}"
    COMMENT "Building LumaPrint Rust core (lumaprint-ffi)…"
    USES_TERMINAL
)
add_custom_target(lumaprint_rust_ffi ALL DEPENDS "${LUMAPRINT_FFI_LIB}")

# --- Qt / KF6 shell ------------------------------------------------------------------------
add_executable(lumaprint-kde
    apps/lumaprint-kde/src/main.cpp
    apps/lumaprint-kde/src/Bridge.h
    apps/lumaprint-kde/src/Bridge.cpp
    apps/lumaprint-kde/src/Widgets.h
    apps/lumaprint-kde/src/Widgets.cpp
    apps/lumaprint-kde/src/MainWindow.h
    apps/lumaprint-kde/src/MainWindow.cpp
    apps/lumaprint-kde/src/CanvasWindow.h
    apps/lumaprint-kde/src/CanvasWindow.cpp
    apps/lumaprint-kde/src/PoolDock.h
    apps/lumaprint-kde/src/PoolDock.cpp
    apps/lumaprint-kde/src/SheetsDock.h
    apps/lumaprint-kde/src/SheetsDock.cpp
    apps/lumaprint-kde/src/FrameSizeDialog.h
    apps/lumaprint-kde/src/FrameSizeDialog.cpp
    apps/lumaprint-kde/src/PrinterPanel.h
    apps/lumaprint-kde/src/PrinterPanel.cpp
    apps/lumaprint-kde/src/LayoutIcons.h
    apps/lumaprint-kde/src/LayoutIcons.cpp
    apps/lumaprint-kde/src/ImageIcons.h
    apps/lumaprint-kde/src/ImageIcons.cpp
    apps/lumaprint-kde/src/LayoutPanel.h
    apps/lumaprint-kde/src/LayoutPanel.cpp
    apps/lumaprint-kde/src/ColorPanel.h
    apps/lumaprint-kde/src/ColorPanel.cpp
    apps/lumaprint-kde/src/OutputPanel.h
    apps/lumaprint-kde/src/OutputPanel.cpp
    apps/lumaprint-kde/src/CropDialog.h
    apps/lumaprint-kde/src/CropDialog.cpp
    apps/lumaprint-kde/src/TemplateStudioDialog.h
    apps/lumaprint-kde/src/TemplateStudioDialog.cpp
    apps/lumaprint-kde/resources/lumaprint-kde.qrc
)
add_dependencies(lumaprint-kde lumaprint_rust_ffi)
target_include_directories(lumaprint-kde PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/crates/ffi/include"
    "${CMAKE_CURRENT_SOURCE_DIR}/apps/lumaprint-kde/src"
)
target_compile_definitions(lumaprint-kde PRIVATE
    LUMAPRINT_VERSION="${PROJECT_VERSION}"
)
target_compile_options(lumaprint-kde PRIVATE -Wall -Wextra -Wpedantic)
target_link_libraries(lumaprint-kde PRIVATE
    "${LUMAPRINT_FFI_LIB}"
    Qt6::Core Qt6::Gui Qt6::Widgets Qt6::OpenGL
    KF6::XmlGui KF6::ConfigWidgets KF6::ColorScheme KF6::CoreAddons KF6::I18n KF6::WidgetsAddons
    PkgConfig::LCMS2 PkgConfig::WAYLAND_CLIENT ${CMAKE_DL_LIBS} Threads::Threads m
)

# Colour schemes made from the egui themes (kept in sync by a lumaprint-ui-kit test). The
# binary finds them in share/lumaprint-kde next to it (build tree) or above it (installed).
file(GLOB LUMAPRINT_COLOR_SCHEMES CONFIGURE_DEPENDS
     "${CMAKE_CURRENT_SOURCE_DIR}/apps/lumaprint-kde/resources/color-schemes/*.colors")
foreach(scheme IN LISTS LUMAPRINT_COLOR_SCHEMES)
    get_filename_component(scheme_name "${scheme}" NAME)
    configure_file("${scheme}" "${CMAKE_BINARY_DIR}/share/lumaprint-kde/color-schemes/${scheme_name}" COPYONLY)
endforeach()
install(FILES ${LUMAPRINT_COLOR_SCHEMES} DESTINATION "${CMAKE_INSTALL_DATADIR}/lumaprint-kde/color-schemes")

install(TARGETS lumaprint-kde RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}")
install(FILES apps/lumaprint-kde/resources/de.colorcube.lumaprint-kde.desktop
        DESTINATION "${CMAKE_INSTALL_DATADIR}/applications")
install(FILES share/icons/hicolor/scalable/apps/de.colorcube.lumaprint.svg
        DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps")
