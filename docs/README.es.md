<p align="center">
  <img src="../assets/node-rust-banner.png" alt="Node Rust Banner" width="560" />
</p>

# Node Rust

[English](../README.md) | [Bahasa Indonesia](README.id.md) | [Bahasa Melayu](README.ms.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh.md) | [Filipino](README.fil.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | **Español** | [Português](README.pt.md)

**Documentación:** **[CODE.md](../CODE.md)** (Referencia de Node Script `.ns`) · **[COMMAND.md](../COMMAND.md)** (Referencia de comandos CLI)

**Node Rust** es un workspace independiente en Rust para **Modelado 3D, Rigging 3D, Animación/Cine 3D y Juegos 3D**, impulsado por **Node Script (`.ns`)** y el formato nativo **`.nodest`**.

Puedes importar modelos directamente desde **NodeLang (Python)**:

```ns
// Paso 1 (obligatorio): node import scene.ns
// Paso 2: node-rust run scene.ns
import "../node-lang/examples/cube.node" from node to "out/box.nodest"
println("Hello world")
```

## Instalación (vía npm)

```sh
npm install -g @noderust/cli --foreground-scripts   # menú interactivo naranja (flechas + Enter, puerto predeterminado 7070)
node-rust setup                                     # reconfigurar en cualquier momento
node src-cli                                        # panel SRC interactivo en terminal
```

### Termux (Android)
```sh
pkg update && pkg install -y rust clang nodejs python
cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli
node-rust studio --port 7070
node src-cli
```

## Estructura del Workspace
- `crates/nodest-format` — Kernel 3D Y-up CCW, rigging, skinning CPU LBS, animaciones, secuencias de cine, física AABB e importación/exportación multiformato.
- `crates/node-script` — Runtime de **Node Script (`.ns`)** con `import ... from ... to ...`, pipelines `:`, `println`/`print` y hooks `on_start`/`on_update(dt)`.
- `crates/node-rust-cli` — CLI `node-rust` y **Node Rust 3D Studio** WebGL adaptable a móviles (`http://127.0.0.1:7070`).
- `crates/node-rust-src` — Panel de escritorio **NodeRust-SRC** para controlar servidores locales con un clic.
