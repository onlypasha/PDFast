# PDFast

[Bahasa Indonesia](#bahasa-indonesia) · [English](#english) · [Pintasan / Shortcuts](#pintasan-shortcuts) · [Build](#build)

## Bahasa Indonesia

**Baca hingga delapan PDF secara offline dalam satu jendela.** Buka laporan dan lampirannya di tab terpisah. Perbesar tabel di lampiran. Saat Anda kembali ke laporan, posisi baca dan tingkat zoom tetap sama.

PDFast adalah pembaca PDF desktop untuk Windows x64 dengan antarmuka berbahasa Inggris. PDFast memproses dokumen di komputer Anda tanpa memerlukan akun.

**[Unduh PDFast v0.3.1 untuk Windows x64](https://github.com/onlypasha/PDFast/releases/tag/v0.3.1)** · [Panduan verifikasi dan migrasi](docs/SIGNED_UPDATES.md)

### Sebelum menjalankan PDFast

1. Unduh `pdfast-windows-x86_64.exe`, `pdfast-update.txt`, dan `pdfast-update.txt.minisig` ke satu folder kosong.
2. Konfirmasikan versi dan kunci publik Ed25519 lengkap melalui saluran tepercaya milik penerbit di luar GitHub.
3. Ikuti [langkah verifikasi di PowerShell 7](docs/SIGNED_UPDATES.md#migrasi-satu-kali-dari-v022). Pastikan tanda tangan Minisign pada manifest valid serta ukuran dan SHA-256 EXE cocok. Tunggu pesan `Terverifikasi PDFast 0.3.1` sebelum menjalankan EXE.

**Pengguna v0.2.2 dan prarilis v0.3.0 perlu bermigrasi secara manual satu kali.** Tutup PDFast sebelum mengganti EXE. Hindari tombol pembaruan versi lama. Cadangkan EXE lama dan gunakan profil yang sama agar posisi baca tetap tersimpan.

### Membaca dan mencetak

Seret beberapa PDF ke jendela atau pilih **File → Open PDF…**. Tekan `F4` untuk melihat gambar mini di **Pages** atau memilih bab di **Contents**. Gunakan `Ctrl+F` untuk mencari frasa, termasuk yang terpisah oleh pergantian baris pada halaman yang sama. Untuk mencari teks pada PDF yang hanya berisi gambar, jalankan OCR di aplikasi lain terlebih dahulu.

Setiap tab memiliki pengaturan zoom, rotasi, dan filter sendiri. Saat mencetak di Windows, PDFast mengikuti rotasi tab dan memakai warna asli dokumen. Filter **Sepia** dan **Dark** serta sorotan pencarian hanya muncul di layar.

Pilih salah satu dari 10 dokumen terakhir di **File → Recent Files** untuk melanjutkan bacaan. Secara bawaan, PDFast menyimpan riwayat dan posisi baca di `%LOCALAPPDATA%\PDFast\history.tsv` pada Windows. Pilih **Clear Recent Files** di menu tersebut untuk menghapus keduanya. PDFast tidak menyimpan kata sandi dokumen ke disk.

### Privasi dan pembaruan

PDFast tidak mengirim telemetri aplikasi. Di Windows, proses terpisah dalam AppContainer menangani pembacaan dan perenderan PDF. Proses utama tetap memiliki izin pengguna. Baca [batas perlindungan dan cara melaporkan kerentanan](SECURITY.md).

Di Windows x64, PDFast dengan kunci publik tertanam memeriksa GitHub saat aplikasi dibuka dan setiap 24 jam. Permintaan ini tidak menyertakan lokasi file, riwayat, atau isi PDF. PDFast memverifikasi tanda tangan manifest sebelum menawarkan **Update & Restart**. Atur `PDFAST_NO_UPDATE_CHECK=1` sebelum membuka aplikasi untuk menonaktifkan pemeriksaan otomatis. Anda tetap bisa memilih **File → Check for Updates**.

### Hasil uji Windows v0.3.0

Dalam [pengujian lokal](docs/PERFORMANCE_030.md), PDFast membuka 109 PDF publik dan merender seluruh halaman sampel pada 108 dokumen. Satu hasil pindai melampaui batas piksel. Uji delapan tab menggunakan dokumen sintetis. Puncak penggunaan memori privat gabungan mencapai **43,12 MB untuk teks** dan **59,50 MB untuk hasil pindai**. Pengujian melalui Remote Display belum membuktikan 60 FPS stabil. Uji cetak hanya mencakup rasterisasi.

[Pintasan dan menu](#pintasan-shortcuts) · [Kompilasi dari kode sumber](#build) · [Kontribusi](CONTRIBUTING.md) · [Lisensi Apache 2.0](LICENSE)

## English

**Read up to eight PDFs offline in one window.** Open a report and its appendix in separate tabs. Zoom in on a table in the appendix, then switch back. The report keeps its own zoom level and reading position.

PDFast is a desktop PDF reader for Windows x64 with an English interface. It processes documents on your computer without requiring an account.

**[Download PDFast v0.3.1 for Windows x64](https://github.com/onlypasha/PDFast/releases/tag/v0.3.1)** · [Verification and migration guide in Indonesian](docs/SIGNED_UPDATES.md)

### Before you run PDFast

1. Download `pdfast-windows-x86_64.exe`, `pdfast-update.txt`, and `pdfast-update.txt.minisig` into an empty folder.
2. Confirm the version and the full Ed25519 public key with the publisher through a trusted channel outside GitHub.
3. Follow the [PowerShell 7 verification steps](docs/SIGNED_UPDATES.md#migrasi-satu-kali-dari-v022). Check the manifest’s Minisign signature and match the EXE’s size and SHA-256 hash against the manifest. Wait for `Terverifikasi PDFast 0.3.1` (verified) before running the EXE.

**Upgrading from v0.2.2 or the v0.3.0 preview requires a one-time manual migration.** Close PDFast before replacing the EXE. Skip the old update button. Back up the old EXE and keep the same profile to preserve your reading positions.

### Reading and printing

Drop several PDFs into the window or choose **File → Open PDF…**. Press `F4` to browse thumbnails in **Pages** or jump to a chapter in **Contents**. Use `Ctrl+F` to find a phrase even when it spans two lines on the same page. Image-only scans need OCR in another application before you can search them.

Each tab has its own zoom, rotation, and color filter. On Windows, PDFast prints in the document’s original colors and respects the tab’s rotation. **Sepia** and **Dark** filters and search highlights stay on screen.

Choose **File → Recent Files** to pick up where you left off in any of your last 10 documents. On Windows, PDFast stores file history and reading positions in `%LOCALAPPDATA%\PDFast\history.tsv` by default. Choose **Clear Recent Files** in that menu to remove both. PDFast never saves document passwords to disk.

### Privacy and updates

PDFast sends no application telemetry. On Windows, a separate process parses and renders PDFs inside an AppContainer. The main process retains your user permissions. Read about [security limits and vulnerability reporting](SECURITY.md).

On Windows x64, builds with an embedded public key check GitHub at startup and every 24 hours. These requests exclude file paths, reading history, and PDF contents. PDFast verifies the manifest signature before offering **Update & Restart**. Set `PDFAST_NO_UPDATE_CHECK=1` before launch to disable automatic checks. You can still use **File → Check for Updates**.

### Windows test results for v0.3.0

In a [local test](docs/PERFORMANCE_030.md), PDFast opened 109 public PDFs and rendered every sampled page in 108 of them. One scan exceeded the pixel limit. With eight tabs of synthetic documents, combined private memory peaked at **43.12 MB for text** and **59.50 MB for scans**. The Remote Display tests did not establish a steady 60 FPS. Print tests covered rasterization only.

[Shortcuts and menus](#pintasan-shortcuts) · [Build from source](#build) · [Contributing](CONTRIBUTING.md) · [Apache License 2.0](LICENSE)

## Pintasan (Shortcuts)

| Bahasa Indonesia | English | Tombol atau menu / Keys or menu |
| --- | --- | --- |
| Buka PDF | Open PDFs | `Ctrl+O` |
| Tutup tab | Close tab | `Ctrl+W` |
| Tab berikutnya / sebelumnya | Next / previous tab | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Ubah urutan tab | Reorder tabs | Seret judul tab / Drag the tab title |
| Cari teks | Find text | `Ctrl+F` |
| Hasil berikutnya / sebelumnya | Next / previous match | `F3` / `Shift+F3` |
| Salin teks yang dipilih | Copy selected text | `Ctrl+C` |
| Tutup pencarian atau batalkan seleksi | Close search or clear selection | `Esc` |
| Tampilkan atau sembunyikan panel samping | Toggle the sidebar | `F4` |
| Halaman sebelumnya / berikutnya | Previous / next page | `Page Up` / `Page Down` |
| Halaman pertama / terakhir | First / last page | `Home` / `End` |
| Lompat ke halaman | Go to page | `Ctrl+G` → nomor / number → `Enter` |
| Perbesar / perkecil | Zoom in / out | `Ctrl++` / `Ctrl+-` |
| Ukuran aktual | Actual size | `Ctrl+0` |
| Sesuaikan lebar atau halaman | Fit width or page | **View → Fit to width** / **Fit to page** |
| Putar searah jarum jam | Rotate clockwise | `Ctrl+R` |
| Filter halaman per tab | Page filter per tab | Ikon lingkaran setengah terisi / Half-filled circle → **Original**, **Sepia**, **Dark** |
| Tema gelap | Dark theme | **View → Dark theme** |
| Layar penuh | Toggle full screen | `F11` |
| Cetak di Windows | Print on Windows | `Ctrl+P` |
| Pilih pembaca bawaan Windows | Set the default Windows reader | **File → Set as default reader…** |

Di macOS, gunakan `Command` untuk pintasan dokumen. On macOS, use `Command` for document shortcuts.

## Build

**ID** · Gunakan Rust stable dan linker untuk platform Anda. Di Windows, gunakan MSVC dan Visual Studio Build Tools dengan **Desktop development with C++** serta Windows SDK. Dukungan Linux dan macOS masih eksperimental.

**EN** · Use stable Rust and a linker for your platform. On Windows, use MSVC and Visual Studio Build Tools with **Desktop development with C++** and the Windows SDK. Linux and macOS support is experimental.

```powershell
cargo build --release --locked --bin pdfast
.\target\release\pdfast.exe "C:\Documents\Report.pdf" "C:\Documents\Appendix.pdf"
```

Linux / macOS · `./target/release/pdfast`

**ID** · Gunakan `PDFAST_PROFILE_DIR` untuk memisahkan profil pengujian dari riwayat bacaan Anda.

**EN** · Set `PDFAST_PROFILE_DIR` to keep a test profile separate from your reading history.

### Pemeriksaan lokal / Local checks

```sh
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

### Kode dan pengukuran / Code and benchmarks

| Crate | Bahasa Indonesia | English |
| --- | --- | --- |
| [`pdf-app`](crates/pdf-app) | Antarmuka egui, tab, pencarian, dan cache GPU | egui interface, tabs, search, and GPU cache |
| [`pdf-core`](crates/pdf-core) | Pemrosesan PDF dengan Hayro, ekstraksi teks, dan perenderan | PDF parsing with Hayro, text extraction, and rendering |
| [`pdf-windows`](crates/pdf-windows) | Isolasi proses dan pencetakan melalui Win32 | Process isolation and Win32 printing |

[Arsitektur / Architecture](docs/ARCHITECTURE.md) · [Benchmark](docs/BENCHMARK.md) · [Profil memori / Memory profile](docs/MEMORY_PROFILE.md) · [DX12](docs/DX12_EVALUATION.md) · [CI](.github/workflows/ci.yml)

<details>
<summary>Dokumentasi teknis lainnya / More technical documentation</summary>

- [Spesifikasi produk / Product requirements](docs/PRD.md)
- [Fitur desktop / Desktop features](docs/PHASE25.md)
- [Batas sumber daya / Resource limits](docs/PHASE3.md)
- [Uji penggunaan harian / Daily use tests](docs/DAILY_USE.md)
- [Performa / Performance v0.2.2](docs/PERFORMANCE_022.md) · [v0.2.1](docs/PERFORMANCE_021.md)

</details>

## Lisensi (License)

Kode PDFast menggunakan [Apache License 2.0](LICENSE). Dependensi dan font memiliki [lisensi masing-masing](docs/AUDIT_023.md).

PDFast uses the [Apache License 2.0](LICENSE). Dependencies and bundled fonts retain [their own licenses](docs/AUDIT_023.md).
