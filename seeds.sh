set -uo pipefail
[ $3 = base ] && cp -r b/src/. crates/ardia-state/src/
cargo test --locked -p ardia-state --test integration --no-run 2>&1 | tail -2
bin=$(ls -t $(find "$PWD/target/debug" -type f -executable -name "integration-*") | head -1); "$bin" --list | tail -1 || exit 1
cd crates/ardia-state
for s in $(seq $1 $2); do echo $s; done | xargs -P4 -I{} sh -c 'ARDIA_STATE_CASES=20000 PROPTEST_RNG_SEED={} PROPTEST_DISABLE_FAILURE_PERSISTENCE=1 '$bin' action_sequences  > /tmp/s{}.txt 2>&1; echo "SEED {} exit $? $(grep -a "^test result" /tmp/s{}.txt)"; grep -a "FAILED$\|minimal failing\|panicked\|sits\|is in group" /tmp/s{}.txt | head -6 | cut -c1-400'
