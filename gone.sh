set -uo pipefail
cp -r toggle/src/. crates/ardia-state/src/

T=crates/ardia-state/tests/integration
sed -i 's/^fn sharing_spaces/pub fn sharing_spaces/' $T/profile_moves.rs
[ $2 = wide ] && export WIDE=1
cat s/$2.rs gone.rs > $T/action_sequences.rs
SURVEY=$3 cargo test --locked -p ardia-state --test integration probe_gone -- --nocapture 2>&1 | grep -a "GONE\|test result\|^error\|-->\|^  *|" | cut -c1-1800
