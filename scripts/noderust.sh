#!/usr/bin/env sh
set -eu
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
cd "$REPO_ROOT"

if [ $# -eq 0 ]; then
    exec cargo run --release --bin node-rust -- --help
elif [ "$1" = "test" ]; then
    exec cargo test --workspace
elif [ "$1" = "build" ]; then
    exec cargo build --release --workspace
else
    exec cargo run --release --bin node-rust -- "$@"
fi
