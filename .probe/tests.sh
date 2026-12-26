set -u; F=crates/ardia-ui/src/primitives/text_input/cutting.rs; cp $F /tmp/o.rs
cargo clippy --locked --no-deps -p ardia-ui --all-targets -- -D warnings > clippy.log 2>&1 && echo "RESULT clippy ok" || { tail -30 clippy.log; echo "RESULT clippy FAIL"; }
t(){ cargo test --locked -p ardia-ui --lib -- shift_delete a_hold_cuts_once refuse text_input:: minimal_new_tab > t.log 2>&1; grep -E '^test .*FAILED|^test result|^error' t.log | sort -u | sed "s/^/RESULT $1: /"; }
t base
m(){ sed -i "$2" $F; cmp -s $F /tmp/o.rs && echo "RESULT $1: NO-OP"; t "$1"; cp /tmp/o.rs $F; touch $F; }
m refused-looks-unselected 's/^            ShiftDelete::Refused$/            ShiftDelete::NothingSelected/'
m refused-looks-cut 's/^            ShiftDelete::Refused$/            ShiftDelete::Cut/'
m cut-forgotten 's/if \*self != Self::Cut {/if true {/'
m hold-forgotten 's/if !repeats {/if true {/'
m new-press-ignored 's/if !repeats {/if false {/'
m refused-forgotten 's/cut().max(\*self)/cut()/'
echo "RESULT MUT-END"
