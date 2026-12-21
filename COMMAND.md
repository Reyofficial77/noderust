# Node Rust — Referensi Command (`COMMAND.md`)

Daftar lengkap perintah CLI **Node Rust** beserta penjelasan fungsinya.  
Setelah smart `node` wrapper terpasang (`npm install -g @noderust/cli --foreground-scripts` atau `node-rust install-shell`), perintah `node import <file.ns>`, `node <file>.ns`, dan `node run <file>.ns` otomatis diarahkan ke `node-rust`.

---

## 1. Instalasi & Konfigurasi

| Command | Fungsi |
| :--- | :--- |
| `npm install -g @noderust/cli --foreground-scripts` | Instalasi global via npm, mengunduh binary native sesuai OS dari GitHub Releases, lalu menjalankan wizard konfigurasi (port default `7070`, Enter = default). |
| `npm install -g @noderust/cli` | Instalasi global silent menggunakan nilai default (`127.0.0.1:7070`). |
| `pkg install rust clang && cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli` | Instalasi CLI-only di **Termux (Android)** (tanpa GUI X11/GTK). |
| `node-rust setup` | Menjalankan ulang wizard konfigurasi interaktif (`~/.noderust/config.json` & `~/.noderust/servers.json`). |
| `node-rust install-shell` | Memasang smart `node` wrapper terpadu ke profil shell (`bash`, `zsh`, `fish`, `powershell`, `pwsh`). |
| `node-rust install-shell --shell <nama>` | Memasang smart wrapper khusus untuk shell tertentu. |
| `node-rust shell-hook <shell>` | Menampilkan snippet smart wrapper tanpa mengubah file profil. |
| `node-rust doctor` | Memeriksa OS, arsitektur, Python bridge (untuk import `.node`), lokasi repo NodeLang, dan toolchain MinGW di Windows. |
| `node-rust --version` / `-V` | Menampilkan versi Node Rust. |

---

## 2. Import Asset & Menjalankan Node Script (`.ns`)

| Command | Fungsi |
| :--- | :--- |
| `node import <file.ns>` | **(Wajib setelah menambah/mengubah `import ... from ... to ...`)** Mematerialisasi semua directive import di `<file.ns>` menjadi file `.nodest`. |
| `node-rust import <file.ns>` | Sama seperti `node import <file.ns>`, tanpa melalui smart wrapper. |
| `node-rust import <file> from <fmt> to <out.nodest>` | Mengonversi satu file asset langsung (format `from`: `node`, `obj`, `glb`, `gltf`, `stl`, `ply`, `off`, `nodest`). |
| `node <file>.ns` | Menjalankan skrip Node Script via smart wrapper. |
| `node-rust run <file>.ns` | Menjalankan skrip `.ns` secara langsung (menampilkan ringkasan mesh, vertex, face, rig, clip, dan film). |

> **Dari NodeLang ke Node Rust:** Jika Anda punya proyek `.node`, jalankan `node migrate rust` (memerlukan `@nodelang/cli`) untuk mengompilasi seluruh file `.node` sekaligus menjadi `.nodest`.

---

## 3. Inspeksi, Ekspor & Animasi `.nodest`

| Command | Fungsi |
| :--- | :--- |
| `node-rust inspect <file.nodest>` | Menampilkan metadata, daftar mesh, status skinning, rig/bones, animation clip, film shot, dan game world dari file `.nodest`. |
| `node-rust export <in.nodest> <out>` | Mengekspor dokumen `.nodest` ke `.glb` (termasuk skins & animations), `.gltf`, `.obj` (+ `.mtl`), `.stl`, `.ply`, atau `.off`. |
| `node-rust animate <in.nodest> --clip <name> --time <sec> --out <frame.obj>` | Melakukan CPU Linear Blend Skinning (LBS) dan menyimpan satu frame pose animasi pada detik `--time`. |

---

## 4. Node Rust 3D Studio & Server Resource Control (SRC)

| Command | Fungsi |
| :--- | :--- |
| `node-rust studio` | Menyalakan **Node Rust 3D Studio** (WebGL viewer bawaan tanpa dependency eksternal) memakai host/port konfigurasi (default `http://127.0.0.1:7070`). |
| `node-rust studio --host 0.0.0.0 --port 7071 --dir ./scenes` | Menyalakan Studio dengan host, port, dan folder workspace khusus. |
| `node-rust src` / `node-rust-src` | Membuka aplikasi desktop **NodeRust-SRC** (mengelola Node Rust `7070`, NodeLang `6969`, Node.js, Vite.js, dan command kustom). |
| `node-rust src --config <servers.json>` | Membuka NodeRust-SRC GUI memakai file konfigurasi server tertentu. |
| `node src-cli` / `node-rust src-cli` | Membuka **SRC versi CLI/TUI interaktif** (navigasi **Arrow Keys**, klik **`Enter`**). Memakai TUI lengkap dari `@nodelang/cli` jika tersedia. |
| `node-rust src-cli --once` | Menampilkan 1 frame status SRC-CLI lalu keluar. |

---

## 5. Build & Pengujian Lokal (Tanpa Visual Studio di Windows)

| Command | Fungsi |
| :--- | :--- |
| `.\scripts\noderust.ps1 test` | Menjalankan `cargo test --workspace` di Windows (otomatis mengatur Scoop MinGW binutils). |
| `.\scripts\noderust.ps1 build` | Build release `node-rust.exe` dan `node-rust-src.exe` tanpa Visual Studio. |
| `.\scripts\noderust.ps1 src` | Menjalankan `NodeRust-SRC` hasil build lokal (atau double-click `scripts\NodeRust-SRC.cmd`). |
| `cargo clippy --workspace --all-targets -- -D warnings` | Memeriksa lint Clippy di seluruh workspace Rust. |
| `cargo test --workspace` | Menjalankan seluruh unit test Rust (20 test). |
| `cargo build --release --workspace` | Build release lintas platform di macOS/Linux (atau Windows dengan MinGW binutils di `PATH`). |
