# Technical Architecture: PDFast (Pure-Rust PDF Viewer)

## 1. Prinsip Arsitektur

1. **100% Pure Rust:** Seluruh *pipeline*—mulai dari *parsing* byte PDF, dekompresi, *font shaping*, rasterisasi, hingga GUI—ditulis dalam Rust murni untuk menjamin *memory safety* dan kemudahan *cross-compilation*.

2. **Non-Blocking UI Thread:** *Main thread* (`egui`) hanya bertugas menggambar antarmuka, membaca input pengguna, dan menampilkan tekstur GPU yang sudah siap. Semua pekerjaan berat (*parsing* dan rasterisasi) dieksekusi secara asinkron di *worker pool*.

3. **Decoupled Workspace:** Memisahkan logika inti PDF (*engine*) dari lapisan antarmuka (`egui`) agar mudah diuji (*unit test*) dan dikembangkan oleh AI *coding agent* secara modular.

## 2. Pemetaan 4 Tahap Pipeline & Crate Pure Rust

| Tahap Pipeline | Tanggung Jawab | Crate Pure Rust | 
| ----- | ----- | ----- | 
| **1. Parsing** | Membaca tabel `xref`, struktur objek, dekripsi (RC4/AES), dekompresi *stream* (`FlateDecode`, `DCTDecode`, `LZW`). | `hayro-syntax`, `flate2` (`miniz_oxide`), `zune-jpeg`, `weezl` | 
| **2. Interpretasi** | Mengeksekusi *content stream* (`BT`, `Tf`, `Td`, `Tj`, vektor, matriks transformasi), membaca *glyph* font, dan konversi warna CMYK/ICC $\rightarrow$ sRGB. | `hayro-interpret`, `skrifa`, `read-fonts`, `moxcms` | 
| **3. Rasterisasi** | Mengubah instruksi vektor dan *outline* font menjadi *bitmap* RGBA (piksel). | `hayro`, `tiny-skia` (CPU *tile rasterizer*) | 
| **4. Presentasi UI & Interaksi** | Render tekstur ke layar, *tile caching*, *text selection*, *search*, *file dialog*, dan *clipboard*. | `egui`, `eframe` (`wgpu`), `rayon`, `lru`, `rstar`, `arboard`, `rfd` | 

## 3. Struktur Proyek (Cargo Workspace)

```
pdfast/
├── Cargo.toml                  # Workspace manifest
├── crates/
│   ├── pdf-core/               # Tahap 1-3: Wrapper hayro, lazy doc loader, tile renderer, text extractor
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── document.rs     # Abstraksi dokumen & metadata halaman
│   │       ├── renderer.rs     # Rasterisasi halaman penuh & tile-based
│   │       ├── text_index.rs   # Ekstraksi bounding box karakter & R-tree (rstar)
│   │       └── security.rs     # Hard resource caps (batas ukuran file, halaman, & dimensi tile)
│   └── pdf-app/                # Tahap 4: Aplikasi desktop PDFast (egui + eframe)
│       ├── Cargo.toml
│       └── src/
│           ├── main.rs         # Entry point, CLI args, inisialisasi eframe/wgpu
│           ├── app.rs          # State utama aplikasi & multi-tab management
│           ├── worker.rs       # Background thread pool & channel komunikasi
│           ├── cache.rs        # LRU Texture Cache (egui::TextureHandle)
│           └── ui/
│               ├── mod.rs
│               ├── toolbar.rs  # Top bar (Open, Zoom, Page Jump, Theme)
│               ├── sidebar.rs  # Table of Contents & Thumbnails
│               └── viewport.rs # Canvas scrollable, tile compositor, & text selection overlay

```

## 4. Arsitektur Threading & Aliran Data (Data Flow)

Karena `egui` adalah *Immediate-Mode GUI* yang memanggil `update()` setiap *frame* (\~16ms pada 60 FPS), proses rasterisasi tidak boleh dilakukan di dalam `update()`.

```
[UI Thread: egui::Context]
   │
   ├─ 1. Hitung halaman & koordinat tile yang terlihat di Viewport
   ├─ 2. Cek LRU Texture Cache:
   │      ├─ ADA   ──> Render egui::TextureHandle langsung ke layar
   │      └─ TIDAK ──> Tampilkan placeholder + kirim RenderRequest via crossbeam-channel
   │
   ▼ (Channel: RenderRequest { doc_id, page_idx, zoom, tile_rect })
[Background Worker Pool: rayon]
   │
   ├─ 3. Ambil referensi halaman (Arc<PdfDocument>)
   ├─ 4. Rasterisasi area tile_rect dengan hayro/tiny-skia -> RGBA Vec<u8>
   ├─ 5. Kirim hasil (RenderResponse { key, ColorImage }) kembali ke UI Thread
   └─ 6. Panggil ctx.request_repaint() agar egui segera menggambar ulang
   │
   ▼ (Channel: RenderResponse)
[UI Thread: egui::Context]
   │
   └─ 7. Upload ColorImage ke GPU (ctx.load_texture) & simpan ke LRU Cache

```

## 5. Desain Komponen Kritis

### A. Tile-Based Rendering & LRU Cache

* **Masalah:** Merender 1 halaman A4 pada *zoom* 400% menghasilkan gambar \~2400x3400 piksel (\~32 MB per halaman). Jika pengguna menggulir 20 halaman, RAM langsung melonjak > 600 MB.

* **Solusi:**

  * Jika *zoom* $\le 150\%$, render 1 halaman sebagai satu *tile* utuh.

  * Jika *zoom* $> 150\%$, pecah halaman menjadi *grid* berukuran `512x512` piksel. Hanya *tile* yang beririsan dengan *viewport* aktif (+ margin *preload* 1 halaman di atas/bawah) yang dikirim ke *worker*.

  * Gunakan `lru::LruCache<TileKey, egui::TextureHandle>` dengan batas kapasitas (misal: maksimal 150 MB tekstur GPU). Tekstur yang tergusur otomatis di-*drop* oleh Rust sehingga memori GPU/RAM langsung bebas.

### B. Sistem Seleksi Teks (*Spatial Text Index*)

* Saat halaman pertama kali diakses, *worker* mengekstrak daftar *glyph* beserta *bounding box* `(x_min, y_min, x_max, y_max)` dalam koordinat PDF (72 DPI, titik asal di kiri-bawah).

* Data ini dimasukkan ke dalam **`rstar::RTree`** per halaman.

* Ketika pengguna melakukan *click & drag* di `viewport.rs`:

  1. Konversi koordinat mouse layar (`egui::Pos2`) ke koordinat PDF menggunakan matriks inversi *zoom* & *scroll offset*.

  2. Lakukan *query* ke `RTree` untuk menemukan karakter awal dan akhir yang terseleksi.

  3. Gambar kotak semi-transparan biru di atas *bitmap* menggunakan `egui::Painter::rect_filled`.

  4. Saat pengguna menekan `Ctrl+C`, gabungkan string karakter yang terseleksi dan kirim ke *clipboard* menggunakan `arboard`.

### C. Keamanan & Guardrails (`security.rs`)

* **Zero Script Execution:** Tidak mengimplementasikan interpreter JavaScript untuk objek `/JS` atau `/JavaScript`.

* **Hard Resource Caps:**

  * Ukuran file maksimal 512 MiB.

  * Batas maksimal halaman (default: 20.000 halaman).

  * Batas bitmap keluaran 4.194.304 piksel dan sisi 4.096 piksel. Gambar sumber dibatasi hingga 16.777.216 piksel dan sisi 8.192 piksel.

  * Setiap dokumen diproses di proses anak terpisah. Di Windows, aplikasi memasang Job Object sebelum mengirim path dan kata sandi lewat pipe. Kuota memori komit per proses adalah ukuran file ditambah 96 MiB. Aplikasi menghentikan proses yang tidak menyelesaikan satu permintaan dalam 12 detik. Lihat [batas pemrosesan dan hasil pengujian Fase 3](PHASE3.md).

## 6. Konfigurasi Build Rilis (Optimasi Ukuran & Kecepatan)

Tambahkan profil berikut pada `Cargo.toml` root untuk menghasilkan *binary* tunggal **PDFast** yang ringkas dan kencang:

```toml
[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
strip = true
panic = "abort"
```
