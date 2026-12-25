#!/usr/bin/env bash
# Removes what scripts/install-kde-local.sh installed. Settings in ~/.config/lumaprint are
# shared with the egui application and stay.
set -euo pipefail

ROOT="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/.." && pwd)"
BUILD_DIR="${BUILD_DIR:-${ROOT}/target/kde-release}"
PREFIX="${PREFIX:-${HOME}/.local}"
MANIFEST="${BUILD_DIR}/install_manifest.txt"

if [[ -f "${MANIFEST}" ]]; then
    files=()
    while IFS= read -r f || [[ -n "$f" ]]; do
        [[ -n "$f" ]] && files+=("$f")
    done <"${MANIFEST}"
else
    files=(
        "${PREFIX}/bin/lumaprint-kde"
        "${PREFIX}/share/applications/de.colorcube.lumaprint-kde.desktop"
    )
fi

for f in "${files[@]}"; do
    # The icon is shared with the egui package: keep it when that is installed.
    if [[ "$f" == */icons/* ]] && [[ -f "${PREFIX}/share/applications/de.colorcube.lumaprint.desktop" ]]; then
        continue
    fi
    if [[ -e "$f" ]]; then
        rm -v -- "$f"
    fi
done

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "${PREFIX}/share/applications" >/dev/null 2>&1 || true
fi
if command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 >/dev/null 2>&1 || true
fi
echo "lumaprint-kde removed (settings in ~/.config/lumaprint were kept)."
