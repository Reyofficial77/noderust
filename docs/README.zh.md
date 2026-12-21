<p align="center">
  <img src="../assets/node-rust-banner.png" alt="Node Rust Banner" width="560" />
</p>

# Node Rust

[English](../README.md) | [Bahasa Indonesia](README.id.md) | [Bahasa Melayu](README.ms.md) | [Tiếng Việt](README.vi.md) | **简体中文** | [Filipino](README.fil.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Español](README.es.md) | [Português](README.pt.md)

**文档：** **[CODE.md](../CODE.md)**（Node Script `.ns` 参考） · **[COMMAND.md](../COMMAND.md)**（CLI 命令参考）

**Node Rust** 是一个独立的 Rust 工作区，专注于 **3D 建模、3D 骨骼绑定（Rigging）、3D 动画/电影制作和 3D 游戏开发**，由 **Node Script (`.ns`)** 驱动并使用原生 **`.nodest`** 资产格式。

可以直接导入 **NodeLang (Python)** 的模型：

```ns
// 第一步（必需）：node import scene.ns
// 第二步：node-rust run scene.ns
import "../node-lang/examples/cube.node" from node to "out/box.nodest"
println("Hello world")
```

## 安装（通过 npm）

```sh
npm install -g @noderust/cli --foreground-scripts   # 橙色交互式配置菜单（方向键 + Enter，默认端口 7070）
node-rust setup                                     # 随时重新配置
node src-cli                                        # 终端交互式 SRC 控制面板
```

### Termux (Android)
```sh
pkg update && pkg install -y rust clang nodejs python
cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli
node-rust studio --port 7070
node src-cli
```

## 工作区结构
- `crates/nodest-format` — 纯 Rust 右手 Y 轴向上 3D 内核、骨骼绑定、CPU LBS 蒙皮、关键帧动画、电影分镜、AABB 物理与多格式导入/导出。
- `crates/node-script` — **Node Script (`.ns`)** 运行时，支持 `import ... from ... to ...`、缩进管道 `:`、`println`/`print` 和 `on_start`/`on_update(dt)`。
- `crates/node-rust-cli` — `node-rust` CLI 与支持移动端的零依赖 WebGL **Node Rust 3D Studio**（`http://127.0.0.1:7070`）。
- `crates/node-rust-src` — 桌面端 **NodeRust-SRC** 服务控制面板。
