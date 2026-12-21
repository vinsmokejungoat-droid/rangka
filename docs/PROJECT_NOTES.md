# Project Notes — Rangka Engine

Versi online (sumber utama): https://claude.ai/artifact/DurZ8B9jWjqiEwbKngDCr2 · diekspor 21 Desember 2026

## Visi dan prinsip

**Rangka** adalah game engine 3D umum yang ditulis sepenuhnya dengan Rust. Fokus pertamanya game isometrik 2.5D, lalu bertahap melebar ke game third-person, area terbuka, dan akhirnya dunia terbuka. Grafiknya bagus tapi hemat GPU dan RAM, editornya bergaya Unity, dan semuanya dikerjakan sambil belajar Rust dari nol.

**Nama:** “rangka” berarti kerangka, yaitu fondasi tempat sebuah game dibangun. Tagline untuk README berbahasa Inggris: *Rangka — a 3D game engine written in Rust*. Semua crate memakai awalan `rangka_`.

**Game yang ingin didukung:** ARPG isometrik (prioritas utama, seperti Diablo dan Path of Exile), tactical RPG, RTS, tower defense, RPG top-down, platformer, game 3D sederhana, serta (jangka panjang) game third-person dan dunia terbuka.

**Platform:** editor jalan di Windows dan Linux. Game hasil build jalan di Windows, Linux, Android, dan iOS.

**Prinsip kerja:**

1. Setiap tahap harus menghasilkan sesuatu yang bisa dilihat di layar.
2. Engine dulu, editor belakangan. Editor dibangun setelah renderer dan scene jalan.
3. Satu bahasa saja: Rust, untuk engine, editor, maupun gameplay.
4. Editor hanya berperan sebagai “remote control”. Engine tidak boleh tahu apa pun soal UI editor.
5. Mulai dari struktur yang sederhana. Sebuah modul baru dipecah jadi crate sendiri kalau ada alasan yang konkret.
6. Ukur dulu, baru optimasi. Jangan menebak bagian mana yang lambat.
7. Unreal dan Unity adalah bintang penunjuk arah, bukan target tahun ini. Kemajuan diukur dari tahap-tahap yang benar-benar selesai.

### Dari isometrik ke dunia 3D yang luas

Isometrik hanyalah pengaturan kamera di atas dunia 3D sungguhan, jadi engine bisa melebar tanpa perlu dibongkar. Syaratnya, empat aturan ini dijaga sejak awal:

1. Isometrik hanya preset kamera. Kata “isometrik” tidak boleh muncul di engine core.
2. Renderer tidak boleh menganggap sudut kamera selalu tetap. Jangan pakai trik yang hanya jalan kalau dilihat dari atas.
3. Grid dan tile bersifat opsional (plugin), bukan bagian wajib engine.
4. Satuan dunia nyata: 1 unit = 1 meter, sumbu Y ke atas, sama seperti glTF.

Fitur yang ditambahkan saat engine melebar:

| Fitur | Kenapa dibutuhkan | Tingkat kesulitan |
| --- | --- | --- |
| Kamera orang ketiga dan pertama | Cara pandang yang berbeda | Mudah |
| Character controller 3D | Lompat, tangga, lereng | Sedang |
| Cascaded shadow map | Bayangan tetap tajam di dekat maupun jauh | Sedang |
| LOD | Objek jauh memakai model yang lebih ringan | Sedang |
| Terrain dan langit | Tanah luas, gunung, atmosfer | Sedang sampai sulit |
| World streaming | Peta dimuat sedikit demi sedikit, tidak sekaligus | Sulit |
| Occlusion culling | Objek di balik gedung tidak digambar | Sulit |

Urutannya: isometrik, lalu third-person, lalu area terbuka, lalu dunia terbuka.

## Keputusan teknologi

Semua bagian ditulis dengan Rust. Flutter, Dart, flutter_rust_bridge, dan plugin C++ tidak dipakai, karena viewport editor jadi bisa memakai GPU yang sama dengan engine tanpa adaptor apa pun.

| Kebutuhan | Library | Alasan memilih |
| --- | --- | --- |
| Bahasa | Rust stable | Aman dari crash memori, build cukup dengan `cargo` |
| Grafis | wgpu | Satu kode untuk Vulkan, DX12, Metal, dan GLES. Jalan di semua target platform. |
| Jendela dan input | winit | Standar di Rust, mendukung desktop dan mobile |
| Matematika 3D | glam | Cepat (SIMD), dipakai juga oleh Bevy dan Rapier |
| ECS | bevy_ecs | ECS Rust paling matang, bisa dipakai tanpa seluruh Bevy |
| Reflection | bevy_reflect | Inspector dan save/load tanpa menulis sistem reflection sendiri |
| Physics | rapier3d | Physics 3D Rust paling lengkap, ada mode deterministik |
| Simpan dan muat | serde + ron | Format scene yang mudah dibaca manusia |
| Model 3D | gltf | glTF 2.0 adalah format standar industri, bisa diexport dari Blender |
| Gambar | image | Membaca PNG dan JPG |
| Audio | kira | Audio untuk game, mudah dipakai |
| UI editor | egui + egui-wgpu + egui-winit + egui_dock | Menggambar dengan wgpu yang sama, panel bisa di-dock seperti Unity |

Aturan dependency:

- Versi setiap library dikunci (`Cargo.lock` di-commit). Upgrade dilakukan dengan sengaja, satu per satu.
- Versi library yang saling terhubung harus cocok. glam harus sama antara bevy_reflect dan rapier3d (per Desember 2026 keduanya memakai glam 0.33: bevy_reflect 0.20, rapier3d 0.36). wgpu harus sama dengan yang dipakai egui-wgpu (egui 0.38 memakai wgpu 30). Cek ini setiap kali upgrade.
- Sebelum memakai API GPU yang spesifik, baca dulu dokumentasi resmi wgpu untuk versi yang dipakai.

## Arsitektur

Editor dan game hasil build memakai engine yang sama persis. Bedanya, hanya editor yang berbicara lewat Editor API.

```text
Editor (egui)                      Game Player
Hierarchy, Inspector,              game hasil build,
Viewport, Console                  jalan tanpa editor
      |                                   |
      v                                   |
Editor API                                |
command, event, undo/redo                 |
      |                                   |
      v                                   v
+------------------------------------------------------+
| Engine core                                          |
| ECS, scene, transform, reflect, time, input, plugin  |
+------------------------------------------------------+
      |              |               |              |
      v              v               v              v
Renderer (wgpu)    Asset          Physics        Audio
PBR, bayangan,     glTF,          (Rapier)       (kira)
gizmo              texture, UUID  plugin         plugin
      |
      v
Platform: winit + wgpu (Vulkan, DX12, Metal, GLES)
di Windows, Linux, Android, iOS
```

Arah panah menunjukkan siapa memakai siapa. Lapisan bawah tidak boleh tahu soal lapisan di atasnya: engine core tidak tahu ada editor, dan renderer tidak tahu genre game. Editor me-render viewport ke texture, sedangkan Game Player me-render langsung ke jendela atau layar HP.

## Struktur folder

Project dimulai dengan satu crate saja, lalu dipecah pelan-pelan sesuai kebutuhan. Memecah crate terlalu awal hanya menambah urusan tanpa manfaat.

**Tahap 0–5: satu crate.** Semua modul tinggal di satu crate dan dipisah per folder:

```text
rangka/
├── Cargo.toml
├── CLAUDE.md          # aturan kerja untuk Claude Code
├── docs/
│   └── PROJECT_NOTES.md
├── src/
│   ├── main.rs        # titik mulai, buka jendela, jalankan loop
│   ├── renderer/      # wgpu: device, mesh, material, kamera
│   ├── asset/         # kode untuk load glTF dan texture
│   └── math.rs        # helper kecil di atas glam
├── shaders/           # file .wgsl
└── assets/            # file model dan texture contoh
```

**Mulai tahap 6–7: Cargo workspace.** Begitu ECS dan editor masuk, project dipecah menjadi beberapa crate:

```text
rangka/
├── Cargo.toml              # workspace
├── CLAUDE.md
├── docs/
├── crates/
│   ├── rangka_core/        # app loop, time, ECS, reflect, transform, scene, plugin
│   ├── rangka_render/      # wgpu renderer, render graph, kamera, lighting
│   ├── rangka_asset/       # registry aset, UUID, import glTF dan texture
│   └── rangka_editor_api/  # command, event, undo/redo (tanpa UI)
├── apps/
│   ├── rangka_editor/      # aplikasi editor (egui)
│   └── rangka_player/      # runtime game tanpa editor
├── examples/
│   └── isometric_demo/
└── assets/
```

Physics, audio, navigation, dan framework genre baru dijadikan crate sendiri saat benar-benar mulai dikerjakan. Jangan membuat folder kosong untuk masa depan.

## Roadmap step by step

Ada sembilan tahap. Kalau tidak ada halangan, renderer dengan cahaya dan bayangan selesai di tahap 5 (sekitar 3–5 bulan), dan editor pertama selesai di tahap 7. Perkiraan waktu dihitung untuk belajar paruh waktu. Setiap tahap diakhiri dengan pengecekan sebelum lanjut ke tahap berikutnya.

### Tahap 0: Persiapan (1 hari)

- **Hasil:** Rust terpasang, `cargo run` mencetak “Hello, world!”.
- **Dipelajari:** rustup, cargo, struktur project Rust, VS Code + rust-analyzer.
- **Selesai kalau:** `cargo run` dan `cargo test` jalan tanpa error.

### Tahap 1: Jendela (1–2 minggu)

- **Hasil:** jendela kosong yang bisa di-resize, lalu ditutup dengan tombol X atau Esc.
- **Dipelajari (Rust):** variabel, `mut`, fungsi, `struct`, `enum`, `match`, `Result` dan operator `?`.
- **Dipelajari (engine):** event loop winit, cara game loop bekerja.
- **Selesai kalau:** jendela tidak crash saat di-resize, diminimize, atau ditutup.

### Tahap 2: Segitiga pertama (2–3 minggu)

- **Hasil:** layar diisi satu warna, lalu muncul segitiga berwarna.
- **Dipelajari (Rust):** ownership, borrowing, dasar lifetime, memakai crate dari luar.
- **Dipelajari (grafis):** cara kerja GPU, instance, adapter, device, surface, render pipeline, vertex buffer, shader WGSL.
- **Selesai kalau:** segitiga tetap tampil benar setelah jendela di-resize.

### Tahap 3: Dunia 3D dan kamera isometrik (2–3 minggu)

- **Hasil:** beberapa kubus berputar, dilihat dari kamera isometrik yang bisa di-zoom dan digeser dengan mouse.
- **Dipelajari (Rust):** module, trait, `impl`.
- **Dipelajari (grafis):** matriks model, view, projection (glam), uniform buffer, depth buffer, proyeksi ortografik vs perspektif.
- **Selesai kalau:** kubus di depan menutupi kubus di belakang dengan benar, dan kamera bisa ganti antara ortografik dan perspektif.

### Tahap 4: Model dan texture (3–4 minggu)

- **Hasil:** model karakter dari file `.glb` (diexport dari Blender) tampil lengkap dengan texture-nya.
- **Dipelajari (Rust):** `Vec`, `HashMap`, `Arc`, error handling yang rapi (`anyhow`, `thiserror`).
- **Dipelajari (grafis):** index buffer, texture, sampler, mipmap, material dasar.
- **Selesai kalau:** tiga model glTF yang berbeda tampil dengan benar.

### Tahap 5: Grafik mulai wah (1–2 bulan)

- **Hasil:** scene isometrik kecil (tanah, pohon, karakter) dengan cahaya matahari, bayangan, dan bloom.
- **Dipelajari (grafis):** directional light, lalu PBR (metallic-roughness sesuai glTF), normal map, shadow map, HDR, tonemapping, bloom.
- **Selesai kalau:** FPS dan pemakaian VRAM dicatat sebagai patokan awal untuk optimasi.
- **Bonus:** coba jalankan renderer di Android untuk mengecek batasan GPU mobile sejak dini.

### Tahap 6: ECS dan scene (1 bulan)

- **Hasil:** scene berisi 100+ objek yang dikelola bevy_ecs. Scene bisa disimpan ke file `.ron` lalu dibuka kembali.
- **Dipelajari:** bevy_ecs (entity, component, system, query), bevy_reflect, serde, UUID, parent-child transform.
- **Perubahan struktur:** project dipecah menjadi Cargo workspace (lihat bagian Struktur folder).
- **Selesai kalau:** scene yang disimpan lalu dibuka lagi tampil sama persis.

### Tahap 7: Editor pertama (1–2 bulan)

- **Hasil:** aplikasi editor dengan panel Hierarchy, Inspector, Console, dan viewport 3D.
- **Dipelajari:** egui, egui_dock, render ke texture, sistem command, undo/redo, picking, gizmo.
- **Selesai kalau:** kamu bisa membuat entity, memilihnya dengan klik, menggesernya dengan gizmo, undo, lalu menyimpan scene.

### Tahap 8: Gameplay dan play mode (berlanjut)

- **Hasil:** demo ARPG mini. Karakter berjalan ke titik yang diklik, ada musuh, ada physics. Demo bisa dijalankan di editor (Play/Stop) dan sebagai file `.exe` terpisah.
- **Dipelajari:** fixed timestep, sistem input, rapier3d, play mode dengan snapshot, build `rangka_player`.
- **Selesai kalau:** menekan Stop mengembalikan scene persis ke kondisi sebelum Play.

### Setelah tahap 8

Urutannya ditentukan sesuai kebutuhan game: animasi skeletal, navigation (grid + A\* dulu, lalu NavMesh), audio, partikel, build Android dan iOS, asset cooking, profiler, dan framework genre (setelah punya 2–3 game demo).

## Grafik wah tapi hemat GPU dan RAM

Grafik yang bagus dan hemat datang dari teknik dan art direction, bukan dari pilihan bahasa. Kamera isometrik sangat membantu: sudutnya tetap dan area yang terlihat terbatas, jadi jauh lebih mudah dioptimasi daripada game open-world.

| Teknik | Fungsinya | Membuat cantik atau hemat | Mulai di tahap |
| --- | --- | --- | --- |
| PBR (metallic-roughness) | Material terlihat realistis: logam, kayu, kulit | Cantik | 5 |
| Normal map | Detail permukaan tanpa menambah polygon | Cantik dan hemat | 5 |
| Shadow map | Bayangan dari matahari | Cantik | 5 |
| HDR + tonemapping | Cahaya terang dan gelap tetap enak dilihat | Cantik | 5 |
| Bloom | Cahaya terang tampak berpendar | Cantik | 5 |
| Ambient occlusion (SSAO) | Sudut dan celah jadi lebih gelap secara natural | Cantik | setelah 8 |
| Color grading | Mood warna yang konsisten | Cantik, hampir tanpa biaya | setelah 8 |
| Kompresi texture (KTX2, BC/ASTC) | Texture di VRAM 4–8 kali lebih kecil | Hemat | setelah 8 |
| Mipmap | Texture yang jauh lebih ringan dan tidak berkedip | Hemat dan cantik | 4 |
| Frustum culling | Objek di luar layar tidak digambar | Hemat | 6 |
| Instancing | Ribuan pohon atau rumput digambar dalam satu panggilan | Hemat | setelah 8 |
| LOD | Model yang jauh memakai versi yang lebih sederhana | Hemat | setelah 8 |
| Baked lighting | Cahaya statis dihitung sekali saat build | Hemat dan cantik | setelah 8 |

Untuk renderer, pakai **clustered forward rendering** begitu jumlah lampu bertambah. Cara ini mendukung banyak lampu, seperti efek skill di ARPG, dan lebih ramah untuk GPU mobile dibanding deferred rendering.

Catat FPS, waktu render per frame, dan pemakaian VRAM di akhir setiap tahap mulai tahap 5. Optimasi dikerjakan berdasarkan angka itu, bukan tebakan.

## Desain editor

Editor dibuat dengan egui di atas wgpu yang sama dengan engine. Viewport adalah texture yang dirender engine, lalu ditampilkan langsung di panel egui tanpa copy ke CPU.

**Panel:** Hierarchy, Inspector, Viewport, Asset Browser, Console. Profiler, Build Manager, dan Project Settings menyusul belakangan. Layout panel diatur dengan egui_dock supaya bisa ditarik dan disusun seperti di Unity.

**Editor sebagai remote control.** Editor tidak mengubah data engine secara langsung. Editor mengirim perintah, engine yang menjalankannya:

```rust
pub enum EditorCommand {
    CreateEntity { parent: Option<EntityId> },
    DeleteEntity(EntityId),
    SetProperty { entity: EntityId, component: String, path: String, value: Value },
    SelectEntity(Option<EntityId>),
    SetCameraMode(CameraMode),
}
```

Command dan event dibuat bisa diserialisasi (serde). Dengan begitu, UI editor bisa diganti suatu hari nanti tanpa mengubah engine.

**Inspector.** Component diberi `#[derive(Reflect)]` (bevy_reflect). Inspector membaca daftar field secara otomatis lalu menampilkan widget yang sesuai. Info tambahan seperti range nilai atau jenis slider ditulis sebagai atribut reflect.

**Viewport:**

- Kamera editor dimiliki engine. Editor hanya meneruskan input mouse dan keyboard.
- Gizmo (geser, putar, skala), grid, dan outline seleksi dirender engine, bukan oleh egui. Dengan begitu posisinya selalu pas dengan objek 3D.
- Picking: engine merender ID entity ke texture khusus, lalu membaca satu piksel di posisi klik.
- Undo/redo dikelola engine. Satu kali drag gizmo dihitung sebagai satu command saat mouse dilepas.

## Gameplay native Rust dan play mode

Gameplay ditulis dalam Rust dengan gaya ECS: data disimpan di component, logika ditulis di system. Hindari gaya class OOP dengan method `update()`.

```rust
#[derive(Component, Reflect)]
struct PlayerController {
    move_speed: f32,
}

fn player_movement(
    input: Res<PlayerInput>,
    time: Res<Time>,
    mut query: Query<(&PlayerController, &mut Transform)>,
) {
    for (controller, mut transform) in &mut query {
        transform.translation += input.direction * controller.move_speed * time.delta_secs();
    }
}
```

Time, Transform, dan PlayerInput di contoh ini adalah tipe buatan engine sendiri, karena bevy_ecs saja tidak menyediakannya.

**Plugin.** Setiap fitur (physics, audio, navigation, gameplay game) didaftarkan sebagai plugin:

```rust
pub trait Plugin {
    fn build(&self, app: &mut App);
}
```

Core engine hanya berisi ECS, transform, asset, render, input, dan time. Fitur khusus genre seperti combat, unit RTS, atau tower ditaruh di plugin terpisah. Framework genre baru dibuat setelah ada 2–3 game demo, supaya isinya berasal dari kebutuhan nyata.

**Kode game di dalam editor.** Editor harus di-link dengan crate game supaya component buatan sendiri muncul di Inspector. Untuk awal, setiap kali kode game berubah, editor dibuild ulang dan dijalankan lagi. Hot reload kode Rust tidak dikerjakan dulu karena rumit dan rawan crash.

**Play mode:**

1. Play: scene disimpan sebagai snapshot di memori, lalu system gameplay dijalankan.
2. Pause: simulasi berhenti, scene tetap bisa diinspeksi.
3. Stop: scene dipulihkan dari snapshot, sehingga perubahan selama Play hilang (sama seperti Unity).

**Fixed timestep.** Physics dan gameplay berjalan dengan langkah waktu tetap, misalnya 60 kali per detik, terlepas dari FPS. Ini membuat hasil simulasi konsisten di PC cepat maupun lambat.

## Risiko dan cara mengatasinya

Risiko terbesar bukan teknologinya, tapi scope proyek yang terlalu besar untuk dikerjakan sendirian sambil belajar.

| Risiko | Seberapa besar | Cara mengatasi |
| --- | --- | --- |
| Scope terlalu besar, tidak ada yang selesai | Sangat tinggi | Kerjakan satu tahap sampai tuntas. Setiap tahap harus menghasilkan sesuatu yang terlihat. |
| Kurva belajar Rust (ownership, borrow checker) | Tinggi | Belajar konsep tepat saat dibutuhkan. Baca pesan error compiler dengan teliti. |
| Kurva belajar grafis 3D | Tinggi | Ikuti Learn wgpu step by step, pahami konsepnya lewat LearnOpenGL. |
| API wgpu dan bevy_ecs berubah tiap versi | Sedang | Kunci versi, upgrade dengan sengaja, catat perubahannya. |
| Batasan GPU mobile (GLES, VRAM kecil) | Sedang | Uji coba di Android sejak tahap 5. |
| Copy-paste kode tanpa paham | Sedang | Setiap kode dari Claude dijelaskan baris per baris dan diubah sendiri. |
| Networking dan determinisme belum diputuskan | Sedang | Putuskan sebelum tahap 8, karena berpengaruh ke desain ECS dan physics. |

## Bahan belajar

Semua bahan berikut gratis. Baca sambil jalan, sesuai tahap yang sedang dikerjakan, tidak perlu tamat dulu.

| Bahan | Isinya | Dipakai di tahap |
| --- | --- | --- |
| [The Rust Book](https://doc.rust-lang.org/book/) | Buku resmi Rust dari dasar | 0–6 |
| [Rustlings](https://github.com/rust-lang/rustlings) | Latihan-latihan kecil Rust | 0–2 |
| [Rust by Example](https://doc.rust-lang.org/rust-by-example/) | Contoh kode singkat per konsep | 1–6 |
| [Learn wgpu](https://sotrh.github.io/learn-wgpu/) | Tutorial wgpu dari jendela sampai lighting | 1–5 |
| [LearnOpenGL](https://learnopengl.com/) | Penjelasan konsep grafis (cahaya, PBR, bayangan) yang paling mudah dipahami | 3–5 |
| [Dokumentasi wgpu](https://docs.rs/wgpu) | Referensi API resmi | 2 dan seterusnya |
| [Dokumentasi bevy_ecs](https://docs.rs/bevy_ecs) | Referensi ECS | 6 dan seterusnya |
| [egui demo](https://www.egui.rs/) | Contoh semua widget egui | 7 |

Perlu dicatat: tutorial wgpu kadang tertinggal satu-dua versi dari wgpu terbaru. Kalau ada kode tutorial yang tidak jalan, cek dulu versi wgpu yang dipakai.

## Aturan kerja dengan Claude Code

Claude Code membantu menulis kode per tahap kecil. Tujuannya kamu paham, bukan sekadar kodenya jalan.

1. Kerjakan satu tahap kecil yang bisa diuji. Jangan membuat semua modul sekaligus.
2. Setiap kode baru dijelaskan dengan bahasa sederhana: apa fungsinya, dan konsep Rust apa yang dipakai.
3. Setiap keputusan arsitektur disertai alasannya.
4. Sebutkan file apa saja yang dibuat atau diubah, beserta cara menjalankan dan mengujinya.
5. Jalankan `cargo build`, `cargo test`, dan `cargo clippy`, lalu perbaiki error-nya sebelum tahap dinyatakan selesai.
6. Jangan mengarang API atau dependency. Cek dokumentasi resmi untuk versi yang dipakai, terutama API GPU.
7. Berhenti dan minta persetujuan sebelum pindah ke tahap berikutnya.
8. Jelaskan dampaknya sebelum melakukan perubahan besar, seperti mengganti struktur folder atau library.
9. Setelah kode dibuat, kamu mencoba mengubahnya sendiri (warna, angka, bentuk) supaya benar-benar paham.
10. Project memakai git sejak tahap 0. Commit di setiap titik yang berhasil, supaya selalu bisa kembali kalau ada yang rusak.

Tidak dipakai: Godot, Unity atau Unreal sebagai dependency, visual scripting, dan Flutter (untuk saat ini).
