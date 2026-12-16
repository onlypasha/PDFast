# PDFast

Pembaca PDF desktop dengan antarmuka berbahasa Inggris. Dokumen dibaca secara lokal dan tetap dapat dibuka tanpa koneksi internet. PDFast menggunakan Rust, egui, eframe, wgpu, Hayro, dan rstar. Tidak ada WebView, mesin JavaScript, akun, atau telemetri aplikasi.

**[Prarilis v0.3.0 untuk pengujian Windows x64](https://github.com/onlypasha/PDFast/releases/tag/v0.3.0).** Build ini belum ditandatangani dengan Minisign dan updater dinonaktifkan. SHA-256 membantu memeriksa integritas unduhan tanpa membuktikan identitas penerbit. Untuk penggunaan harian, tunggu paket bertanda tangan. Linux dan macOS masih eksperimental.

**Keamanan dokumen.** Proses PDF terpisah memiliki batas sumber daya. Pada Windows v0.3.0, setiap worker berjalan di AppContainer tanpa kapabilitas tambahan. Unix dan rilis publik v0.2.2 belum memiliki perlindungan ini. Build pengembangan ini belum memiliki kunci publik produksi sehingga updater dinonaktifkan. Baca [batas perlindungan dan cara melapor](SECURITY.md).

**Hasil lokal v0.3.0.** Pada [uji Windows](docs/PERFORMANCE_030.md), 108 dari 109 PDF publik berhasil merender halaman sampel. Satu scan melebihi batas piksel. Pada delapan tab sintetis, puncak RAM privat gabungan mencapai 43,12 MB untuk teks dan 59,50 MB untuk scan. RFC 9000 mencapai 46,89 MB. Jendela di sesi Remote Display belum mencapai 60 FPS. Pengujian cetak hanya mencakup rasterisasi.

## Unduh dan perbarui di Windows x64

[Rilis stabil](https://github.com/onlypasha/PDFast/releases/latest) terakhir saat dokumen ini ditulis adalah v0.2.2. Versi itu belum memverifikasi tanda tangan. **Pengguna v0.2.2 dan prarilis v0.3.0 perlu migrasi manual** setelah rilis bertanda tangan tersedia. Ikuti [panduan verifikasi dan migrasi](docs/SIGNED_UPDATES.md) sebelum menjalankan unduhan. Jangan gunakan tombol update versi lama untuk transisi ini.

Pada build v0.3.0 yang dikompilasi dengan kunci publik tepercaya, PDFast memeriksa GitHub saat startup dan setiap 24 jam. Permintaan HTTPS tidak menyertakan path, riwayat atau isi PDF. Aplikasi memeriksa manifest dan tanda tangan Minisign sebelum menawarkan versi baru. Pilih **Update & Restart** untuk mengunduh executable atau **Later** untuk menunda. Versi lama dicadangkan di folder `PDFast-backup-v…` sebelum penggantian.

`PDFAST_NO_UPDATE_CHECK=1` menonaktifkan pemeriksaan otomatis. **File → Check for Updates** tersedia hanya pada build yang memiliki kunci tepercaya. Kunci publik ditanam saat kompilasi. Salinan file kunci di samping aplikasi tidak mengaktifkan updater.

## Menjalankan

Gunakan Rust stable beserta linker platform. Untuk Windows gunakan toolchain MSVC dan Visual Studio Build Tools dengan komponen Desktop development with C++ serta Windows SDK. Konfigurasi build memilih DirectX 12 di Windows, Metal di macOS, dan Vulkan atau OpenGL ES di Linux.

```powershell
cargo build --release --locked
.\target\release\pdfast.exe
.\target\release\pdfast.exe "C:\Documents\Example.pdf" "C:\Documents\Second.pdf"
```

Di Linux atau macOS, jalankan `./target/release/pdfast`. Untuk pengembangan gunakan `cargo run --locked -- path/to/file.pdf`. Buka satu atau beberapa file lewat **File → Open PDF**, tarik file dari pengelola berkas, atau berikan path lewat CLI. Masukkan kata sandi dokumen terkunci di tab yang sesuai. PDFast tidak menyimpan kata sandi ke disk.

## Kontrol

| Aksi | Kontrol |
| --- | --- |
| Cetak di Windows | Ctrl+P atau File → Print… |
| Buka kembali PDF dari posisi terakhir | Recent Files di layar awal atau File → Recent Files |
| Hapus riwayat beserta posisi tersimpan | File → Recent Files → Clear Recent Files |
| Ubah urutan tab | Seret judul tab ke kiri atau kanan |
| Layar penuh | F11, lalu F11 atau Esc untuk keluar |
| Pilih pembaca PDF bawaan Windows | File → Set as default reader… lalu pilih PDFast untuk .pdf di Settings |
| Cari teks di tab aktif | Ctrl+F atau ikon kaca pembesar |
| Hasil berikutnya atau sebelumnya | Enter atau Shift+Enter di kolom pencarian, F3 atau Shift+F3 selama pencarian terbuka |
| Pilih dan salin teks | Seret dari awal hingga akhir teks lalu Ctrl+C |
| Tutup pencarian atau batalkan seleksi | Esc |
| Tampilkan panel Pages dan Contents | F4 atau ikon sidebar di samping View |
| Buka, tutup tab, pindah tab | Ctrl+O, Ctrl+W, Ctrl+Tab atau Ctrl+Shift+Tab |
| Halaman sebelumnya atau berikutnya | Page Up atau Page Down |
| Halaman pertama atau terakhir | Home atau End |
| Lompat ke halaman | Ctrl+G, ketik nomor, lalu Enter |
| Perbesar atau perkecil | Ctrl dan roda mouse, Ctrl++ atau Ctrl+− |
| Ukuran aktual | Ctrl+0 atau klik persentase |
| Sesuaikan lebar atau halaman | View → Fit to width atau Fit to page |
| Putar searah jarum jam | Ctrl+R |
| Filter halaman per tab | Ikon lingkaran setengah terisi → Original, Sepia, Dark |
| Tema aplikasi | Ikon matahari atau bulan |

Pada macOS gunakan Command untuk pintasan dokumen. Setiap tab memiliki posisi baca, zoom, rotasi, dan filter sendiri.

Satu profil memakai satu jendela. Membuka PDF lain dari Explorer atau CLI menambahkan tab. Jika path yang sama sudah terbuka, PDFast mengaktifkan tab tersebut. Riwayat mencakup 10 dokumen terakhir yang berhasil dibuka, berikut halaman, posisi, zoom, dan rotasi. Tema serta mode zoom terakhir juga disimpan. Di Windows data ini berupa teks lokal di `%LOCALAPPDATA%\PDFast\history.tsv`. Gunakan `PDFAST_PROFILE_DIR` untuk profil terpisah.

Dialog cetak Windows mendukung semua halaman atau satu rentang. PDFast mencetak warna asli mengikuti rotasi tab. Filter baca, seleksi, dan sorotan pencarian hanya muncul di layar. Lihat [fitur dan hasil pengukuran Fase 2.5](docs/PHASE25.md).

Pencarian mengabaikan kapitalisasi dan merapatkan spasi termasuk pergantian baris dalam satu halaman. Hasil aktif berwarna oranye dan hasil lain kuning. Seleksi teks berwarna biru. Klik thumbnail di **Pages** atau entri bookmark di **Contents** untuk berpindah halaman. Panel bisa diubah lebarnya. PDF gambar tanpa teks memerlukan OCR di luar aplikasi.

## Implementasi

- `pdf-app` menangani jendela, delapan tab, pencarian, seleksi, pratinjau, dan cache GPU. Tab biasa melepas worker dan cache saat ditinggalkan. Tab berkata sandi dan tab yang sedang mencetak tetap aktif.
- `pdf-core` membaca PDF dengan Hayro, membatasi pekerjaan render, mengekstrak teks dan menyiapkan data piksel. Worker mengirim data tampilan melalui pipe. Format penyimpanan mengikuti isi gambar.
- `pdf-windows` menangani Job Object, integrasi jendela, pendaftaran pembaca dan pencetakan lewat Win32.

Lihat [arsitektur aktual](docs/ARCHITECTURE.md), [PRD](docs/PRD.md) dan [pengujian batas sumber daya](docs/PHASE3.md).

## Verifikasi

Pada v0.2.2, PDFast mendekode scan JPEG yang memenuhi syarat langsung ke RGBA. Cache layar memilih format per tile berdasarkan warna asli. Tile abu-abu opak memakai R8, area seragam cukup digambar sebagai bidang warna, dan gambar berwarna tetap mempertahankan warna aslinya. Cetak tetap menggunakan raster penuh tanpa pengurangan warna.

Lihat [pengukuran RAM dan performa v0.2.2](docs/PERFORMANCE_022.md) dan [pembanding v0.2.1](docs/PERFORMANCE_021.md) untuk hasil delapan tab, scroll, zoom dan simulasi cetak.

Untuk perbandingan dengan Fase 1, lihat [kesiapan pemakaian harian](docs/DAILY_USE.md) untuk hasil pengujian PDF teks, JPEG, beberapa tab, serta siklus buka dan tutup.

Untuk mengukur RAM dan waktu frame di Windows, lihat [panduan dan hasil benchmark](docs/BENCHMARK.md).
Rincian penggunaan RAM grafis, UI, parser, renderer, dan worker tersedia di [profil memori per komponen](docs/MEMORY_PROFILE.md).
Lihat [evaluasi wgpu dan DX12](docs/DX12_EVALUATION.md) untuk perbandingan batas descriptor, penggunaan ulang tekstur, dan RAM setelah tab ditutup.

```powershell
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

PDF sintetis di `crates/pdf-core/tests/fixtures` memakai password uji `reader` untuk RC4-128, AES-128, dan AES-256. Tes juga membandingkan hasil render sebagian dengan piksel halaman penuh, memeriksa rotasi, filter, batas input, konversi koordinat, dan cakupan tile.

[CI](.github/workflows/ci.yml) memeriksa format, Clippy, tes dan build Windows serta Ubuntu. Audit dependensi dan tes render acak juga dijadwalkan setiap hari. Lihat [panduan kontribusi](CONTRIBUTING.md) untuk mengulang pemeriksaan lokal.

## Lisensi

Kode PDFast tersedia di bawah [Apache License 2.0](LICENSE). Dependensi dan font yang disertakan memiliki lisensi masing-masing. Lihat [catatan audit](docs/AUDIT_023.md).
