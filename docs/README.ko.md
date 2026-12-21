<p align="center">
  <img src="../assets/node-rust-banner.png" alt="Node Rust Banner" width="560" />
</p>

# Node Rust

[English](../README.md) | [Bahasa Indonesia](README.id.md) | [Bahasa Melayu](README.ms.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh.md) | [Filipino](README.fil.md) | [日本語](README.ja.md) | **한국어** | [Español](README.es.md) | [Português](README.pt.md)

**문서:** **[CODE.md](../CODE.md)** (Node Script `.ns` 레퍼런스) · **[COMMAND.md](../COMMAND.md)** (CLI 명령 레퍼런스)

**Node Rust**는 **3D 모델링, 리깅, 애니메이션/영상 제작, 3D 게임**을 위한 독립 Rust 워크스페이스이며 **Node Script (`.ns`)**와 네이티브 **`.nodest`** 포맷을 사용합니다.

**NodeLang (Python)** 모델을 바로 가져올 수 있습니다:

```ns
// 1단계 (필수): node import scene.ns
// 2단계: node-rust run scene.ns
import "../node-lang/examples/cube.node" from node to "out/box.nodest"
println("Hello world")
```

## 설치 (npm)

```sh
npm install -g @noderust/cli --foreground-scripts   # 주황색 대화형 설정 메뉴(방향키 + Enter, 기본 포트 7070)
node-rust setup                                     # 언제든지 다시 설정
node src-cli                                        # 터미널용 SRC 제어 패널
```

### Termux (Android)
```sh
pkg update && pkg install -y rust clang nodejs python
cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli
node-rust studio --port 7070
node src-cli
```

## 워크스페이스 구조
- `crates/nodest-format` — Y-up CCW 3D 커널, 리깅, CPU LBS 스키닝, 키프레임 애니메이션, 필름 시퀀스, AABB 물리 엔진 및 다중 포맷 입출력.
- `crates/node-script` — `import ... from ... to ...`, `:` 파이프라인, `println`/`print`, `on_start`/`on_update(dt)`를 지원하는 **Node Script (`.ns`)** 런타임.
- `crates/node-rust-cli` — `node-rust` CLI 및 모바일 반응형 WebGL **Node Rust 3D Studio** (`http://127.0.0.1:7070`).
- `crates/node-rust-src` — 원클릭 서버 관리를 위한 데스크톱 **NodeRust-SRC** 제어판.
