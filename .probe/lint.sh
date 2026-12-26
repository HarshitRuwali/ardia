rustup component add clippy rustfmt >/dev/null 2>&1; cargo fmt --check -p ardia-state; f=$?; cargo clippy --locked --no-deps -p ardia-state --all-targets -- -D warnings; exit $((f+$?))
