# Node Rust — Referensi Kode Node Script (`CODE.md`)

Panduan lengkap sintaks dan seluruh fungsi bawaan **Node Script (`.ns`)** beserta contoh penggunaannya untuk **3D Modeling, Rigging, Animation/Film, dan 3D Game**.  
Sistem koordinat: **right-handed, Y-up**, winding sisi keluar **CCW**, format native **`.nodest` v1**.

---

## 1. Alur Import Wajib 2 Langkah (`import ... from ... to ...`)

Node Script mendukung import model 3D eksternal (termasuk file `.node` dari **NodeLang**) langsung menjadi asset `.nodest`.

```ns
// Statement mandiri (otomatis membuat variabel dari nama file, mis. `kotak`)
import "cube.node" from node to "kotak.nodest"

// Bentuk ekspresi (langsung diikat ke variabel pilihan sendiri)
create k = import "../node-lang/examples/cube.node" from node to "out/kotak.nodest"
```

> **Wajib:** Setiap kali menambah atau mengubah baris `import ... from ... to ...` di file `.ns`, jalankan **`node import <file.ns>`** (atau `node-rust import <file.ns>`) terlebih dahulu sebelum menjalankan `node-rust run <file.ns>`. Jika belum di-import, runtime akan menolak berjalan dan menampilkan perintah `node import` yang harus dijalankan.

```sh
node import scene.ns      # Langkah 1: materialisasi asset .nodest
node-rust run scene.ns    # Langkah 2: jalankan skrip .ns
```

Format `from` yang didukung: **`node`** (NodeLang `.node`), **`obj`**, **`glb`**, **`gltf`**, **`stl`**, **`ply`**, **`off`**, **`nodest`**.

---

## 2. Dasar Sintaks Node Script

| Fitur | Contoh | Penjelasan |
| :--- | :--- | :--- |
| Deklarasi | `create hero = cube(1)` / `let hero = cube(1)` | `create` adalah gaya utama. |
| Pipeline indentasi (`:`) | `cube(2):\n    move(0, 1, 0)` | Hasil menjadi argumen pertama setiap baris di bawahnya. |
| Pipeline inline | `cube(2) -> move(0, 1, 0) \|> color("#F5CD30")` | Operator `->` dan `\|>` juga didukung. |
| Fungsi | `fn buat_blok(w = 1.0) { return cube(w) }` | Parameter default harus paling akhir. |
| Percabangan | `if a > 0 { ... } else if a == 0 { ... } else { ... }` | Wajib kurung kurawal `{ ... }`. |
| Loop | `for i in 0..5 { ... }` / `for i in 0..=5 { ... }` | Juga mendukung `for item in list { ... }`. |
| Game lifecycle hooks | `on_start { ... }` & `on_update(dt) { ... }` | Dieksekusi otomatis saat `simulate(...)` dipanggil. |
| Komentar | `// baris`, `# baris`, `/* blok */` | Sama seperti NodeLang. |

---

## 3. 3D Primitives

| Fungsi | Parameter | Penjelasan |
| :--- | :--- | :--- |
| `cube` | `(size = 1.0)` atau `(width, height, depth)` | Kubus/balok berpusat di origin. |
| `sphere` | `(radius = 1.0, segments = 16, rings = 12)` | Bola UV sphere. |
| `cylinder` | `(radius = 1.0, height = 2.0, segments = 24, radius_top = null)` | Tabung (atau kerucut jika `radius_top: 0`). |
| `cone` | `(radius = 1.0, height = 2.0, segments = 24)` | Kerucut menghadap `+Y`. |
| `pyramid` | `(base = 1.0, height = 1.0, sides = 4)` | Limas. |
| `plane` | `(width = 1.0, depth = 1.0, subdivisions = 1)` | Bidang XZ pada `y = 0`. |
| `capsule` | `(radius = 0.5, height = 1.0, segments = 16, rings = 6)` | Kapsul (ideal untuk lengan/kaki karakter & collider). |
| `torus` | `(major = 1.5, minor = 0.4, segments = 24, tube_segments = 12)` | Donat / cincin 3D. |

```ns
create badan = capsule(0.35, 1.2, 16, 6)
create cincin = torus(major: 1.5, minor: 0.25, segments: 32, tube_segments: 12)
```

---

## 4. Transformasi, Styling & Komposisi

| Fungsi | Parameter | Penjelasan |
| :--- | :--- | :--- |
| `move` / `translate` | `(mesh, x = 0, y = 0, z = 0)` | Geser posisi mesh. |
| `rotate` | `(mesh, x = 0, y = 0, z = 0)` | Putar dalam derajat (`Rx → Ry → Rz`). |
| `scale` | `(mesh, x = 1, y = null, z = null)` | Skala seragam atau per-sumbu (skala negatif membalik winding). |
| `color` | `(mesh, "#RRGGBB" \| r, g, b)` | Warna hex, nama warna, atau RGB `0..1` / `0..255`. |
| `material` | `(mesh, path, scale = 1.0, repeat_x = null, repeat_y = null)` | Menerapkan tekstur gambar pada mesh. |
| `name` | `(mesh, label)` | Memberi nama part mesh. |
| `merge` | `(...items)` | Menggabungkan beberapa `Mesh` atau list `Mesh`. |
| `info` | `(value)` | Mencatat ringkasan objek ke log output dan mengembalikan nilai tersebut. |
| `load` | `(filename)` | Memuat asset 3D langsung (format otomatis: `.nodest`, `.obj`, `.glb`, `.gltf`, `.stl`, `.ply`, `.off`). |

---

## 5. 3D Rigging & Skinning

| Fungsi | Parameter | Penjelasan |
| :--- | :--- | :--- |
| `rig` | `(name = "rig")` | Membuat objek skeleton (`Rig`) baru. |
| `add_bone` | `(rig, name, parent, x = 0, y = 0, z = 0, length = 1.0)` | Menambah tulang; `parent = null` untuk root bone. |
| `bind_rig` | `(mesh, rig)` | Auto-skinning: mengikat setiap vertex ke tulang terdekat dengan bobot ternormalisasi. |
| `pose_bone` | `(mesh, rig, bone, rx = 0, ry = 0, rz = 0)` | Memutar satu tulang (derajat) dan mendeformasi mesh via CPU LBS. |
| `deform` | `(mesh, rig, clip, time = 0.0)` | Mendeformasi mesh sesuai pose `AnimationClip` pada detik `time`. |

```ns
create skel = rig("hero_rig"):
    add_bone("hips", null, 0, 1.6, 0, 0.6)
    add_bone("spine", "hips", 0, 0.8, 0, 1.0)
    add_bone("arm_r", "spine", 0.98, 0.6, 0, 1.1)

create hero = bind_rig(body, skel)
```

---

## 6. 3D Animation & Film

| Fungsi | Parameter | Penjelasan |
| :--- | :--- | :--- |
| `clip` | `(name = "clip", fps = 30.0, duration = 2.0, looping = true)` | Membuat klip animasi keyframe. |
| `keyframe` | `(clip, target, prop, time, x = 0, y = 0, z = 0, interp = "linear")` | Menambah keyframe. `prop`: `"position"`/`"pos"`, `"rotation"`/`"rot"`, `"scale"`/`"scl"`, `"fov"`. `interp`: `"linear"`, `"smooth"`, `"step"`. |
| `film` | `(name = "film", fps = 24.0)` | Membuat urutan film (`FilmSequence`). |
| `add_shot` | `(film, name, camera, start = 0.0, end = start + 3.0, transition = "cut")` | Menambah shot kamera ke timeline film. |

```ns
create wave = clip("wave", fps: 30, duration: 2.0, looping: true):
    keyframe("arm_r", "rotation", 0.0, 0, 0, 0, "smooth")
    keyframe("arm_r", "rotation", 1.0, 0, 0, 65, "smooth")
    keyframe("arm_r", "rotation", 2.0, 0, 0, 0, "smooth")

create intro = film("intro", fps: 24):
    add_shot("Wide", "main_cam", 0.0, 2.5, "cut")
    add_shot("CloseUp", "hero_cam", 2.5, 5.0, "fade")
```

---

## 7. 3D Game World & Physics

| Fungsi | Parameter | Penjelasan |
| :--- | :--- | :--- |
| `world` | `(name = "world", gravity = -9.81)` | Membuat dunia game dengan gravitasi sumbu Y. |
| `spawn` | `(world, name, mesh, x, y, z, body = "static", mass = 1.0, rig = null)` | Menempatkan entitas (`"static"`, `"dynamic"`, `"kinematic"`) dengan collider AABB otomatis. |
| `set_pos` | `(world, name, x, y, z)` | Mengubah posisi entitas. |
| `get_pos` | `(world, name)` | Mengembalikan `[x, y, z]` posisi entitas saat ini. |
| `set_rot` | `(world, name, rx, ry, rz)` | Mengubah rotasi entitas (derajat). |
| `set_vel` | `(world, name, vx, vy, vz)` | Mengubah kecepatan rigid body. |
| `add_camera` | `(world, name, x, y, z, tx, ty, tz, fov = 60.0)` | Menambahkan kamera menghadap target `(tx, ty, tz)`. |
| `add_light` | `(world, name, kind = "directional", x, y, z, intensity = 1.0)` | Menambahkan sumber cahaya ke world. |
| `step_physics` | `(world, dt = 1/60)` | Menjalankan 1 langkah simulasi fisika. |
| `simulate` | `(world, seconds = 1.0, fps = 60.0)` | Menjalankan `on_start`, lalu simulasi fisika + `on_update(dt)` sebanyak `seconds * fps` langkah. |

```ns
create w = world("arena", gravity: -9.81):
    spawn("floor", plane(20, 20), 0, 0, 0, "static")
    spawn("crate", cube(1), 0, 4, 0, "dynamic", 2.0)
    add_camera("main_cam", 5, 4, 8, 0, 1, 0, 60)
    add_light("sun", "directional", 5, 10, 5, 1.2)

on_start {
    print("Game started!")
}
on_update(dt) {
    // dijalankan setiap frame simulasi
}

w = simulate(w, 2.0, fps: 60)
```

---

## 8. Packaging Dokumen & Ekspor

| Fungsi | Parameter | Penjelasan |
| :--- | :--- | :--- |
| `document` | `(...items)` atau named `meshes:`, `rig:`, `rigs:`, `clip:`, `clips:`, `film:`, `world:` | Menggabungkan mesh, rig, animasi, film, dan world menjadi satu `NodestDocument`. |
| `export` / `save_nodest` | `(target, filename = "output.nodest")` | Menyimpan dokumen/mesh/world ke `.nodest`, `.glb` (termasuk skinning & animasi!), `.gltf`, `.obj` (+ `.mtl`), `.stl`, `.ply`, atau `.off`. |

```ns
document(hero, skel, wave, intro, w):
    export("out/scene.nodest")
    export("out/scene.glb")
```

---

## 9. Matematika, Konstanta & Utilitas

- **Konstanta:** `PI`, `pi`, `TAU`.
- **Matematika:** `sin(x)`, `cos(x)`, `tan(x)`, `sqrt(x)`, `abs(x)`, `floor(x)`, `ceil(x)`, `round(x)`, `pow(base, exp)`, `rad(deg)`, `deg(rad)`, `min(...)`, `max(...)`.
- **Utilitas:** `print(...)`, `println("Hello world")`, `str(x)`, `int(x)`, `float(x)`, `len(x)`, `push(list, item)`, `range(start, end, step = 1)`.
