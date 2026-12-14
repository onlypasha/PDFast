# Kesiapan PDFast untuk membaca sehari-hari

Laporan ini mengukur build Fase 1. Pencarian dan seleksi teks sudah tersedia di [Fase 2](PHASE2.md).

13 Desember 2026 · Windows · Intel Iris Xe · DX12 · 1060 × 780 poin · skala 125%

**Layak dipakai harian untuk membaca dokumen biasa yang sumbernya dikenal.** Sediakan pembaca kedua untuk mencari atau menyalin teks, mencetak, mengisi formulir, dan memberi anotasi. PDFast belum menyediakan fungsi tersebut. Untuk PDF yang sebagian besar isinya gambar, ada risiko lonjakan RAM dan keterlambatan saat memperbesar halaman.

## Performa executable rilis

Ukuran `pdfast.exe` 15,70 MB, di bawah sasaran 25 MB. SHA-256 sama dengan [build benchmark](BENCHMARK.md). Hasil teks berasal dari log rilis yang sama. Uji JPEG ditambahkan untuk evaluasi ini. Perbandingan mengacu pada sasaran PRD dan jenis dokumen, tanpa menguji produk lain.

| Dokumen | RAM privat diam | Puncak privat | Puncak total | FPS scroll | FPS zoom | FPS scroll 228,6% |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Teks dan vektor 12 halaman | 34,32 MB | 56,97 MB | 99,56 MB | 59,98 | 60,00 | 59,98 |
| Teks dan vektor 100 halaman | 34,44 MB | 58,01 MB | 101,19 MB | 59,98 | 59,98 | 59,97 |
| JPEG 12 halaman | 43,30 MB | 91,69 MB | 137,83 MB | 59,96 | 59,99 | 59,98 |

- Jendela kosong pada benchmark rilis memakai 24,57 MB RAM privat. Target 80 MB terpenuhi untuk RAM privat kedua PDF teks. Puncak total termasuk halaman bersama melampaui 80 MB di semua skenario.
- PDF JPEG sintetis berukuran 6,01 MB, berisi satu gambar 1500 × 1950 piksel per halaman. Puncak privat per sesi 78,06 MB, 88,52 MB dan 91,69 MB. Dua sesi melampaui 80 MB. Beban dipengaruhi isi, resolusi dan kompresi dokumen.
- Selama 8.100 interval gerakan, 28 lebih lama dari 20 ms. Interval terlama 24,93 ms. Rata-rata mendekati 60 FPS, dengan variasi waktu frame. Pada dokumen JPEG, renderer menandai sebagian area belum tersedia pada 4 dari 900 frame scroll di zoom tinggi. Kedua dokumen teks mencatat nol frame dengan area belum tersedia selama gerakan.
- Saat zoom, aplikasi menggunakan pratinjau. Setelah gerakan berhenti, detail akhir memerlukan 8–9 frame tambahan pada teks dan 9–10 frame pada JPEG, sekitar 133–167 ms.
- [Rekap per fase](profiling/daily-motion.csv) menggabungkan tiga proses per dokumen. RAM diam memakai median, puncak memakai maksimum. Working set privat diukur sekitar setiap 25 ms, sehingga lonjakan lebih singkat bisa terlewat. FPS didasarkan pada interval loop aplikasi, bukan pengukuran langsung monitor. Baris `motion` merangkum tiga fase gerakan, tanpa pemanasan atau waktu tunggu.

## Uji sesi berulang

[Enam sesi aplikasi](profiling/daily-sessions.csv) memakai contoh Rust release dengan kode jendela, cache, worker dan renderer yang sama. Setiap sesi memakai satu proses dan menjalankan 31 tahapan. Tiga sesi dimulai dengan PDF teks 100 halaman, tiga lainnya dengan PDF JPEG. Posisi dan rotasi diuji melalui state aplikasi. Pengujian tidak mengotomatisasi setiap tombol menu.

| Skenario | Hasil |
| --- | --- |
| Buka dan tutup satu PDF sepuluh kali per sesi | 60 siklus selesai, tidak ada crash. Pengelola tekstur egui mencatat nol tekstur PDF setiap selesai menutup tab. |
| Lima tab berisi salinan dokumen teks 100 halaman dengan nama berbeda | Semua siap dan setiap tab berhasil ditampilkan. Median privat setelah berpindah ke tab kelima 50,01 MB, puncak saat membuka dan berpindah 58,22 MB. |
| Lompat ke halaman 100, lalu rotasi 90° | Berhasil di enam sesi. Puncak RAM privat tertinggi seluruh uji sesi 71,88 MB saat rotasi. |
| Buka file non-PDF berekstensi PDF di tab keenam | Enam kali muncul status error. Setelah tab ditutup, halaman 100 dan rotasi sebelumnya tetap terjaga. |
| Tutup semua tab | RAM privat akhir berkisar 46,06–62,93 MB. Durasi pengamatan singkat, sehingga belum bisa menyimpulkan kebocoran. |

Saat menutup PDF teks pertama dan kesepuluh, median RAM privat berturut-turut 34,59 dan 41,83 MB. Pada PDF JPEG nilainya 35,40 dan 40,53 MB. Memori tidak langsung kembali ke kondisi startup. Lihat [evaluasi DX12](DX12_EVALUATION.md) untuk pengukuran resource grafis.

Waktu dari peluncuran proses hingga titik pemeriksaan pertama berkisar 383–451 ms pada lima sesi. Peluncuran pertama memerlukan 3,56 detik. Titik pemeriksaan menunggu antrean render kosong dan 12 frame stabil, sehingga hasil ini tidak mengukur waktu munculnya piksel pertama. Sampel RAM tiap langkah memakai median empat pengamatan terakhir dan menghindari pembongkaran proses pada akhir sesi.

## Batas pemakaian

- PDFast mendukung tab, navigasi, rotasi, tema, filter baca, dan kata sandi. Pengujian otomatis mencakup contoh RC4-128, AES-128, dan AES-256. Aplikasi bisa dipakai offline tanpa akun.
- Uji tidak memverifikasi kesetiaan visual setiap huruf atau gambar, dokumen bertanda tangan, formulir interaktif, katalog besar, pemakaian selama berjam-jam, atau lima tab berisi gambar sekaligus. File uji yang ditolak tidak mewakili semua bentuk kerusakan PDF.
- Parser dan decoder berjalan di proses aplikasi. Batas file dan bitmap belum membatasi seluruh alokasi internal. Ketiadaan mesin JavaScript tidak menjamin keamanan setiap file. Belum dilakukan audit keamanan.

## Mengulang pengujian

Jalankan pada Windows dengan Rust stable, Python 3.10+, Pillow, ReportLab dan font Arial. Alat Python hanya dipakai saat pengujian. Biarkan ukuran jendela tetap dan jangan berinteraksi selama pengukuran.

```powershell
cargo build --release --locked
cargo build --release --example daily_use --locked
python tools/daily_use.py --repeat 3
python tools/benchmark.py target/daily/scan.pdf --label daily-scan --repeat 3
```

[Program sesi](../crates/pdf-app/src/daily_use.rs) dan [driver Python](../tools/daily_use.py) menulis fixture dan hasil sesi di `target/daily`. Log per frame dan RAM disimpan di `target/benchmarks`. Untuk PDF teks gunakan [panduan benchmark](BENCHMARK.md).
