#!/usr/bin/env bash
set -euo pipefail
usage="run.sh PART OUT [compare|moves]   or   run.sh replay SEED[,SEED...] [compare|moves]"
here=$(cd "$(dirname "$0")" && pwd); first=${1:?$usage}; second=${2:?$usage}; steps=${3:-compare}
[ -f "$here/$steps.rs" ] || { echo "$usage" >&2; exit 2; }
cd "$here/../.."
lib=crates/ardia-sync/src/lib.rs; test=crates/ardia-sync/src/pin_key_compare.rs
keep=$(mktemp); cp "$lib" "$keep"; trap 'cp "$keep" "$lib"; rm -f "$test" "$keep"' EXIT
{ printf '#![allow(warnings, clippy::all)]\n'; cat "$here"/{base,steps,rule,"$steps",replay}.rs; } > "$test"
printf '#[cfg(test)]\nmod pin_key_compare;\n' >> "$lib"
if [ "$first" = replay ]; then
  KP_SEEDS=$second cargo test --locked -p ardia-sync --lib -- kp_replay --nocapture | grep -a '^KP D'
else
  KP_PART=$first cargo test --locked -p ardia-sync --lib -- kp_diff
  mkdir -p "$(dirname "$second")"; cp /tmp/kp/out.txt "$second"
fi
