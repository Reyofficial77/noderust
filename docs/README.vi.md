<p align="center">
  <img src="../assets/node-rust-banner.png" alt="Node Rust Banner" width="560" />
</p>

# Node Rust

[English](../README.md) | [Bahasa Indonesia](README.id.md) | [Bahasa Melayu](README.ms.md) | **Tiếng Việt** | [简体中文](README.zh.md) | [Filipino](README.fil.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [Português](README.pt.md)

**Tài liệu:** **[CODE.md](../CODE.md)** (Tham khảo Node Script `.ns`) · **[COMMAND.md](../COMMAND.md)** (Tham khảo lệnh CLI)

**Node Rust** là workspace Rust độc lập cho **Mô hình 3D, Rigging 3D, Hoạt hình/Phim 3D và Game 3D**, chạy bằng ngôn ngữ **Node Script (`.ns`)** và định dạng gốc **`.nodest`**.

Bạn có thể nhập trực tiếp mô hình từ **NodeLang (Python)**:

```ns
// Bước 1 (bắt buộc): node import scene.ns
// Bước 2: node-rust run scene.ns
import "../node-lang/examples/cube.node" from node to "out/box.nodest"
println("Hello world")
```

## Cài đặt (qua npm)

```sh
npm install -g @noderust/cli --foreground-scripts   # menu cài đặt màu cam tương tác (phím mũi tên + Enter, cổng mặc định 7070)
node-rust setup                                     # cấu hình lại bất cứ lúc nào
node src-cli                                        # giao diện SRC tương tác trên terminal
```

### Termux (Android)
```sh
pkg update && pkg install -y rust clang nodejs python
cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli
node-rust studio --port 7070
node src-cli
```

## Cấu trúc Workspace
- `crates/nodest-format` — Nhân 3D Y-up CCW, rigging, skinning CPU LBS, keyframe animation, film sequence, vật lý AABB, xuất/nhập đa định dạng.
- `crates/node-script` — Runtime **Node Script (`.ns`)** với `import ... from ... to ...`, pipeline `:`, `println`/`print`, `on_start`/`on_update(dt)`.
- `crates/node-rust-cli` — CLI `node-rust` & WebGL **Node Rust 3D Studio** tương thích di động (`http://127.0.0.1:7070`).
- `crates/node-rust-src` — Bảng điều khiển desktop **NodeRust-SRC** quản lý server chỉ với một cú nhấp chuột.
