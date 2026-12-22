# Rangka

Rangka adalah game engine 3D yang ditulis sepenuhnya dengan Rust. Fokus pertamanya game isometrik 2.5D, lalu bertahap melebar ke third-person dan dunia terbuka.

Notes lengkap (visi, teknologi, arsitektur, roadmap): @docs/PROJECT_NOTES.md

Desain tampilan editor (tata letak, warna, font, mockup): `docs/EDITOR_DESIGN.md`. Baca file ini sebelum mengerjakan apa pun yang berhubungan dengan UI editor atau tampilan viewport.

Catatan pribadi pemilik project (lokal, tidak ada di repo): @CLAUDE.local.md

## Bahasa

- Kode ditulis dalam bahasa Inggris: nama variabel, fungsi, tipe, comment, dan doc comment.

## Status saat ini

- Tahap 0 (Persiapan) **selesai**: Rust stable 1.100.1 (MSVC) dan rust-analyzer terpasang, `cargo run`/`test`/`clippy` lulus.
- Tahap 1 (Jendela) **selesai**: jendela winit 0.30.13 (versi yang sama dengan egui-winit 0.38), bisa resize, minimize, ditutup dengan X atau Esc. Isi jendela belum digambar (masih putih/hitam), itu tugas Tahap 2.
- Tahap 2 (Segitiga pertama) **selesai**: wgpu 30.0.2 (sama dengan egui-wgpu 0.38), backend Vulkan di AMD Radeon 860M. Segitiga RGB dari vertex buffer + shader WGSL (`shaders/triangle.wgsl`), tetap benar setelah resize, minimize, dan F11. Jendela mulai dalam borderless fullscreen. Segitiga masih tampak melebar karena belum ada proyeksi (Tahap 3).
- Tahap 3 (Dunia 3D dan kamera isometrik) **selesai**: glam 0.33 (sama dengan bevy_reflect/rapier3d). Lima kubus berputar (index buffer, depth buffer `Depth32Float`, matriks model per objek, delta time). `src/camera.rs`: kamera orbit dengan preset isometrik game 2:1 (yaw 45°, pitch 30°), zoom dengan scroll, pan dengan drag klik kanan/tengah, tombol P ganti ortografik ↔ perspektif 60°. Background abu-abu #3A3A3A, surface sRGB. Shader: `shaders/mesh.wgsl`.
- Tahap 4 (Model dan texture) **selesai**: tiga model glTF berbeda tampil bersamaan (`tree.glb`, `crate.glb`, `character.glb` di `assets/models/`, semuanya buatan sendiri). Error handling (`thiserror` di engine, `anyhow` di `main.rs`), texture PNG/JPEG (`image` 0.25), model `.glb` (`gltf` 1.4.1, `src/asset/model.rs`) lengkap dengan base color dan texture di dalamnya, mipmap dibuat di GPU (`src/renderer/mipmap.rs`). Renderer umum: `add_mesh`/`add_texture` mengembalikan id, `render` menerima daftar `DrawItem`. Belum didukung: transparansi, material dua sisi, `.gltf` dengan file terpisah, animasi. Test GPU: `cargo test -- --ignored`.
- Berikutnya: **Tahap 5 (Grafik mulai wah)**, menunggu persetujuan. Catatan: gelap-terang di ketiga model masih dilukis di warna vertex (`COLOR_0`), perlu dihapus saat cahaya sungguhan masuk.
- Lisensi: MIT OR Apache-2.0.
- Perbarui bagian ini setiap kali sebuah tahap selesai.

## Aturan kerja

1. Kerjakan satu tahap kecil yang bisa diuji. Jangan membuat semua modul sekaligus.
2. Jelaskan setiap kode baru: apa fungsinya, dan konsep Rust apa yang dipakai.
3. Setiap keputusan arsitektur disertai alasannya.
4. Sebutkan file yang dibuat atau diubah, beserta cara menjalankan dan mengujinya.
5. Jalankan `cargo build`, `cargo test`, dan `cargo clippy`, lalu perbaiki error-nya sebelum tahap dinyatakan selesai.
6. Jangan mengarang API atau dependency. Cek dokumentasi resmi untuk versi yang dipakai, terutama API GPU (wgpu).
7. Berhenti dan minta persetujuan sebelum pindah ke tahap berikutnya.
8. Jelaskan dampaknya sebelum melakukan perubahan besar, seperti mengganti struktur folder atau library.
9. Setelah kode dibuat, beri saran kecil untuk dicoba ubah sendiri (warna, angka, bentuk).
10. Commit di setiap titik yang berhasil, setelah pemilik project setuju.

## Aturan arsitektur

- Semua crate memakai awalan `rangka_`.
- Isometrik hanya preset kamera. Jangan ada asumsi isometrik di engine core atau renderer.
- Satuan dunia: 1 unit = 1 meter, sumbu Y ke atas (sama seperti glTF).
- Engine tidak boleh bergantung pada editor atau egui. Editor hanya mengirim command ke engine.
- Gameplay ditulis dengan gaya ECS (component + system), bukan class dengan method `update()`.
- Tahap 0–5 cukup satu crate. Mulai tahap 6 dipecah menjadi Cargo workspace.
- Versi dependency dikunci (`Cargo.lock` di-commit). glam harus sama antara bevy_reflect dan rapier3d; wgpu harus sama dengan yang dipakai egui-wgpu.

## Tidak dipakai

Godot, Unity atau Unreal sebagai dependency, visual scripting, dan Flutter (untuk saat ini).

## Perintah

```powershell
cargo run          # build dan jalankan
cargo test         # jalankan test
cargo clippy       # cek kode dan saran perbaikan
cargo fmt          # rapikan format kode
```
