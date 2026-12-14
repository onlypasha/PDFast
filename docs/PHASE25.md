# PDFast Fase 2.5

14 Desember 2026 · Windows · Intel Iris Xe · DirectX 12 · 1060 × 780 poin · skala 125%

## Pemakaian harian

- **Ctrl+P** atau **File → Print…** membuka dialog cetak Windows. Pilih printer dan semua halaman atau satu rentang. Untuk halaman aktif, pilih rentang yang sudah diisi dengan nomor halaman tersebut. Pengaturan kertas, orientasi, dan salinan mengikuti driver. Selama pencetakan, bilah bawah menampilkan halaman dan tombol Cancel. Halaman yang sudah diproses printer mungkin tetap keluar.
- **Recent Files** menampilkan hingga 10 dokumen pada layar awal dan menu File. Arahkan kursor ke nama file untuk melihat path lengkap. PDF gagal dibuka dan dokumen yang masih terkunci tidak masuk riwayat. Jika file sudah berpindah, buka dari lokasi barunya.
- **Posisi baca** dipulihkan saat membuka kembali file dengan path sama. PDFast menyimpan nomor halaman, posisi relatif di dalam halaman, rotasi, mode fit, dan tingkat zoom. Bila jumlah halaman berkurang, halaman tujuan dibatasi sampai halaman terakhir. Dokumen baru memakai mode zoom terakhir. Filter warna, seleksi, dan kueri pencarian berlaku selama sesi.
- **Clear Recent Files** menghapus daftar dan posisi baca, termasuk untuk tab yang masih terbuka. PDF asli tetap utuh. Tema dan preferensi zoom dipertahankan.
- **Single Instance** meneruskan path absolut dari peluncuran kedua ke jendela profil yang sama dan meminta fokus. Jika path sudah terbuka, PDFast mengaktifkan tab tersebut. Seret judul tab untuk mengurutkannya. Tekan **F11** untuk masuk atau keluar layar penuh. Esc menutup Find terlebih dahulu jika aktif.
- **File → Set as default reader…** mendaftarkan lokasi executable saat ini untuk pengguna Windows dan membuka Settings. Pilih PDFast untuk ekstensi .pdf di sana. Jika executable dipindah, ulangi pendaftaran. Menjalankan aplikasi secara biasa tidak mengubah asosiasi file.

## Penyimpanan dan cetak

[Profil](../crates/pdf-app/src/app/profile.rs) menyimpan teks UTF-8 dalam `%LOCALAPPDATA%\PDFast\history.tsv` di Windows, atau `$XDG_STATE_HOME/PDFast` dengan cadangan `~/.local/state/PDFast` di Unix. Gunakan `PDFAST_PROFILE_DIR` untuk menentukan direktori profil. Path file dan posisi dapat dibaca pengguna dengan akses ke folder ini. Tidak ada kata sandi atau isi halaman dalam riwayat. Perubahan disimpan setelah jeda 750 ms atau saat keluar normal. Penulisan lewat file sementara dan penggantian nama dilakukan di thread terpisah.

[Pengiriman file](../crates/pdf-app/src/instance.rs) memakai lock file sistem operasi per profil dan folder inbox lokal yang diperiksa setiap 200 ms oleh thread tersebut. Pesan berisi path, tanpa perintah shell. Proses kedua menunggu konfirmasi penerimaan. Jika profil tidak bisa diakses atau penerimaan habis waktu, aplikasi tetap dapat membuka PDF di jendela terpisah dengan pemberitahuan. Path dengan baris baru atau yang tidak dapat direpresentasikan sebagai UTF-8 tidak didukung oleh riwayat dan penerusan.

[Worker cetak](../crates/pdf-app/src/app/printing.rs) merender berurutan pada 144 piksel per inci halaman sumber, dengan sisi terpanjang dibatasi 4096 piksel. Buffer keluaran per potongan maksimal 1 MiB. Decoder gambar besar berbagi giliran dengan viewport dan thumbnail. Pembatas ini tidak mencakup alokasi internal renderer, driver, atau spooler. Cetakan berupa raster berwarna asli dengan rotasi tab, dipusatkan pada area cetak. Teks kecil dapat terlihat kurang tajam dibanding cetak vektor.

[Integrasi Windows](../crates/pdf-windows/src/lib.rs) mengisolasi akses Win32 melalui windows-sys. Pekerjaan yang terhenti dibatalkan sebelum melepas device context. Integrasi cetak dan pendaftaran pembaca bawaan tersedia pada Windows. Build Linux dan macOS belum diuji dalam sesi ini.

## Verifikasi fungsi

Tes workspace mencakup pemulihan posisi pada dua ukuran jendela, rotasi, zoom, penghapusan riwayat, batas 10 entri, pergantian layar penuh, urutan tab, pelepasan lock, pembatalan di antara potongan cetak, perbandingan render satu halaman penuh dan keluaran per potongan, serta uji warna GDI di memori.

[Uji dua proses](../tools/desktop_smoke.py) membuka satu PDF lalu meneruskan dua PDF berbeda, satu duplikat, dan satu file rusak. Tiga path valid masuk riwayat dan inbox kembali kosong. Saat kompilasi paralel, proses uji pertama melampaui batas tunggu keluar 75 detik. Pada pengulangan tanpa kompilasi, penerusan memerlukan 219 ms dan kedua proses berakhir normal. Durasi ini mengukur waktu sampai peluncuran kedua selesai, sebelum seluruh halaman selesai dirender.

Dialog cetak interaktif, pengiriman ke printer nyata dan perubahan asosiasi .pdf di Settings belum diuji. Pengujian tidak mendaftarkan aplikasi atau mengubah pembaca bawaan.

## Pengukuran jendela native

Build rilis berukuran 16.312.320 byte. SHA-256 `A0B8FC44FCBA5CEA48EA4AC767AE2848A78216B0D1F98E9DA93B45D32F1D665D`.

[Data tujuh sesi](profiling/phase25.csv) menggunakan profil sementara terpisah dengan riwayat dan penerusan aktif. Setiap sesi mengukur 300 interval scroll, 300 zoom, dan 300 scroll dengan tile pada zoom tinggi. Find memakai kueri “brown fox” dengan 2.000 kecocokan di dokumen teks dan nol di dokumen scan. Pages aktif selama pencarian. Pengujian memproses beberapa halaman awal dari satu dokumen per sesi.

| Dokumen | Sesi | RAM privat diam | Puncak privat | Puncak total | FPS scroll | FPS zoom | FPS scroll zoom tinggi |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Teks 100 halaman, Find dan Pages | 3 | 39,82 MB | 60,41 MB | 101,97 MB | 32,01 | 32,00 | 32,00 |
| JPEG 12 halaman, Find dan Pages | 3 | 41,75 MB | 78,74 MB | 120,66 MB | 32,00 | 31,72 | 31,97 |
| JPEG 12 halaman, panel tertutup | 1 | 40,72 MB | 75,83 MB | 116,48 MB | 32,00 | 31,99 | 32,00 |

RAM privat aktif diukur dengan PrivateWorkingSetSize setiap sekitar 25 ms. Angka diam memakai median dan puncak privat memakai sampel tertinggi sepanjang proses. Satuan MB desimal. Lonjakan singkat bisa terlewat. Puncak total mencakup memori bersama. Target 80 MB terpenuhi pada metrik privat dalam tujuh sesi ini. Dokumen, resolusi, jumlah tab dan driver lain dapat mengubah hasil.

Windows melaporkan Intel Iris Xe 59 Hz dan Microsoft Remote Display Adapter 32 Hz. Waktu antar-frame pada jendela native berkisar di sekitar 31,25 ms, konsisten dengan 32 Hz, termasuk saat diam. Target 60 FPS pada layar lokal belum terverifikasi pada build ini. Dengan kedua panel aktif, p99 gerakan mencapai 34,04 ms pada teks dan 34,77 ms pada scan. Interval paling lambat 130,50 ms saat zoom scan. Tidak ada area kosong yang dilaporkan selama gerakan. Selama zoom aplikasi menampilkan pratinjau sampai tile detail siap.

Simulasi cetak merender halaman pertama di sela scroll dan zoom. Delapan potongan menghasilkan total 7.488.000 byte. Dengan panel aktif waktu rasterisasi dan konversi warna mencapai 19,23–26,90 ms pada teks serta 156,69–177,84 ms pada JPEG. Tes GDI terpisah memeriksa orientasi dan warna pada bitmap memori. Durasi dialog, antrean, dan printer fisik tidak termasuk.

## Waktu render tanpa presentasi layar

[Uji terpisah](../crates/pdf-app/src/frame_budget.rs) menjalankan input scroll dan zoom yang sama dengan target 60 iterasi per detik. Setiap iterasi menggambar ke tekstur DX12 1325 × 975 piksel lalu menunggu GPU selesai. Waktu kerja mencakup pembaruan UI, tessellation, upload, dan eksekusi GPU. Rasterisasi PDF di worker berlangsung asinkron, sehingga frame dapat menampilkan pratinjau saat menunggu detail. Pengujian ini tidak mengukur presentasi Windows, input fisik, atau waktu sampai piksel tampil di monitor.

| Satu sesi per dokumen | Median kerja | P99 kerja | Terlama | Kerja > 16,67 ms | Rata-rata iterasi/detik |
| --- | ---: | ---: | ---: | ---: | ---: |
| Teks 100 halaman | 4,34 ms | 9,08 ms | 11,80 ms | 0 dari 900 | 59,95 |
| JPEG 12 halaman | 4,26 ms | 9,14 ms | 10,85 ms | 0 dari 900 | 60,01 |

Dalam [data waktu render](profiling/frame-budget.csv), seluruh 1.800 frame gerakan selesai dalam anggaran kerja. Jika waktu tunggu juga dihitung, ada 35 interval di atas 20 ms. Hasil ini menunjukkan kapasitas render yang cukup untuk skenario uji. Kelancaran aktual masih perlu diukur ulang pada layar lokal 60 Hz.

## Mengulang pengukuran

Jalankan dari root proyek di PowerShell dengan Python 3.10+, Pillow, ReportLab, font Arial dan Rust stable MSVC. Biarkan ukuran jendela tetap. Variabel benchmark hanya berlaku pada sesi uji.

```powershell
cargo build --release --locked
cargo build --release --locked --example frame_budget
python tools/daily_use.py --fixtures-only
python tools/desktop_smoke.py
$env:PDFAST_BENCH_PRINT='1'
$env:PDFAST_BENCH_FIND='brown fox'
python tools/benchmark.py target/daily/text.pdf --desktop --label p25-text --repeat 3
python tools/benchmark.py target/daily/scan.pdf --desktop --label p25-scan --repeat 3
python tools/benchmark.py target/daily/text.pdf --desktop --label budget-text --exe target/release/examples/frame_budget.exe
python tools/benchmark.py target/daily/scan.pdf --desktop --label budget-scan --exe target/release/examples/frame_budget.exe
$env:PDFAST_BENCH_FIND=$null
python tools/benchmark.py target/daily/scan.pdf --desktop --label p25-full
$env:PDFAST_BENCH_PRINT=$null
python tools/phase2_results.py --phase25
python tools/phase2_results.py --offscreen
```

Log dan CSV ringkasan dihasilkan di `target/benchmarks`.
