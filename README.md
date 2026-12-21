<p align="center">
  <img src="assets/node-rust-banner.png" alt="Node Rust Banner" width="560" />
</p>

# Node Rust

📚 **Documentation:** **[CODE.md](CODE.md)** (Referensi Sintaks & Fungsi Node Script `.ns`) · **[COMMAND.md](COMMAND.md)** (Referensi Command CLI)

**Node Rust** is a standalone Rust workspace for **3D Modeling, 3D Rigging, 3D Animation/Film, and 3D Games**, powered by **Node Script (`.ns`)** as its backend language and the native **`.nodest`** asset/scene format.

It lives in a separate directory from **NodeLang (Python)** (`../node-lang`), which stays focused on lightweight procedural 3D modeling with code (`.node`). Models from NodeLang can be imported directly into Node Rust:

```ns
// Step 1 (wajib): node import scene.ns
// Step 2: node-rust run scene.ns
import "../node-lang/examples/cube.node" from node to "out/kotak.nodest"
```

## Installation (via npm)

### Interactive Install (Recommended, all OSes)
```sh
npm install -g @noderust/cli --foreground-scripts
```
During installation, the prebuilt binary for your OS (Windows / Linux / macOS) is downloaded from GitHub Releases and you can configure defaults (**press Enter to keep defaults**):
- **Studio Port** (default: `7070`)
- **Bind Host** (default: `127.0.0.1`)
- **Default export format** (default: `nodest`)
- **Default workspace directory** (default: active folder)
- **Install smart `node` shell wrapper** (default: `Y`)

Configuration is saved to `~/.noderust/config.json` and synced to `~/.noderust/servers.json`.

### Silent Install & Reconfigure
```sh
npm install -g @noderust/cli   # silent install using defaults (port 7070)
node-rust setup                # reconfigure interactively anytime
node src-cli                   # interactive terminal SRC (arrow keys + Enter)
```

> **Tip (with NodeLang):** Install `npm install -g @nodelang/cli` alongside `@noderust/cli` to migrate entire `.node` projects with `node migrate rust` and use the full arrow-key `node src-cli` TUI.

## Workspace Structure

- `crates/nodest-format` — Pure-Rust right-handed Y-up 3D kernel, math (`Mat4`/`Quat`), primitives, hierarchical rigging, auto-skinning, CPU Linear Blend Skinning (LBS), keyframe animations, film shot sequences, AABB rigid-body game physics, `.nodest` I/O, multi-format exporters (including rigged+animated `.glb`/`.gltf`), and importers (including the `.node` Python bridge).
- `crates/node-script` — Lexer, parser, and runtime for **Node Script (`.ns`)** with `import ... from ... to ...`, indented `:` pipelines, `->`/`|>` pipes, functions, loops, rigging/animation/film/game built-ins, and `on_start` / `on_update(dt)` hooks.
- `crates/node-rust-cli` — `node-rust` CLI and built-in zero-dependency WebGL **Node Rust 3D Studio** (`http://127.0.0.1:7070`).
- `crates/node-rust-src` — **Node Rust Server Resource Control (SRC)** classic desktop control panel (`eframe`/`egui`) to manage Node Rust Studio (`7070`), NodeLang Studio (`6969`), Node.js, Vite.js, and custom servers with one click.

## Building Without Visual Studio (Windows)

Node Rust compiles, tests, and builds **both `node-rust.exe` and `node-rust-src.exe`** locally on Windows **without Visual Studio** using `stable-x86_64-pc-windows-gnu` and Scoop MinGW binutils (`x86_64-w64-mingw32\bin`, appended to `PATH` automatically by `scripts/noderust.ps1` so `as.exe`/`dlltool.exe` work without shadowing rustup's self-contained linker):

```powershell
.\scripts\noderust.ps1 test
.\scripts\noderust.ps1 build
.\scripts\noderust.ps1 src    # or double-click scripts\NodeRust-SRC.cmd
```

Or run `cargo` directly once MinGW-w64 is on `PATH`.

## Quick Start

```powershell
.\target\release\node-rust.exe doctor
.\target\release\node-rust.exe import examples\01_import_from_nodelang.ns
.\target\release\node-rust.exe run examples\01_import_from_nodelang.ns
.\target\release\node-rust.exe import "..\node-lang\examples\cube.node" from node to out\kotak.nodest
.\target\release\node-rust.exe inspect out\kotak.nodest
.\target\release\node-rust.exe run examples\02_rigged_character.ns
.\target\release\node-rust.exe run examples\03_film_scene.ns
.\target\release\node-rust.exe run examples\04_mini_game.ns
.\target\release\node-rust.exe animate out\character.nodest --clip wave --time 0.5 --out out\character_frame.obj
.\target\release\node-rust.exe studio --port 7070
```

## Node Script (`.ns`) Import Syntax (Two-Step)

```ns
import "cube.node" from node to "kotak.nodest"
import kotak.obj from obj to kotak.nodest
create mesh = import kotak.obj from obj to out/kotak.nodest
```

After adding or updating any `import ... from ... to ...` line in a `.ns` file, you **must** materialize the `.nodest` asset first:

```sh
node import scene.ns          # or: node-rust import scene.ns
node-rust run scene.ns        # loads the generated .nodest asset
```

Supported `from` formats: `node` (NodeLang `.node`), `obj`, `glb`, `gltf`, `stl`, `ply`, `off`, `nodest`.
Supported export targets: `.nodest`, `.glb` (with rigged skins & keyframe animations), `.gltf`, `.obj` (+ `.mtl`), `.stl`, `.ply`, `.off`.
