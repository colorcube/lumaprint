#!/usr/bin/env bash
# Compiles single C++ files of the KDE shell with -fsyntax-only, using the flags CMake wrote
# into target/kde/compile_commands.json (run `cmake -S . -B target/kde -G Ninja` once).
# Safe to run in parallel with other checks: nothing is written to the build directory.
#   scripts/kde-syntax-check.sh apps/lumaprint-kde/src/LayoutPanel.cpp [more.cpp …]
set -euo pipefail
ROOT="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/.." && pwd)"
DB="${ROOT}/target/kde/compile_commands.json"
[[ -f "$DB" ]] || { echo "missing $DB (configure target/kde first)" >&2; exit 2; }
status=0
for f in "$@"; do
  abs="$(readlink -f "$f")"
  cmd="$(python3 - "$DB" "$abs" <<'PY'
import json, shlex, sys
db, f = sys.argv[1], sys.argv[2]
for e in json.load(open(db)):
    if e["file"] == f:
        args = shlex.split(e["command"])
        out, skip = [], False
        for a in args:
            if skip: skip = False; continue
            if a == "-o": skip = True; continue
            if a == "-c": continue
            out.append(a)
        out += ["-fsyntax-only", "-c"] if False else ["-fsyntax-only"]
        print(e["directory"] + "\n" + shlex.join(out))
        break
PY
)"
  if [[ -z "$cmd" ]]; then echo "$f not in compile_commands.json" >&2; status=1; continue; fi
  dir="$(head -1 <<<"$cmd")"; line="$(tail -1 <<<"$cmd")"
  (cd "$dir" && eval "$line") || status=1
done
exit $status
