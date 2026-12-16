# PDFast

Pembaca PDF desktop dengan antarmuka berbahasa Inggris. Dokumen dibaca secara lokal dan tetap dapat dibuka tanpa koneksi internet. PDFast menggunakan Rust, egui, eframe, wgpu, Hayro, dan rstar. Tidak ada WebView, mesin JavaScript, akun, atau telemetri aplikasi.

**Status v0.2.3 · Dalam pengembangan.** Tautan unduhan mengarah ke rilis stabil publik. Windows x64 adalah platform yang sudah diuji dengan jendela aplikasi. Linux dan macOS masih eksperimental. Pengujian otomatis pada Ubuntu tidak membuktikan bahwa interaksi desktop berjalan dengan baik.

**Keamanan dokumen.** Proses PDF terpisah memiliki batas sumber daya. Worker masih berjalan dengan izin pengguna dan belum memiliki sandbox untuk akses file atau jaringan. Updater masih memercayai metadata GitHub. Baca [batas perlindungan dan cara melapor](SECURITY.md).

**Bukti performa.** Pada [uji v0.2.2](docs/PERFORMANCE_022.md) dengan delapan tab PDF sintetis di satu mesin Windows, puncak RAM privat mencapai 40,57 MB untuk teks dan 60,65 MB untuk scan. Angka ini belum diukur ulang untuk v0.2.3. Sekitar 60 iterasi/detik dicapai tanpa presentasi layar. Jendela aktual berjalan sekitar 32 FPS pada sesi tersebut. Uji cetak mencakup rasterisasi tanpa printer fisik.

## Unduh dan perbarui di Windows x64

Unduh [pdfast.exe](https://github.com/onlypasha/PDFast/releases/latest/download/pdfast.exe) dari [rilis stabil terbaru](https://github.com/onlypasha/PDFast/releases/latest). Simpan di folder yang bisa kamu tulisi dan jalankan langsung. Untuk memeriksa unduhan, cocokkan hasil `Get-FileHash .\pdfast.exe -Algorithm SHA256` dengan `SHA256SUMS.txt` pada rilis yang sama.

PDFast memeriksa versi stabil di GitHub beberapa detik setelah jendela utama dibuka dan setiap 24 jam selama aplikasi berjalan. Pemeriksaan mengirim permintaan HTTPS dengan versi aplikasi tanpa menyertakan path, riwayat, atau isi PDF. Jika offline, pemeriksaan otomatis dilewati tanpa mengganggu pembacaan. Untuk menonaktifkannya, atur `PDFAST_NO_UPDATE_CHECK=1` sebelum menjalankan aplikasi. **File → Check for Updates** tetap tersedia untuk pemeriksaan manual.

Pilih **Update & Restart** untuk mengunduh pembaruan atau **Later** untuk menunda. Unduhan dapat dibatalkan. Aplikasi memeriksa ukuran, SHA-256 dari metadata GitHub dan format Windows x64 sebelum mengganti executable, lalu membuka kembali dokumen. Kata sandi tetap harus dimasukkan ulang. Versi lama tersimpan dalam folder `PDFast-backup-v…` di samping aplikasi. Jika versi baru gagal membuka jendela, tutup PDFast dan salin cadangan ke lokasi executable semula.

Rilis berikutnya perlu memakai tag stabil `vMAJOR.MINOR.PATCH` yang sama dengan versi Cargo, menyertakan aset Windows x64 bernama `pdfast.exe` dengan digest SHA-256 di GitHub, serta menandainya sebagai rilis terbaru setelah aset siap. Batas executable updater adalah 64 MiB. Verifikasi ini bergantung pada metadata GitHub dan bukan tanda tangan penerbit independen.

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
