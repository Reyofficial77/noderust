#!/usr/bin/env sh
set -eu
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
cd "$REPO_ROOT"

IS_TERMUX=0
if [ -n "${TERMUX_VERSION:-}" ] || [ "$(uname -o 2>/dev/null || true)" = "Android" ]; then
    IS_TERMUX=1
fi

if [ $# -eq 0 ]; then
    exec cargo run --release --bin node-rust -- --help
elif [ "$1" = "test" ]; then
    if [ "$IS_TERMUX" -eq 1 ]; then
        exec cargo test -p nodest-format -p node-script -p node-rust-cli
    fi
    exec cargo test --workspace
elif [ "$1" = "build" ]; then
    if [ "$IS_TERMUX" -eq 1 ]; then
        exec cargo build --release -p node-rust-cli
    fi
    exec cargo build --release --workspace
else
    exec cargo run --release --bin node-rust -- "$@"
fi
