# PDFast Fase 2

13 Desember 2026 · Windows · Intel Iris Xe · DirectX 12 · 1060 × 780 poin · skala 125%

## Membaca dan mencari

- **Ctrl+F** atau ikon kaca pembesar membuka kolom pencarian di tab aktif. Pencarian tidak membedakan kapitalisasi. Enter dan Shift+Enter berpindah saat kolom memiliki fokus. Gunakan F3 dan Shift+F3 saat membaca. Hasil terakhir berlanjut ke pertama, dan sebaliknya. Esc menutup pencarian. Hasil aktif diberi sorotan oranye, hasil lain kuning.
- **Seret teks dan tekan Ctrl+C** untuk menyalin teks yang disorot biru. Seleksi bisa melintasi baris dan halaman. Mendekati tepi atas atau bawah saat menyeret akan menggulir tampilan. Saat kursor berada di kolom input, Ctrl+C tetap menyalin dari kolom itu.
- **F4** atau ikon panel di samping menu View membuka sidebar. Pages menampilkan halaman mini yang bisa diklik. Contents menampilkan bookmark bertingkat dari PDF. Tujuan internal membuka halaman terkait, tanpa menjalankan aksi eksternal.
- Pencarian per halaman memanfaatkan lapisan teks PDF. Dokumen gambar tanpa teks menampilkan “No text layer”. Aplikasi belum melakukan OCR. Urutan baca mengikuti urutan glyph dokumen dengan perkiraan jeda kata dan baris. Kolom kompleks, font dengan pemetaan Unicode yang tidak lengkap, atau teks vertikal dapat menghasilkan urutan dan posisi yang kurang akurat.

## Pengukuran rilis

Executable 16.089.600 byte, SHA-256 `8004422E3A4C7296B9E23C560FF081881D5540BDE376F00B0B11B51F29740CCA`. [Data per fase](profiling/phase2.csv) mencakup tujuh sesi, masing-masing 300 interval scroll, 300 zoom, dan 300 scroll pada zoom tinggi.

| Dokumen dan panel | Sesi | Privat diam | Puncak privat | Puncak total | FPS scroll | FPS zoom | FPS scroll zoom tinggi |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Teks 100 halaman, Find dan Pages | 3 | 37,99 MB | 59,40 MB | 103,85 MB | 59,99 | 59,98 | 59,99 |
| JPEG 12 halaman, Find dan Pages | 3 | 42,41 MB | 75,87 MB | 120,75 MB | 59,99 | 59,99 | 60,01 |
| JPEG 12 halaman, kedua panel tutup | 1 | 39,34 MB | 71,56 MB | 117,25 MB | 60,01 | 59,98 | 59,98 |

Semua sesi berada di bawah 80 MB RAM privat aktif. Working set total termasuk memori bersama melampaui 80 MB. RAM diam memakai median sampel fase diam dan puncak privat memakai maksimum sampel sepanjang proses. Windows diukur setiap sekitar 25 ms sehingga lonjakan yang lebih singkat dapat terlewat. Angka MB menggunakan satuan desimal.

- Kueri “brown fox” menghasilkan 2.000 kecocokan pada teks dan nol pada JPEG. Benchmark memulai pencarian saat membuka dokumen. Pencarian telah selesai sebelum gerakan dimulai. Hasil FPS mengukur scroll dan zoom dengan sorotan serta panel aktif, tanpa mengetik kueri baru di tengah gerakan.
- Rata-rata gabungan gerakan mencapai 59,986 FPS pada teks dan 59,994 FPS pada JPEG dengan panel aktif. Dari 5.400 interval, 2.922 lebih lama dari 1.000/60 ms dan 13 melebihi 20 ms. Interval terlama 21,41 ms. Pengukuran memakai waktu antar-frame di loop aplikasi, termasuk menunggu presentasi.
- Saat panel aktif, rentang zoom 78,13–212,38%. Aplikasi memakai pratinjau selama zoom. Setelah zoom berakhir, detail terakhir tersedia setelah 8–9 frame pada teks dan 12 frame pada JPEG. Tidak ada area kosong yang dilaporkan selama gerakan. Ketika scroll pada zoom tinggi, 3 frame teks dan 23 frame JPEG masih memakai sebagian pratinjau.
- Tanpa kedua panel, area baca lebih luas dan rentang zoom 84,10–228,61%. Dalam satu sesi pembanding, 5 dari 300 frame scroll zoom tinggi sempat menunggu sebagian tile. Perbedaan geometri dan jumlah sesi membatasi perbandingan langsung.
- PDF sintetis berisi teks dan diagram vektor atau gambar JPEG 1500 × 1950 piksel. Scroll melintasi beberapa halaman awal. Hasil tidak menjamin batas yang sama untuk PDF lain, layar berbeda atau banyak tab.

## Implementasi dan batas

- [Ekstraksi teks](../crates/pdf-core/src/text_index.rs) menjalankan interpreter Hayro pada worker dengan transformasi crop dan orientasi bawaan halaman yang sama dengan renderer. Posisi huruf memakai advance font dan perkiraan tinggi satuan em. Koordinat dikonversi ke ruang halaman dengan titik asal kiri atas. R-tree dipakai untuk memilih batas karakter. Rotasi tampilan dan zoom diterapkan saat menggambar sorotan dan mencari titik kursor.
- [Pencarian dan seleksi](../crates/pdf-app/src/ui/text.rs) menyimpan indeks posisi maksimal empat halaman pada tab aktif. Pencarian dimulai setelah jeda ketik 120 ms, membaca satu halaman per iterasi, dan hanya menyimpan posisi hasil. Kueri baru membatalkan pekerjaan lama di batas halaman. Hasil terlambat diabaikan. Spasi berulang dan pergantian baris diperlakukan sebagai satu spasi di dalam halaman. Frasa tidak dicocokkan melintasi batas halaman.
- Batas per halaman sekitar 64 KiB teks UTF-8, kueri 256 karakter, dan 25.000 hasil per tab. Tanda + pada jumlah menunjukkan hasil bisa tidak lengkap. Penyalinan lintas halaman dibatasi 4 MiB. Penyalinan yang melebihi batas tidak mengganti isi clipboard. Egui meneruskan teks ke clipboard native melalui integrasi eframe.
- [Bookmark](../crates/pdf-core/src/outline.rs) dibaca sesuai kebutuhan dengan batas kedalaman 32 dan 4.096 entri. [Thumbnail](../crates/pdf-app/src/ui/sidebar.rs) memakai daftar yang hanya merender baris terlihat dan cache LRU berisi maksimum 12 tekstur. Cache ini dilepas saat sidebar ditutup atau tab dinonaktifkan. Thumbnail yang sudah tersedia bisa menjadi pratinjau sambil menunggu tile detail.
- [Worker](../crates/pdf-app/src/worker.rs) membatasi render bersamaan untuk halaman dengan XObject agar dua rasterisasi gambar besar tidak berjalan paralel. Pengujian tidak menetapkan batas keras RAM untuk setiap file. Ukuran file, dekode gambar, tab, skala layar dan driver ikut memengaruhi penggunaan RAM.

## Mengulang benchmark

Jalankan dari direktori proyek di Windows dengan Rust stable, Python 3.10+, Pillow, ReportLab dan font Arial. Biarkan jendela uji pada ukuran awal. Variabel lingkungan berikut hanya dipakai dalam mode benchmark.

```powershell
cargo build --release --locked
python tools/daily_use.py --fixtures-only
$env:PDFAST_BENCH_FIND = 'brown fox'
python tools/benchmark.py target/daily/text.pdf --label p2-final-text --repeat 3
python tools/benchmark.py target/daily/scan.pdf --label p2-final-scan --repeat 3
Remove-Item Env:PDFAST_BENCH_FIND
python tools/benchmark.py target/daily/scan.pdf --label p2-final-full
python tools/phase2_results.py
```

Data mentah dan rekap ada di `target/benchmarks`. [Program rekap](../tools/phase2_results.py) memeriksa backend, status sidebar, jumlah hasil pada fase diam, dan kelengkapan interval gerakan. Tes aplikasi menggunakan jendela egui tanpa clipboard fisik untuk memverifikasi isi perintah salin, termasuk event Copy native dan Ctrl+C. Fixture navigasi berisi tiga halaman dan tiga bookmark, salah satunya bersarang.
