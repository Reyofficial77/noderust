<p align="center">
  <img src="../assets/node-rust-banner.png" alt="Node Rust Banner" width="560" />
</p>

# Node Rust

[English](../README.md) | [Bahasa Indonesia](README.id.md) | [Bahasa Melayu](README.ms.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh.md) | **Filipino** | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [Português](README.pt.md)

**Dokumentasyon:** **[CODE.md](../CODE.md)** (Node Script `.ns` Reference) · **[COMMAND.md](../COMMAND.md)** (CLI Command Reference)

Ang **Node Rust** ay isang hiwalay na Rust workspace para sa **3D Modeling, 3D Rigging, 3D Animation/Film, at 3D Games**, na pinapagana ng **Node Script (`.ns`)** at ng native na **`.nodest`** format.

Maaari mong i-import nang direkta ang mga modelo mula sa **NodeLang (Python)**:

```ns
// Hakbang 1 (kailangan): node import scene.ns
// Hakbang 2: node-rust run scene.ns
import "../node-lang/examples/cube.node" from node to "out/box.nodest"
println("Hello world")
```

## Pag-install (gamit ang npm)

```sh
npm install -g @noderust/cli --foreground-scripts   # orange interactive setup menu (arrow keys + Enter, default port 7070)
node-rust setup                                     # baguhin ang configuration anumang oras
node src-cli                                        # interactive terminal SRC
```

### Termux (Android)
```sh
pkg update && pkg install -y rust clang nodejs python
cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli
node-rust studio --port 7070
node src-cli
```

## Istruktura ng Workspace
- `crates/nodest-format` — Pure-Rust Y-up 3D kernel, rigging, auto-skinning, keyframe animation, film sequence, AABB physics, at multi-format exporters/importers.
- `crates/node-script` — Runtime ng **Node Script (`.ns`)** na may `import ... from ... to ...`, `:` pipelines, `println`/`print`, at `on_start`/`on_update(dt)`.
- `crates/node-rust-cli` — `node-rust` CLI at mobile-responsive WebGL **Node Rust 3D Studio** (`http://127.0.0.1:7070`).
- `crates/node-rust-src` — Desktop **NodeRust-SRC** control panel para sa one-click server management.
