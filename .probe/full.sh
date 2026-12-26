cargo test --locked --no-fail-fast -p ardia-state > out.log 2>&1; r=$?; grep -a "^error\|FAILED\|panicked\|test result\|-->\|left:\|right:" out.log; exit $r
