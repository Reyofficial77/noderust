# AGENTS.md — Node Rust

## Architecture & Separation
- **NodeLang (Python)** lives at `../node-lang` and focuses on procedural 3D modeling (`.node`).
- **Node Rust (Rust)** lives in this directory (`node-rust`) and focuses on **3D modeling, rigging, animation/film, and 3D games**, using **Node Script (`.ns`)** and the native **`.nodest`** format.
- `crates/node-rust-src` provides the classic desktop **Server Resource Control (SRC)** GUI (`node-rust-src`).
- Do **NOT** require Visual Studio / MSVC build tools. On Windows, append Scoop MinGW binutils (`%USERPROFILE%\scoop\apps\mingw\current\mingw64\x86_64-w64-mingw32\bin`) to `PATH` (do NOT prepend `mingw64\bin` so rustup's self-contained linker is preserved).

## Key Commands
- Test: `.\scripts\noderust.ps1 test` (Windows) or `cargo test --workspace` (Unix)
- Build: `.\scripts\noderust.ps1 build` (Windows) or `cargo build --release --workspace` (Unix)
- Launch SRC: `.\scripts\noderust.ps1 src` or `scripts\NodeRust-SRC.cmd`
- Lint: `cargo clippy --workspace --all-targets`
- Import (script, required after adding `import ... from ... to ...`): `node import <script.ns>` (or `node-rust import <script.ns>`)
- Import (single asset): `node-rust import <file> from <format> to <target.nodest>`
- Global npm CLI: `npm install -g @noderust/cli --foreground-scripts` (or `node-rust setup`)
- SRC (CLI/TUI): `node src-cli` (arrow keys + Enter)
- Studio: `node-rust studio --port 7070`
- Doctor: `node-rust doctor`

## Conventions
- Right-handed Y-up coordinates, strict outward CCW face winding.
- Preserve LF line endings in `.rs`, `.toml`, `.ns`, `.md`, `.yml`, and `.sh`.
