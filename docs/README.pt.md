<p align="center">
  <img src="../assets/node-rust-banner.png" alt="Node Rust Banner" width="560" />
</p>

# Node Rust

[English](../README.md) | [Bahasa Indonesia](README.id.md) | [Bahasa Melayu](README.ms.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh.md) | [Filipino](README.fil.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | **Português**

**Documentação:** **[CODE.md](../CODE.md)** (Referência Node Script `.ns`) · **[COMMAND.md](../COMMAND.md)** (Referência de comandos CLI)

**Node Rust** é um workspace Rust independente para **Modelagem 3D, Rigging 3D, Animação/Cinema 3D e Jogos 3D**, movido pela linguagem **Node Script (`.ns`)** e pelo formato nativo **`.nodest`**.

Você pode importar modelos diretamente do **NodeLang (Python)**:

```ns
// Passo 1 (obrigatório): node import scene.ns
// Passo 2: node-rust run scene.ns
import "../node-lang/examples/cube.node" from node to "out/box.nodest"
println("Hello world")
```

## Instalação (via npm)

```sh
npm install -g @noderust/cli --foreground-scripts   # menu interativo laranja (setas + Enter, porta padrão 7070)
node-rust setup                                     # reconfigurar quando quiser
node src-cli                                        # painel SRC interativo no terminal
```

### Termux (Android)
```sh
pkg update && pkg install -y rust clang nodejs python
cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli
node-rust studio --port 7070
node src-cli
```

## Estrutura do Workspace
- `crates/nodest-format` — Kernel 3D Y-up CCW, rigging, skinning CPU LBS, animações keyframe, sequências de filme, física AABB e exportação/importação multiformato.
- `crates/node-script` — Runtime **Node Script (`.ns`)** com `import ... from ... to ...`, pipelines `:`, `println`/`print` e hooks `on_start`/`on_update(dt)`.
- `crates/node-rust-cli` — CLI `node-rust` e **Node Rust 3D Studio** WebGL responsivo para mobile (`http://127.0.0.1:7070`).
- `crates/node-rust-src` — Painel desktop **NodeRust-SRC** para gerenciar servidores locais com um clique.
