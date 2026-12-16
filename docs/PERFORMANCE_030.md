# PDFast v0.3.0 · Pengujian lokal Windows

Pengukuran lanjutan [CPU, GPU dan presentasi DX12 per frame](DX12_TRACE_030.md) memisahkan waktu pengambilan buffer dari panggilan present.

16 Desember 2026 · Windows x64 · Intel Iris Xe · DX12 · Remote Display 32 Hz

Executable lokal berukuran 17.557.504 byte. SHA-256 `88af78d13217beb94acba645c93573fbbfade7d960775b779d9e4a44c94164fc`. Build ini belum dipublikasikan dan updater tetap nonaktif tanpa kunci publik produksi.

## Korpus publik

[Daftar sumber dan SHA-256](profiling/corpus-030.csv) berisi 80 spesifikasi [RFC Editor](https://www.rfc-editor.org/rfc/rfc9000.pdf) dan 29 dokumen [IRS](https://www.irs.gov/forms-pubs/prior-year) dari 1930 hingga 2024. File PDF berada di target lokal. Dua unduhan IRS yang gagal sebelum pengujian (f1099misc dan i1040 tahun 2024) tidak masuk korpus.

Tes menggunakan executable release melalui protokol worker desktop. Setiap dokumen mendapat AppContainer baru. Tes meminta teks halaman pertama, lalu merender halaman pertama, tengah dan terakhir yang unik dengan sisi panjang 800 piksel. Jumlah karakter nol diperbolehkan pada scan. Tes memeriksa respons dan buffer piksel, tanpa pembandingan visual, pengukuran akurasi teks, interaksi formulir atau penilaian kualitas OCR. Korpus didominasi dokumen berbahasa Inggris dari dua penerbit.

Lima kali pengujian atas 109 dokumen dengan total 2.757 halaman menghasilkan [CSV identik](profiling/corpus-results-030.csv) pada tiap putaran. Semua dokumen terbuka dan 108 berhasil merender seluruh halaman sampelnya, sejumlah 304 halaman per putaran. Setelah 545 peluncuran, tidak ada profil sementara PDFast yang tersisa dalam direktori Packages pengguna penguji.

[Formulir IRS tahun 1930](https://www.irs.gov/pub/irs-prior/f1040--1930.pdf) terbuka tetapi ketiga halaman sampel ditolak. Gambar pertama berukuran 3.592 × 6.130 piksel, melampaui batas 16.777.216 piksel. Tes mengharuskan penolakan bersih pada file ini dan meminta outline setelah setiap penolakan untuk memeriksa respons worker. Kolom `sampled` menghitung halaman yang berhasil dirender.

## Delapan tab

| PDF | Privat puncak jendela (MB) | Total puncak jendela (MB) | FPS jendela | Iterasi/detik offscreen | P99 kerja DX12 (ms) | Kerja >16,67 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Teks sintetis | 43,12 | 96,51 | 32,00 | 59,71 | 17,67 | 19/900 |
| Scan sintetis | 59,50 | 113,11 | 31,86 | 59,69 | 17,62 | 13/900 |
| RFC 9000 | 46,89 | 100,83 | 32,00 | 59,37 | 23,21 | 31/900 |
| IRS 1040 tahun 1960 | 57,04 | 111,82 | 9,57 | 59,85 | 17,59 | 11/900 |
| IRS 1960 ulangan | 54,84 | 107,93 | 8,15 | — | — | — |

Teks sintetis memenuhi target privat <45 MB dan kedua scan memenuhi <65 MB. RFC 9000 melampaui target teks saat scroll setelah zoom dengan 37,14 MB pada jendela dan 9,75 MB pada worker. Seluruh sesi mencatat interval kerja di luar anggaran 60 Hz pada mode offscreen. Belum ada bukti 60 FPS stabil pada monitor fisik.

Pada sesi pertama IRS 1960, scroll mencapai 6,86 FPS, zoom 7,32 FPS dan scroll setelah zoom 32,02 FPS. Waktu pemanasan juga memanjang hingga delapan detik. Pada pengulangan, bahkan fase diam hanya mencapai 6,5 FPS. Perlambatan jendela terulang. Data ini belum memisahkan pengaruh dokumen, beban sistem, driver dan presentasi Remote Display. Uji berikutnya perlu membandingkan kedua versi pada monitor lokal 60 Hz dengan pencarian dan panel samping yang sama.

[Data benchmark](profiling/tabs-030.csv) mencakup satu sesi per kombinasi mode dan PDF serta satu pengulangan jendela IRS 1960. Setiap sesi membuka delapan salinan PDF dengan satu worker aktif selama gerakan, pencarian `brown fox`, panel samping dan rasterisasi cetak tanpa printer fisik. Pengambilan sampel memori sekitar setiap 25 ms menjumlahkan jendela dan worker. MB memakai 1.000.000 byte. Working set total menyertakan halaman bersama yang bisa terhitung dua kali. Target RAM berlaku untuk working set privat. Puncak singkat di antara sampel serta alokasi GPU terpisah dapat luput.

Setiap sesi mengukur 300 interval scroll, 300 zoom dan 300 scroll setelah zoom. FPS dihitung dari kebalikan rata-rata interval. Benchmark jendela mencatat waktu antarpembaruan eframe. Benchmark offscreen menunggu penyelesaian DX12 dan menjadwalkan input 60 Hz tanpa presentasi monitor. Kolom work mengukur pemrosesan UI sampai GPU selesai tanpa jeda penjadwalan. Preview dapat terlihat saat tile resolusi penuh belum siap. Uji v0.2.2 sebelumnya menjalankan skenario jendela tanpa pencarian aktif sehingga selisih RAM tidak dapat diatribusikan seluruhnya ke AppContainer.

## Kontrol sesi Remote Display

Pengujian lanjutan 16 Desember menggunakan executable dengan SHA-256 yang sama. Windows mengidentifikasi sesi remote dengan desktop utama 32 Hz. Urutannya teks sintetis, IRS 1960, teks sintetis lagi, lalu jendela kosong tanpa dokumen atau worker. Setiap sesi menggunakan profil sementara baru. Skenario dokumen tetap membuka delapan tab. [Catatan per fase](profiling/display-control-030.csv) memuat 90 interval diam dan 300 interval per jenis gerakan. Angka di bawah dalam FPS.

| Urutan | Diam | Scroll | Zoom | Scroll setelah zoom |
| --- | ---: | ---: | ---: | ---: |
| 1 · Teks | 15,37 | 5,70 | 8,99 | 5,65 |
| 2 · IRS 1960 | 5,48 | 5,73 | 5,60 | 5,59 |
| 3 · Teks | 5,65 | 5,77 | 5,64 | 13,38 |
| 4 · Kosong | 5,81 | — | — | — |

Pada fase diam benchmark terus meminta gambar ulang tanpa input gerak. Jendela kosong juga mengalami interval panjang dengan P99 570,37 ms. Perlambatan dapat muncul tanpa parser, decoding scan atau AppContainer. Hasil ini mengarahkan pengujian berikutnya ke jalur bersama dari event loop hingga presentasi DX12. Sesi ini belum mengukur dampak tambahan worker dibanding versi lama di layar fisik.

Selama sesi teks kedua, proses Python terpisah mengukur [100 pasang waktu tunggu](profiling/display-waits-030.csv). Median tidur dengan target 16,67 ms mencapai 17,17 ms. Median panggilan [DwmFlush](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmflush) sesudahnya mencapai 73,30 ms. Panggilan ini menunggu presentasi dari sudut pandang proses penguji. Angka tersebut tidak mengukur antrean presentasi PDFast secara langsung. Beberapa tes Rust lokal berjalan selama dua sesi pertama. Beban sistem, komposisi Windows, driver dan koneksi remote masih perlu dipisahkan sebelum menyimpulkan penyebab.

Setelah menyiapkan file uji di bawah, jalankan `python tools/display_control.py` untuk mengulang urutan jendela. Opsi `--probe` hanya menjalankan pengukuran waktu tunggu. Untuk pengujian lokal gunakan `python tools/display_control.py --local` dengan jendela pada layar utama. Opsi ini menolak sesi remote dan layar utama di bawah 59 Hz. Pengecekan tersebut hanya memastikan prasyarat, sedangkan hasil tetap perlu dinilai dari interval frame dan presentasi yang terlihat.

## Reproduksi di PowerShell dari root proyek

```powershell
cargo build --release --locked --bin pdfast --example frame_budget
cargo test --workspace --locked
./tools/corpus.ps1 -Download
python tools/daily_use.py --fixtures-only
$env:PDFAST_BENCH_PRINT='1'
$env:PDFAST_BENCH_FIND='brown fox'
foreach ($doc in 'daily/text','daily/scan','real/rfc9000','real/f1040--1960') {
    $label=Split-Path $doc -Leaf
    $env:PDFAST_BENCH_PACED='1'
    python tools/benchmark.py "target/$doc.pdf" --desktop --tabs 8 --label "p30-$label"
    $env:PDFAST_BENCH_PACED=$null
    python tools/benchmark.py "target/$doc.pdf" --desktop --tabs 8 --label "p30-budget-$label" --exe target/release/examples/frame_budget.exe
}
$env:PDFAST_BENCH_PACED='1'
python tools/benchmark.py target/real/f1040--1960.pdf --desktop --label p30-repeat-f1040--1960 --tabs 8
python tools/sandbox_results.py
```

Untuk mengulang uji korpus lokal tanpa unduhan, gunakan `./tools/corpus.ps1`. Hasil ditulis ke `target/corpus-results.csv` dan `target/benchmarks/tabs-030.csv`.
