set default-list := true

# Start the Birdie REPL.
@repl:
    cargo run --quiet -- repl

# Run the Rust tests and validate the example fixtures.
@test:
    cargo test

# Check all native targets with Clippy.
@lint:
    cargo clippy --all-targets -- -D warnings

# Format the package.
@fmt:
    cargo fmt

# Check formatting, lint, and run tests.
@check: fmt-check lint test

# Check formatting without modifying files.
@fmt-check:
    cargo fmt --check

alias vet := lint
