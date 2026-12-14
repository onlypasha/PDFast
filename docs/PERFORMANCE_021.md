# PDFast 0.2.1 — RAM multi-tab dan cetak

14 Desember 2026 · Windows x64 · Intel Iris Xe · DX12

## Hasil delapan tab

Build lokal berukuran 17.327.104 byte. SHA-256 `aaa4d6e952bb392574b8d6daac558b1be4ccaf5b0744c7280673379c41a7164e`.

| Dokumen | Versi | Proses PDF saat membaca | Privat diam | Puncak privat | Puncak total | Raster cetak |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Teks | 0.2.0 | 8 | 55,55 MB | 66,90 MB | 207,61 MB | 23,41 ms |
| Teks | 0.2.1 | 1 | 43,09 MB | 55,41 MB | 106,66 MB | 14,75 ms |
| Scan | 0.2.0 | 8 | 99,32 MB | 128,12 MB | 384,86 MB | 148,93 ms |
| Scan | 0.2.1 | 1 | 46,10 MB | 74,10 MB | 125,45 MB | 56,36 ms |
| Scan setelah 80 perpindahan | 0.2.1 | 1 | 49,37 MB | 76,29 MB | 128,42 MB | 46,91 ms |

[Data pengukuran](profiling/tabs-021.csv) berasal dari satu sesi per baris. Pada perbandingan tanpa perpindahan, puncak RAM privat turun 17,2% untuk teks dan 42,2% untuk scan. Waktu rasterisasi berkurang 37,0% dan 62,2%. Pada scan v0.2.1, dua permintaan render termasuk transfer piksel memakan 52,03 ms dan konversi warna memakan 1,08 ms. Angka ini dapat berubah mengikuti beban sistem dan isi PDF.

Pada sesi tambahan, aplikasi berpindah mengelilingi delapan tab sebanyak sepuluh putaran, menunggu empat frame berurutan dengan halaman lengkap dan tanpa permintaan render tertunda. Aplikasi memulai 81 proses sepanjang sesi. Selama 22,76 detik pergantian, sampel menunjukkan maksimal satu proses PDF hidup dan puncak RAM privat 63,82 MB. Median RAM privat pada seperempat awal dan akhir masing-masing 48,62 MB dan 49,52 MB. Puncak sepanjang sesi 76,29 MB terjadi setelahnya saat scroll pada zoom tinggi. Pengujian singkat ini belum menguji kebocoran selama berjam-jam.

## Scroll dan zoom

Pada sesi Windows dengan interval sekitar 31,25 ms, jendela v0.2.0 dan v0.2.1 sama-sama mencatat sekitar 32 FPS. Opsi `PDFAST_BENCH_PACED` pada build baru membatasi laju input sintetis hingga sekitar 60 kali per detik. Opsi ini hanya berlaku pada benchmark dan tidak mempercepat presentasi. Dari 2.700 interval gerakan v0.2.1, enam frame scroll pada zoom tinggi dalam sesi scan pertama melaporkan area yang belum terisi. Sesi teks dan scan setelah perpindahan tab tidak melaporkan area kosong. Selama zoom, pratinjau digunakan sampai tile detail tersedia.

Dalam percobaan terpisah ketika konfigurasi layar berubah, loop Windows tanpa pembatas input sempat melaju melebihi 800 iterasi per detik dan menghasilkan area kosong pada sebagian frame. Angka loop ini tidak menunjukkan laju tampilan monitor. Pembanding v0.2.0 mengambil status cakupan dari tab pertama saat tab terakhir aktif. Karena itu data cakupan versi lama dikosongkan. Versi baru memeriksa tab aktif.

Pengujian DX12 tanpa presentasi layar memakai delapan tab, panel Pages dan pencarian “brown fox”. Teks menghasilkan 2.000 kecocokan dan scan nol. Program menggambar ke tekstur 1325 × 975 piksel, menunggu GPU selesai, lalu menunggu hingga jadwal iterasi berikutnya. Waktu kerja mencakup UI, upload dan GPU, sedangkan interval antariterasi juga mencakup waktu tunggu.

| Dokumen | Puncak privat | Iterasi/detik | P99 kerja | Terlama | Kerja > 16,67 ms | Interval > 20 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Teks | 57,52 MB | 60,01 | 10,01 ms | 14,37 ms | 0/900 | 11 |
| Scan | 75,57 MB | 59,86 | 10,94 ms | 22,29 ms | 5/900 | 17 |

Target privat 80 MB tercapai untuk dokumen uji. Sasaran tambahan 35 MB saat diam dan 70 MB untuk puncak scan belum tercapai. Seluruh sesi kerja tanpa presentasi memakai pratinjau saat diperlukan dan tidak melaporkan area kosong selama gerakan. Target 60 FPS stabil pada monitor masih perlu diverifikasi di sesi lokal.

## Cara kerja

Saat beberapa file dibuka sekaligus, PDFast membuat tab untuk semua path dan baru memproses dokumen saat dipilih. Riwayat berisi dokumen yang sudah berhasil dibuka. Saat meninggalkan tab biasa, aplikasi melepas proses PDF, layout halaman, tekstur, indeks teks, daftar isi, hasil pencarian dan seleksi. Pekerjaan render yang masih mengantre hanya memegang referensi lemah. Balasan lama memiliki ID yang sudah tidak berlaku.

Saat kembali, aplikasi membaca ulang file lewat pemeriksaan dan batas keamanan [Fase 3](PHASE3.md). Posisi baca disimpan terpisah dari riwayat 10 file. Zoom, rotasi, filter dan pilihan panel tetap tersedia. Bila pencarian terbuka, hasil dihitung ulang dengan mempertahankan nomor hasil aktif jika masih ada. Membuka kembali tab memerlukan akses ke file. Perubahan pada file dapat mengubah halaman dan hasil pencarian.

Tab yang sudah dibuka dengan kata sandi mempertahankan proses agar pembaca tidak perlu memasukkan ulang kata sandi atau menyimpannya di aplikasi. Tab yang sedang mencetak tetap menggunakan dokumen aslinya hingga pekerjaan selesai. Kedua kasus itu serta jeda penghentian proses saat berpindah tab dapat menyebabkan beberapa proses hidup bersamaan. Kuota gabungan dan pembatas Windows tetap berlaku.

## Cetak

Sebelumnya, delapan bagian halaman contoh memerlukan delapan permintaan ke proses PDF. Tiap permintaan dapat mendekode ulang gambar sumber. Sekarang satu permintaan merender hingga empat bagian berdekatan. Buffer sementara di aplikasi menggunakan maksimal 4 MiB per batch. Proses PDF melepaskan buffer lebih besar dari 3 MiB sesudah mengirim piksel. Driver tetap menerima potongan hingga 1 MiB dan pembatalan diperiksa sebelum tiap pengiriman. Penguncian dekode gambar tetap digunakan bersama oleh tampilan dan pencetakan.

Pengujian membandingkan piksel halaman yang dirotasi dengan render satu halaman penuh dan memeriksa pembatalan setelah potongan pertama. Benchmark memakai resolusi dan warna asli jalur cetak, delapan potongan dengan total 7.488.000 byte. Waktu cetak dalam laporan ini mencakup rasterisasi, komunikasi antarproses dan konversi warna. Dialog, spooler, serta printer fisik tidak diukur.

## Metode

Setiap sesi memakai profil sementara, delapan file berbeda berisi salinan PDF sintetis yang sama, ukuran jendela 1060 × 780 poin pada skala 125%, dan simulasi cetak. Dokumen teks memiliki 100 halaman. Dokumen scan berisi 12 gambar JPEG 1500 × 1950 piksel, satu per halaman. Setiap sesi mengukur 300 interval scroll, 300 zoom, lalu 300 scroll pada zoom tinggi.

RAM dalam MB desimal menjumlahkan PrivateWorkingSetSize jendela dan seluruh proses PDF hidup pada sampel yang sama setiap sekitar 25 ms. Proses yang berhenti dilepas dari pemantauan. Nilai diam menggunakan median. Nilai puncak memakai maksimum seluruh sesi, termasuk perpindahan tab dan penutupan. Lonjakan yang lebih singkat bisa terlewat. Working set total termasuk memori bersama dapat menghitung halaman bersama lebih dari sekali. Sasaran 80 MB memakai metrik privat pada dokumen uji.

## Mengulang pengujian

Sebanyak 39 tes lokal lulus, termasuk pemulihan tab setelah berpindah, pembukaan dokumen terkunci, pembatasan proses, serta pemeriksaan hasil cetak dan pembatalan. Tes unduhan versi publik dijalankan terpisah setelah penerbitan. Uji penerusan ke jendela yang sudah berjalan mencatat 203 ms pada peluncuran kedua. Tiga file valid yang dikunjungi masuk ke riwayat dan file yang belum dibaca tidak ikut tercatat.

Jalankan dari root repositori di PowerShell memakai Rust stable MSVC, Python, Pillow, ReportLab, dan font Arial. Untuk pembanding, simpan executable rilis v0.2.0 dari GitHub sebagai `target/benchmarks/v020.exe`. SHA-256 pembanding adalah `5fdbccdc468446e55044e75cb8b75601c15f3e25fc19ee8ea121ca35301894ca`.

```powershell
cargo build --release --locked --bin pdfast --example frame_budget
python tools/daily_use.py --fixtures-only
$env:PDFAST_BENCH_PRINT='1'
foreach ($doc in 'scan','text') {
    python tools/benchmark.py "target/daily/$doc.pdf" --desktop --tabs 8 --label "old8-$doc" --exe target/benchmarks/v020.exe
}
$env:PDFAST_BENCH_PACED='1'
foreach ($doc in 'scan','text') {
    python tools/benchmark.py "target/daily/$doc.pdf" --desktop --tabs 8 --label "p21-$doc"
}
$env:PDFAST_BENCH_SWITCHES=80
python tools/benchmark.py target/daily/scan.pdf --desktop --tabs 8 --label p21-switch
$env:PDFAST_BENCH_SWITCHES=$null
$env:PDFAST_BENCH_PACED=$null
python tools/desktop_smoke.py
$env:PDFAST_BENCH_FIND='brown fox'
foreach ($doc in 'text','scan') {
    python tools/benchmark.py "target/daily/$doc.pdf" --desktop --tabs 8 --label "p21-budget-$doc" --exe target/release/examples/frame_budget.exe
}
$env:PDFAST_BENCH_FIND=$null
$env:PDFAST_BENCH_PRINT=$null
python tools/tab_results.py
```
