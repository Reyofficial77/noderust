#!/usr/bin/env sh
set -eu
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
if [ -x "$SCRIPT_DIR/node-rust-src" ]; then
    exec "$SCRIPT_DIR/node-rust-src" "$@"
fi
if [ -x "$REPO_ROOT/target/release/node-rust-src" ]; then
    exec "$REPO_ROOT/target/release/node-rust-src" "$@"
fi
cd "$REPO_ROOT"
exec cargo run --release -p node-rust-src -- "$@"
