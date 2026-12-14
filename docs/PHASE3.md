# PDFast Fase 3 — Batas pemrosesan dokumen

14 Desember 2026 · Windows x64

## Dampak bagi pembaca

PDFast memeriksa halaman saat pertama kali dibutuhkan. Jika gambar, konten atau struktur halaman melampaui batas, halaman tersebut ditandai tidak tersedia. Halaman lainnya tetap dapat dibaca. Pencarian menandai hasil yang tidak lengkap. Jika decoder berhenti, mencapai batas memori, atau tidak menjawab dalam 12 detik, tab menampilkan pesan kegagalan. Menutup tab lain bisa membantu jika kuota gabungan tidak cukup untuk membuka dokumen baru.

Fase ini mempertahankan pembacaan tanpa mesin JavaScript. PDFast hanya memakai tujuan lokal untuk navigasi bookmark. Aksi JavaScript, pembukaan URL dan peluncuran aplikasi dari dokumen tidak diteruskan ke sistem operasi. Pemeriksaan versi GitHub adalah fungsi aplikasi terpisah dan tidak berjalan dalam proses PDF. Anotasi opsional yang mengubah dokumen belum diterapkan.

## Batas yang diterapkan

| Bagian | Batas |
| --- | --- |
| Masukan | 512 MiB per file, 20.000 halaman, sisi halaman 1–100.000 poin |
| Proses PDF di Windows | Memori komit maksimal 96 MiB ditambah ukuran file, satu proses per Job Object |
| Satu jendela | 8 tab, total anggaran proses PDF 896 MiB. Kuota ini tidak langsung dialokasikan |
| Permintaan lintas proses | 12 detik per permintaan, pesan masukan maksimal 256 KiB dan respons JSON hingga 8 MiB |
| Bitmap hasil render | Sisi 4.096 piksel, maksimal 4.194.304 piksel RGBA atau 16 MiB. Tile biasanya 512 × 512 piksel |
| Gambar sumber | Sisi 8.192 piksel, maksimal 16.777.216 piksel per gambar. Anggaran 33.554.432 piksel untuk resource gambar dan anggaran terpisah sebesar itu untuk operasi menggambar per halaman |
| Pemeriksaan struktur halaman | Hingga 1.024 stream, kedalaman 16 dan 5 filter per stream yang diperiksa. Siklus referensi ditolak |
| Konten halaman | Anggaran konten 16 MiB dan gabungan 64 MiB saat pemeriksaan awal. Penghitungan Flate langsung memakai buffer streaming |
| Kompleksitas | Hingga 500.000 elemen path dan glyph yang teramati saat pemeriksaan per halaman |
| Teks | 64 KiB teks dan 16.384 posisi glyph per halaman terindeks, 25.000 hasil pencarian, penyalinan 4 MiB |
| Bookmark | Hingga 4.096 item dan 512 KiB gabungan judul |
| Cache tekstur PDF | 8–48 MiB sesuai area kerja, hingga 512 entri |

## Implementasi dan batas jaminan

- [Proses dokumen](../crates/pdf-app/src/worker/isolated.rs) menggunakan executable yang sama. Path dan kata sandi melewati pipe setelah proses dibatasi. Parser, ekstraksi teks, bookmark, thumbnail, render layar, dan rasterisasi cetak berjalan di proses tersebut. Setiap dokumen memproses satu permintaan pada satu waktu. Pencarian dipecah menjadi kelompok delapan halaman. Batas waktu berlaku per kelompok. Piksel masuk ke buffer tujuan yang ukurannya ditentukan oleh pemanggil.
- [Pembatas Windows](../crates/pdf-windows/src/lib.rs) memasang Job Object sebelum mengirim file. Bila pemasangan gagal, aplikasi menolak membuka file. Windows menghentikan worker saat handle Job terakhir dilepas. Batas komit berlaku untuk alokasi proses PDF termasuk pustaka native yang dimuat, terpisah dari sasaran RAM privat aktif 80 MB untuk beban baca standar.
- Pada Unix, worker mencoba menetapkan batas ruang alamat sebesar ukuran file ditambah 224 MiB memakai rlimit sebelum membaca PDF. Implementasi Linux dan macOS belum diuji. Tidak ada pembatasan hak akses sistem berkas atau jaringan setara sandbox OS.
- [Pemeriksaan resource](../crates/pdf-core/src/security.rs) memakai objek PDF yang sudah diurai. Untuk stream dengan Flate sebagai filter pertama, jumlah byte keluar dihitung sampai batas ditambah satu. JPEG langsung diperiksa juga lewat header. Untuk rantai lain ukuran awal dihitung dari byte masukan. Batas tersebut tidak mengukur semua tahap perantara, data font, object stream, atau semua codec. Batas proses melindungi jalur itu dalam aplikasi desktop. Pemanggil mandiri pustaka pdf-core tidak otomatis memperoleh Job Object.
- [Pemeriksaan operasi gambar](../crates/pdf-core/src/text_index.rs) dilakukan sekali per halaman, termasuk dimensi gambar inline yang dilaporkan interpreter. PDF legal yang sangat kompleks dapat ikut ditolak. Pemeriksaan ukuran file dan jumlah halaman saja tidak cukup untuk mencegah lonjakan alokasi selama parsing.
- Memori jendela, driver, cache GPU, dan spooler printer berada di luar kuota proses PDF. Beberapa tab, gambar besar, dan layar beresolusi tinggi dapat melampaui sasaran pemakaian normal. Pengamanan ini mengurangi dampak kegagalan dan tidak menjamin semua PDF dapat dibuka.

## Pengujian

Di Windows x64, 38 tes lulus. Satu tes verifikasi rilis GitHub dilewati karena memerlukan jaringan. Format dan Clippy lulus dengan peringatan diperlakukan sebagai kesalahan.

Tes menggunakan deklarasi gambar di batas ukuran, bitmap keluaran kecil, siklus resource, aksi dokumen inert, rentang byte di luar batas, dan data Flate kecil dengan ambang uji rendah. [Uji proses](../crates/pdf-app/tests/worker.rs) membandingkan piksel dengan renderer langsung, memeriksa pemulihan indeks posisi, pencarian, bookmark, penyalinan lintas halaman dan password. Uji Windows terpisah memastikan permintaan 64 MiB gagal dalam proses yang dibatasi 32 MiB.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked --bin pdfast
cargo build --release --locked --example frame_budget
```

Tes watchdog membiarkan proses anak menunggu pesan pertama, kemudian memeriksa bahwa pipe tertutup saat tenggat terlewati. Tes ini tidak memerlukan PDF berbahaya.

## Benchmark jendela Windows

Benchmark menggunakan build x64 sebelum kenaikan nomor versi ke v0.2.0, berukuran 17.318.400 byte dengan SHA-256 `9EB88CACB9AD94B2BA41303751FD6EF7CF2CD62BEDAE715CD39D5CE278958D16`. Untuk memverifikasi unduhan publik, pakai `SHA256SUMS.txt` di [rilis v0.2.0](https://github.com/onlypasha/PDFast/releases/tag/v0.2.0).

[Empat sesi DX12](profiling/phase3.csv) memakai satu dokumen per sesi, panel Pages terbuka, dan pencarian “brown fox”. Dokumen teks menghasilkan 2.000 kecocokan dan scan JPEG menghasilkan nol. Setiap sesi mencakup 300 interval scroll, 300 zoom, dan 300 scroll pada zoom tinggi. Aplikasi juga merasterisasi halaman pertama untuk simulasi cetak tanpa mengirim pekerjaan ke printer.

| Dokumen | Sesi | Privat diam | Puncak privat | UI + proses PDF saat puncak privat | Puncak total | FPS scroll | FPS zoom | FPS scroll zoom tinggi |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Teks 100 halaman | 2 | 42,47 MB | 58,75 MB | 53,46 + 5,29 MB | 111,59 MB | 32,00 | 32,01 | 32,00 |
| JPEG 12 halaman | 2 | 43,00 MB | 77,15 MB | 47,23 + 29,92 MB | 128,07 MB | 32,00 | 32,00 | 32,00 |

Pengukuran menjumlahkan PrivateWorkingSetSize jendela dan proses PDF pada sampel yang sama setiap sekitar 25 ms. Nilai diam memakai median. Puncak memakai sampel tertinggi sepanjang sesi dan dapat melewatkan lonjakan yang lebih singkat. Satuan MB desimal. Puncak total menjumlahkan working set termasuk memori bersama yang bisa terhitung dua kali. Keempat sesi memenuhi target 80 MB untuk RAM privat. Puncak total melewatinya.

Windows melaporkan Intel Iris Xe 59 Hz dan Microsoft Remote Display Adapter 32 Hz. Rata-rata jendela sekitar 32 FPS, konsisten dengan interval layar jarak jauh 31,25 ms. Seluruh 3.600 interval gerakan melebihi 16,67 ms. P99 mencapai 33,56 ms untuk teks dan 33,13 ms untuk scan. Tidak ada area kosong yang dilaporkan. Aplikasi memakai pratinjau selama zoom dan pada 2 dari 600 frame scroll zoom tinggi untuk teks serta 62 dari 600 untuk scan.

Rasterisasi cetak memerlukan 53,49–85,67 ms untuk teks dan 355,41–357,50 ms untuk scan. Waktu ini meningkat dari [Fase 2.5](PHASE25.md) yang mencatat 19,23–26,90 ms dan 156,69–177,84 ms pada skenario serupa. Pengukuran mencakup pemindahan hasil render dari proses anak, tanpa dialog dan antrean cetak.

## Waktu render tanpa presentasi layar

[Pengujian terpisah](profiling/phase3-budget.csv) menjalankan dua sesi per dokumen pada Intel Iris Xe dengan target 60 iterasi per detik. [Program uji](../crates/pdf-app/src/frame_budget.rs) memperbarui UI, mengunggah tekstur, menggambar ke tekstur DX12 1325 × 975 piksel dan menunggu GPU selesai. Kolom waktu kerja mengecualikan jeda untuk mengatur laju iterasi. Proses PDF tetap berjalan asinkron sehingga pratinjau bisa tampil selama menunggu tile detail.

| Dokumen | Median kerja | P99 kerja | Terlama | Kerja > 16,67 ms | Iterasi/detik |
| --- | ---: | ---: | ---: | ---: | ---: |
| Teks 100 halaman | 4,74 ms | 13,87 ms | 41,25 ms | 13 dari 1.800 | 59,79 |
| JPEG 12 halaman | 4,19 ms | 9,07 ms | 22,95 ms | 2 dari 1.800 | 60,00 |

Sebagian sesi teks pertama berbarengan dengan tes otomatis. Ada 6 frame teks yang melampaui anggaran kerja pada sesi pertama dan 7 pada pengulangan setelah semua tes selesai. Dari 13 frame tersebut, 11 terjadi saat scroll biasa. Jika jeda pengaturan laju ikut dihitung, ada 39 interval di atas 20 ms untuk kedua dokumen. Pengukuran ini belum membuktikan 60 FPS stabil di monitor lokal. Verifikasi berikutnya perlu memakai sesi Windows langsung dengan layar 60 Hz atau lebih.

## Mengulang benchmark

Jalankan dalam PowerShell dari root proyek setelah kedua build rilis di atas selesai. Gunakan Python 3.10+, Pillow, ReportLab dan font Arial. Pertahankan ukuran jendela dan biarkan setiap perintah selesai sebelum melanjutkan.

```powershell
python tools/daily_use.py --fixtures-only
$env:PDFAST_BENCH_FIND='brown fox'
$env:PDFAST_BENCH_PRINT='1'
python tools/benchmark.py target/daily/scan.pdf --desktop --label p3-scan --repeat 2
python tools/benchmark.py target/daily/text.pdf --desktop --label p3-text --repeat 2
python tools/phase2_results.py --phase3 --repeat 2
python tools/benchmark.py target/daily/text.pdf --desktop --label p3-budget-text --repeat 2 --exe target/release/examples/frame_budget.exe
python tools/benchmark.py target/daily/scan.pdf --desktop --label p3-budget-scan --repeat 2 --exe target/release/examples/frame_budget.exe
python tools/phase2_results.py --phase3 --offscreen --repeat 2
$env:PDFAST_BENCH_FIND=$null
$env:PDFAST_BENCH_PRINT=$null
```
