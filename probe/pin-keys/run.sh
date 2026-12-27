#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); part=${1:?part number, 0 and up: each is 3000 fixed seeds}; out=${2:?file for the results}
cd "$here/../.."
lib=crates/ardia-sync/src/lib.rs; test=crates/ardia-sync/src/pin_key_compare.rs
keep=$(mktemp); cp "$lib" "$keep"; trap 'cp "$keep" "$lib"; rm -f "$test" "$keep"' EXIT
{ printf '#![allow(warnings, clippy::all)]\n'; cat "$here"/{base,steps,rule,compare}.rs; } > "$test"
printf '#[cfg(test)]\nmod pin_key_compare;\n' >> "$lib"
KP_PART=$part cargo test --locked -p ardia-sync --lib -- kp_diff
mkdir -p "$(dirname "$out")"; cp /tmp/kp/out.txt "$out"
