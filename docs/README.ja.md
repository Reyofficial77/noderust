<p align="center">
  <img src="../assets/node-rust-banner.png" alt="Node Rust Banner" width="560" />
</p>

# Node Rust

[English](../README.md) | [Bahasa Indonesia](README.id.md) | [Bahasa Melayu](README.ms.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh.md) | [Filipino](README.fil.md) | **日本語** | [한국어](README.ko.md) | [Español](README.es.md) | [Português](README.pt.md)

**ドキュメント:** **[CODE.md](../CODE.md)** (Node Script `.ns` リファレンス) · **[COMMAND.md](../COMMAND.md)** (CLI コマンドリファレンス)

**Node Rust** は **3D モデリング、リギング、アニメーション/映像制作、3D ゲーム** のための独立した Rust ワークスペースです。バックエンド言語 **Node Script (`.ns`)** とネイティブ **`.nodest`** 形式で動作します。

**NodeLang (Python)** のモデルを直接インポートできます:

```ns
// ステップ 1 (必須): node import scene.ns
// ステップ 2: node-rust run scene.ns
import "../node-lang/examples/cube.node" from node to "out/box.nodest"
println("Hello world")
```

## インストール (npm)

```sh
npm install -g @noderust/cli --foreground-scripts   # オレンジ色の対話型セットアップメニュー（矢印キー + Enter、デフォルトポート 7070）
node-rust setup                                     # いつでも再設定可能
node src-cli                                        # ターミナル版 SRC パネル
```

### Termux (Android)
```sh
pkg update && pkg install -y rust clang nodejs python
cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli
node-rust studio --port 7070
node src-cli
```

## ワークスペース構成
- `crates/nodest-format` — Y-up CCW 3D カーネル、リギング、CPU LBS スキニング、アニメーション、映像シーケンス、AABB 物理、多形式入出力。
- `crates/node-script` — `import ... from ... to ...`、`:` パイプライン、`println`/`print`、`on_start`/`on_update(dt)` 対応の **Node Script (`.ns`)** ランタイム。
- `crates/node-rust-cli` — `node-rust` CLI とモバイル対応 WebGL **Node Rust 3D Studio** (`http://127.0.0.1:7070`)。
- `crates/node-rust-src` — デスクトップ版 **NodeRust-SRC** サーバー管理パネル。
