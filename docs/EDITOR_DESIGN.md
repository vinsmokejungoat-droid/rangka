# Desain Editor Rangka

Mockup (sumber visual utama): https://claude.ai/artifact/8tGbFprjPqgzQmLhfpzqhW · disepakati 21 Desember 2026

Dokumen ini adalah acuan tampilan editor untuk Tahap 7 (egui + egui_dock). Kalau ada keraguan, ikuti mockup.

## Arah gaya

- Tata letak **bersih dan ringan seperti Godot**, nuansa **gelap seperti Unreal**.
- **Viewport 3D seperti Blender**: abu-abu sedang, bukan hitam. Viewport jadi area paling terang sehingga menonjol.
- Ruang kosong lega, panel sedikit, font tidak kecil.
- **Satu warna aksen saja.** Warna lain hanya untuk arti khusus (sumbu X/Y/Z, level log).
- Panel berupa blok bersudut membulat di atas latar gelap, dipisah oleh celah, bukan garis pinggir tebal.
- Bukan gaya Fyrox (padat, kecil, tanpa hierarki visual).

## Tata letak

```text
+--------------------------------------------------------------------------+
| Logo  Scene Edit Project Build Help | 3D  Code  Assets | Ctrl P  > || [] Build |
+-------------+--------------------------------------------+---------------+
| Scene       | [Main.ron] [Dungeon.ron] [+]               | Inspector     |
|  (pohon     | +----------------------------------------+ |  nama entity  |
|   entity)   | | Q W E R  Snap 1 m   Iso Persp Free     | |  Transform    |
|             | |                                        | |  Mesh Renderer|
+-------------+ |          viewport 3D (abu-abu)         | |  komponen game|
| FileSystem  | |                                        | |  + Add Comp.  |
|  (folder    | | XYZ               Orthographic · 1 m   | |               |
|   assets)   | +----------------------------------------+ |               |
|             | Output  Profiler        FPS  ms  VRAM  API |               |
+-------------+--------------------------------------------+---------------+
```

- **Bar atas:** menu singkat, tab workspace (3D / Code / Assets) di tengah, lalu command palette (Ctrl+P), Play / Pause / Stop, dan Build.
- **Kiri:** panel Scene (hierarki entity, ada kolom filter, ikon per jenis) di atas FileSystem.
- **Tengah:** tab scene, viewport besar. Toolbar melayang di dalam viewport: tool gizmo (Select Q, Move W, Rotate E, Scale R, Snap) di kiri atas, mode kamera (Isometric / Perspective / Free) di kanan atas, gizmo sumbu di kiri bawah, info kamera di kanan bawah.
- **Bawah:** panel Output / Profiler, **tertutup secara default**. Hanya barnya yang terlihat, berisi FPS, waktu frame, VRAM, dan backend wgpu.
- **Kanan:** Inspector. Komponen ditulis sebagai bagian yang bisa dilipat, tanpa kotak tebal. Komponen buatan game diberi label kecil "game code".

## Warna

| Token | Nilai | Dipakai untuk |
| --- | --- | --- |
| `bg` | `#0E0F11` | latar jendela, bar atas, isian field |
| `panel` | `#141518` | panel Scene, FileSystem, Inspector, viewport frame |
| `panel_hover` | `#1C1F23` | baris di-hover, tombol sekunder |
| `selected_tab` | `#1E2125` | tab atau tombol aktif yang bukan aksen |
| `viewport_bg` | gradasi radial `#4A4A4A` → `#3A3A3A` → `#303030` | latar viewport 3D |
| `viewport_grid` | `#5A5A5A` | garis grid lantai |
| `text` | `#D9DBE0` | teks biasa |
| `text_strong` | `#F2F3F5` | judul panel, nama entity |
| `text_muted` | `#A9AEB6` | label, teks sekunder |
| `accent` | `#F2A33A` (oranye) | tombol Play, tool aktif, seleksi, toggle, slider |
| `axis_x` / `axis_y` / `axis_z` | `#E5534B` / `#57AB5A` / `#539BF5` | sumbu dan field X/Y/Z |

Alternatif aksen yang sudah dicoba: biru `#4C9AFF`, hijau `#3FB68B`, merah `#E5645B`. Pilih satu, jangan dicampur.

Baris terpilih di hierarki memakai warna aksen dengan transparansi sekitar 18%.

## Tipografi dan ukuran

- Font UI: Inter (atau font sans serupa yang dibundel ke egui), 13 px. Judul panel 13 px tebal, nama entity 14 px tebal.
- Angka dan log: JetBrains Mono, 11–12 px.
- Sudut membulat: panel 10 px, tombol dan field 6–8 px.
- Celah antar panel 6 px. Tinggi baris hierarki 28 px.
- Ikon garis (stroke) 16 px. Tanpa emoji.

## Interaksi

- Klik entity di Scene → Inspector berganti, outline aksen di viewport.
- Q / W / E / R untuk tool gizmo, Ctrl+P untuk command palette.
- Tab Output / Profiler: klik sekali buka, klik lagi tutup.
- Semua aksi editor tetap berupa `EditorCommand` ke engine (lihat PROJECT_NOTES.md, bagian Desain editor).

## Catatan untuk implementasi egui

- Token warna di atas dijadikan satu `struct` tema (misalnya `EditorTheme`) lalu dipasang ke `egui::Visuals`, bukan ditulis berulang di tiap panel.
- Viewport adalah texture yang dirender engine; latar abu-abu dan grid digambar oleh renderer engine, bukan egui.
