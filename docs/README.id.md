<p align="center">
  <img src="../assets/node-rust-banner.png" alt="Node Rust Banner" width="560" />
</p>

# Node Rust

[English](../README.md) | **Bahasa Indonesia** | [Bahasa Melayu](README.ms.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh.md) | [Filipino](README.fil.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [Português](README.pt.md)

**Dokumentasi:** **[CODE.md](../CODE.md)** (Referensi Node Script `.ns`) · **[COMMAND.md](../COMMAND.md)** (Referensi Command CLI)

**Node Rust** adalah workspace Rust mandiri untuk **Pemodelan 3D, Rigging 3D, Animasi/Film 3D, dan Game 3D**, ditenagai bahasa **Node Script (`.ns`)** dan format native **`.nodest`**.

Model dari **NodeLang (Python)** (`../node-lang`) dapat diimpor langsung ke Node Rust:

```ns
// Langkah 1 (wajib): node import scene.ns
// Langkah 2: node-rust run scene.ns
import "../node-lang/examples/cube.node" from node to "out/kotak.nodest"
println("Hello world")
```

## Instalasi (via npm)

```sh
npm install -g @noderust/cli --foreground-scripts   # menu setup oranye interaktif (arrow key + Enter, port default 7070)
node-rust setup                                     # ubah konfigurasi kapan saja
node src-cli                                        # SRC versi CLI interaktif (arrow key + Enter)
```

### Termux (Android)
```sh
pkg update && pkg install -y rust clang nodejs python
cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli
npm install -g @nodelang/cli --registry=https://registry.npmjs.org/ --foreground-scripts
node-rust studio --port 7070
node src-cli
```

## Fitur Utama
- **`crates/nodest-format`** — Kernel 3D Y-up CCW, math (`Mat4`/`Quat`), primitif, rigging hierarkis, auto-skinning, CPU LBS, keyframe animation, film sequence, fisika game AABB, ekspor `.glb`/`.gltf`/`.obj`/`.stl`/`.ply`/`.off`/`.nodest`, dan bridge impor `.node`.
- **`crates/node-script`** — Runtime Node Script (`.ns`) dengan `import ... from ... to ...`, pipeline `:`, `->`/`|>`, `println`/`print`, serta hook `on_start`/`on_update(dt)`.
- **`crates/node-rust-cli`** — CLI `node-rust` & WebGL **Node Rust 3D Studio** responsif mobile (`http://127.0.0.1:7070`).
- **`crates/node-rust-src`** — Panel desktop **NodeRust-SRC** untuk mengelola server Node Rust (`7070`), NodeLang (`6969`), Node.js, Vite.js, dan custom server.
