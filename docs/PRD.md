# Product Requirements Document (PRD): PDFast

## 1. Ringkasan Produk (Product Overview)
**Nama Proyek:** PDFast  
**Target Platform:** Windows (utama), Linux, macOS  
**Tech Stack:** 100% Pure Rust (`egui` + `eframe` + `wgpu` + `hayro`)  

**Latar Belakang:**  
Pengguna yang menghapus browser bawaan (seperti Microsoft Edge) membutuhkan pembaca PDF alternatif yang *standalone*, instan, hemat RAM, dan tidak bergantung pada *runtime* eksternal seperti WebView2, Chromium, atau library C/C++ eksternal.

**Tujuan Produk:**  
Membangun aplikasi desktop PDF viewer bernama **PDFast** yang ringan (< 25 MB *single binary*), *memory-safe* sepenuhnya dengan Rust, memiliki *startup* instan, serta aman dari eksploitasi PDF berbahaya (*zero JavaScript execution*).

---

## 2. Target Pengguna & Use Cases
* **Pengguna Harian & Developer:** Membuka dokumen teknis, *e-book*, dan faktur dengan cepat tanpa *overhead* RAM ratusan MB.
* **Pengguna Berorientasi Privasi & Keamanan:** Membuka dokumen PDF secara 100% *offline* tanpa telemetri dan tanpa risiko eksekusi skrip berbahaya di dalam PDF.

---

## 3. Ruang Lingkup Fitur (Feature Scope)

### Fase 1: MVP (Minimum Viable Product)
1. **Buka & Baca Dokumen:**
   * Membuka file `.pdf` melalui *File Dialog*, *Drag & Drop* ke jendela aplikasi, atau argumen CLI (`pdfast dokumen.pdf`).
   * Mendukung pembukaan dokumen ber-password (dekripsi RC4/AES).
2. **Navigasi Halaman:**
   * *Vertical continuous scrolling* dan lompat langsung ke nomor halaman tertentu.
   * *Shortcut keyboard* standar (`PageUp`/`PageDown`, `Ctrl+G`, `Home`/`End`).
3. **Kontrol Tampilan (Viewport):**
   * *Zoom In / Zoom Out* (`Ctrl + Scroll` atau `Ctrl + +/-`), *Fit to Width*, dan *Fit to Page*.
   * Rotasi halaman (90°, 180°, 270°).
   * Mode Tema UI: *Light Mode* dan *Dark Mode* (termasuk opsi *Dark/Sepia Reading Filter* untuk halaman PDF).
4. **Multi-Tab:**
   * Membuka beberapa dokumen PDF sekaligus dalam satu jendela aplikasi menggunakan *tab bar*.

### Fase 2: Interaksi Teks & Navigasi Lanjutan
1. **Seleksi & Salin Teks (*Text Selection & Copy*):**
   * *Click & drag* untuk memblok teks di atas halaman PDF dan menyalinnya ke *clipboard* (`Ctrl+C`).
2. **Pencarian Teks (*Search*):**
   * Pencarian kata kunci (`Ctrl+F`) dengan *highlight* hasil pencarian pada halaman dan navigasi *Next/Previous match*.
3. **Sidebar Navigasi:**
   * Panel *Table of Contents* (Outline/Bookmarks) jika tersedia di dalam PDF.
   * Panel *Page Thumbnails* untuk pratinjau cepat.

### Fase 3: Utilitas & Keamanan Lanjutan
1. **Keamanan & Guardrails:**
   * Pemblokiran total eksekusi JavaScript (*Zero JS Engine*).
   * Pembatasan alokasi memori dan resolusi gambar (*Hard Resource Caps*) untuk mencegah *PDF Bomb* / OOM.
2. **Anotasi Dasar (Opsional/Pasca-MVP):**
   * *Highlight* teks dan *sticky notes* yang disimpan kembali ke file PDF menggunakan `lopdf` (Copy-on-Write).

### Di Luar Ruang Lingkup (Non-Goals)
* Tidak menggunakan *binding* C/C++ (seperti PDFium, MuPDF, Poppler, atau FreeType).
* Tidak menggunakan WebView2, Electron, atau HTML/CSS/JS untuk antarmuka.
* Tidak menyertakan fitur *cloud sync*, akun pengguna, atau telemetri.

---

## 4. Kebutuhan Non-Fungsional (Non-Functional Requirements)
* **Ukuran Binary:** Idealnya di bawah 25 MB (dalam mode `--release` dengan LTO & strip).
* **Konsumsi RAM:** < 80 MB untuk dokumen standar (10–100 halaman) berkat *lazy parsing* dan *LRU Tile Cache*.
* **Responsivitas UI:** Antarmuka `egui` harus selalu berjalan di 60 FPS tanpa *freezing* saat merender halaman beresolusi tinggi (semua proses *parsing* dan rasterisasi berjalan di *background thread*).
* **Toleransi Error:** Halaman PDF yang korup tidak boleh membuat aplikasi *crash* (isolasi *error* per halaman).

---

## 5. Panduan Pengembangan Berbasis AI (AI-Assisted Development Milestones)
Dokumen ini disusun agar pengembangan **PDFast** bersama AI *coding agent* dilakukan secara bertahap:
* **Milestone 1:** Setup *workspace* Rust (`eframe` + `egui`), jendela kosong dengan *menu bar*, *file dialog* (`rfd`), dan *drag-and-drop*.
* **Milestone 2:** Integrasi *engine* `hayro` untuk me-render halaman pertama PDF menjadi `egui::ColorImage` dan menampilkannya di *viewport*.
* **Milestone 3:** Implementasi *Background Worker Thread* (`crossbeam-channel` + `rayon`) dan `lru` cache agar *scrolling* banyak halaman tetap mulus 60 FPS.
* **Milestone 4:** Implementasi *Tile-Based Rendering* saat *zoom* > 150%.
* **Milestone 5:** Ekstraksi *bounding box* teks, indeks spasial (`rstar`), fitur *Select/Copy* (`arboard`), dan *Search* (`Ctrl+F`).