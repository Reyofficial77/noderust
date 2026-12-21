<p align="center">
  <img src="../assets/node-rust-banner.png" alt="Node Rust Banner" width="560" />
</p>

# Node Rust

[English](../README.md) | [Bahasa Indonesia](README.id.md) | **Bahasa Melayu** | [Tiếng Việt](README.vi.md) | [简体中文](README.zh.md) | [Filipino](README.fil.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [Português](README.pt.md)

**Dokumentasi:** **[CODE.md](../CODE.md)** (Rujukan Node Script `.ns`) · **[COMMAND.md](../COMMAND.md)** (Rujukan Arahan CLI)

**Node Rust** ialah ruang kerja Rust berasingan untuk **Pemodelan 3D, Rigging 3D, Animasi/Filem 3D, dan Permainan 3D**, dikuasakan oleh **Node Script (`.ns`)** dan format asli **`.nodest`**.

Model daripada **NodeLang (Python)** (`../node-lang`) boleh diimport terus ke Node Rust:

```ns
// Langkah 1 (wajib): node import scene.ns
// Langkah 2: node-rust run scene.ns
import "../node-lang/examples/cube.node" from node to "out/kotak.nodest"
println("Hello world")
```

## Pemasangan (melalui npm)

```sh
npm install -g @noderust/cli --foreground-scripts   # menu tetapan oren interaktif (kekunci anak panah + Enter, port lalai 7070)
node-rust setup                                     # ubah tetapan bila-bila masa
node src-cli                                        # SRC versi CLI interaktif
```

### Termux (Android)
```sh
pkg update && pkg install -y rust clang nodejs python
cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli
node-rust studio --port 7070
node src-cli
```

## Struktur Ruang Kerja
- `crates/nodest-format` — Kernel 3D Y-up CCW, math, primitif, rigging, auto-skinning, animasi keyframe, filem, fizik AABB, dan eksport/import pelbagai format.
- `crates/node-script` — Runtime **Node Script (`.ns`)** dengan `import ... from ... to ...`, saluran paip `:`, `println`/`print`, serta hook `on_start`/`on_update(dt)`.
- `crates/node-rust-cli` — CLI `node-rust` & WebGL **Node Rust 3D Studio** mesra mudah alih (`http://127.0.0.1:7070`).
- `crates/node-rust-src` — Panel desktop **NodeRust-SRC** untuk mengurus pelayan tempatan dengan satu klik.
