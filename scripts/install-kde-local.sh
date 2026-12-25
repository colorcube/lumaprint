#!/usr/bin/env bash
# Builds the native KDE shell (lumaprint-kde) in Release mode and installs it for the current
# user under ~/.local (binary, desktop entry, icon). The egui application is not touched.
#
#   scripts/install-kde-local.sh            # build + install to ~/.local
#   PREFIX=/opt/lumaprint scripts/install-kde-local.sh
#
# Needs: cmake, ninja (or make), a C++20 compiler, Qt 6.6+ and KDE Frameworks 6 development
# packages (KF6 XmlGui, ConfigWidgets, ColorScheme, CoreAddons, I18n, WidgetsAddons), lcms2
# and wayland-client development files, and the Rust toolchain.
set -euo pipefail

ROOT="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/.." && pwd)"
BUILD_DIR="${BUILD_DIR:-${ROOT}/target/kde-release}"
PREFIX="${PREFIX:-${HOME}/.local}"

generator=()
if command -v ninja >/dev/null 2>&1; then
    generator=(-G Ninja)
fi

echo "==> Configuring (${BUILD_DIR}, prefix ${PREFIX})"
cmake -S "${ROOT}" -B "${BUILD_DIR}" "${generator[@]}" \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_INSTALL_PREFIX="${PREFIX}"

echo "==> Building (Rust core + Qt shell)"
cmake --build "${BUILD_DIR}" --parallel

echo "==> Installing"
cmake --install "${BUILD_DIR}"

# Refresh the menu and icon caches so Plasma finds the new entry right away.
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "${PREFIX}/share/applications" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1 && [[ -f "${PREFIX}/share/icons/hicolor/index.theme" ]]; then
    gtk-update-icon-cache -q "${PREFIX}/share/icons/hicolor" >/dev/null 2>&1 || true
fi
if command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 >/dev/null 2>&1 || true
fi

echo
echo "Installed: ${PREFIX}/bin/lumaprint-kde"
case ":${PATH}:" in
    *":${PREFIX}/bin:"*) ;;
    *) echo "Note: ${PREFIX}/bin is not in PATH; the menu entry needs it (log in again or add it)." ;;
esac
echo "Start it from the application menu (LumaPrint (KDE)) or with: lumaprint-kde"
