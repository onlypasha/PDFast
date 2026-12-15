# PDFast 0.2.2 — RAM dan kecepatan tampilan

15 Desember 2026 · Windows x64 · Intel Iris Xe · DX12

Build lokal terdiri dari 17.467.392 byte. SHA-256 `01fec424ca89a8c5c163e0c281464ea6584da45652d51d4ce1a1747e8b53f691`.

## Jendela dengan delapan tab

| Dokumen | Puncak privat v0.2.1 | Diam v0.2.2 | Puncak privat v0.2.2 | Target | Puncak total v0.2.2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Teks | 55,41 MB | 32,40 MB | 40,57 MB | < 45 MB | 92,02 MB |
| Scan | 74,10 MB | 39,63 MB | 60,65 MB | < 65 MB | 112,14 MB |
| Scan setelah 80 perpindahan | 76,29 MB | 39,89 MB | 60,10 MB | < 65 MB | 112,43 MB |

Pada [pengujian v0.2.2](profiling/tabs-022.csv), puncak privat turun **26,8% untuk teks dan 18,2% untuk scan** dibanding [sesi v0.2.1](profiling/tabs-021.csv). Saat puncak teks, jendela memakai 35,61 MB dan proses PDF 4,96 MB. Puncak scan terjadi saat simulasi cetak dengan jendela 34,98 MB dan proses PDF 25,66 MB. Angka ini berasal dari satu sesi per baris. Isi PDF, ukuran layar serta beban sistem dapat mengubah hasil.

Selama 80 aktivasi tab, puncak privat mencapai 50,77 MB dengan maksimal satu proses PDF aktif per sampel. Median pada seperempat awal dan akhir sebesar 39,98 MB dan 40,57 MB. Puncak keseluruhan sesi terjadi saat scroll setelah pergantian tab.

**Biaya cetak.** Untuk teks, ukuran buffer yang lebih kecil menaikkan jumlah permintaan render dari dua ke delapan. Simulasi raster teks tercatat 104,11 ms dibanding 14,75 ms pada sesi v0.2.1. Pengulangan teks pada build yang sama mencatat 22,24 ms dan puncak privat 41,20 MB. Pada uji tanpa presentasi, raster teks membutuhkan 19,64 ms. Scan tetap memerlukan dua permintaan, tercatat 69,25 ms dibanding 56,36 ms sebelumnya. Setelah pergantian tab, raster scan membutuhkan 47,70 ms. Beban mesin antarwaktu tidak dikendalikan sehingga selisih durasi tidak bisa dikaitkan seluruhnya dengan perubahan kode.

## Scroll dan zoom

Empat sesi jendela menghasilkan 31,45–32,00 FPS tanpa area kosong pada 3.600 frame gerakan. Windows melaporkan Microsoft Remote Display Adapter 32 Hz dan Intel Iris Xe 59 Hz. **Presentasi stabil 60 FPS belum terverifikasi.**

| DX12 tanpa presentasi | Puncak privat | Iterasi/detik | Kerja P99 | Terlama | Kerja > 16,67 ms | Interval > 20 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Teks | 44,61 MB | 59,96 | 10,10 ms | 28,14 ms | 1/900 | 12 |
| Scan | 62,17 MB | 60,01 | 9,89 ms | 11,48 ms | 0/900 | 14 |

| Gerakan | Teks, iterasi/detik | Teks, kerja P99 | Scan, iterasi/detik | Scan, kerja P99 |
| --- | ---: | ---: | ---: | ---: |
| Scroll | 60,01 | 9,10 ms | 60,02 | 9,36 ms |
| Zoom | 60,01 | 8,68 ms | 60,03 | 9,14 ms |
| Scroll pada zoom tinggi | 59,87 | 11,61 ms | 59,98 | 10,42 ms |

Satu frame teks pada zoom tinggi melampaui anggaran kerja 16,67 ms. Pratinjau dipakai pada 301 frame teks dan 302 frame scan. Tidak ada area kosong yang dilaporkan saat gerakan. Puncak teks hanya 0,39 MB di bawah target pada sesi ini. Hasil tidak menjamin semua dokumen dan perangkat memenuhi sasaran.

## Verifikasi

Sebanyak 43 tes workspace lulus. Dua tes tambahan dijalankan terpisah dan lulus. Perbandingan satu tile 512 × 512 dari masing-masing 12 halaman JPEG pada empat orientasi menghasilkan piksel identik dengan Hayro. Pembacaan kembali tekstur GPU memverifikasi lima jalur termasuk palet blok serta pemotongan di tepi viewport pada skala 1× dan 2×. Pada skala 1× piksel cocok persis. Pada 2× hasil interpolasi bilinear berada dalam toleransi setengah tingkat warna per kanal terhadap acuan CPU. Clippy lulus dengan semua fitur dan peringatan sebagai kesalahan. Tes unduhan versi publik belum berlaku karena versi ini belum diterbitkan.

Pada [pemeriksaan data cache](profiling/tiles-022.csv), saya membandingkan respons tampilan dari proses PDF setelah dibuka kembali menjadi RGBA dengan respons render mentah untuk koordinat yang sama. Ada tiga halaman per dokumen, masing-masing satu render 631 × 820 dan 20 potongan pada 1715 × 2229. Seluruh 126 hasil cocok byte demi byte. Angka ini mengukur volume data piksel sebelum unggahan dan tidak mencakup biaya internal GPU.

| Dokumen, 3 halaman | RGBA mentah | Cache adaptif | Pengurangan |
| --- | ---: | ---: | ---: |
| Teks, pas halaman | 6,21 MB | 1,04 MB | 83,3% |
| Teks, 60 tile | 45,87 MB | 8,48 MB | 81,5% |
| Scan, pas halaman | 6,21 MB | 2,21 MB | 64,5% |
| Scan, 60 tile | 45,87 MB | 14,39 MB | 68,6% |

Dari 60 tile teks, 21 memakai abu-abu R8, 15 palet R8, 15 bidang warna dan 9 palet blok. Pada 60 tile scan berwarna, 24 memakai palet R8, 32 palet blok dan 4 palet R16 biasa. Foto dengan lebih banyak warna bisa tetap memerlukan RGBA.

Uji penerusan file ke jendela yang sudah berjalan mencatat 203 ms. Riwayat berisi tiga file valid yang dibuka. File invalid dan tab yang belum dikunjungi tidak ikut masuk.

## Implementasi

- [Dekode JPEG](../crates/pdf-core/src/jpeg.rs) memakai keluaran RGBA sejak dekoder dibuat sehingga tidak memerlukan salinan RGB ukuran penuh. Optimasi khusus untuk satu JPEG baseline DeviceRGB 8-bit opak dengan transformasi yang didukung, tanpa pengecilan gambar. Jalur ini mengenali DCT langsung dan DCT terbungkus ASCII85. Pemeriksaan sumber, kuota piksel, isolasi proses dan batas waktu tetap aktif. Halaman dengan konten tambahan yang terlihat, mask, pengelolaan warna khusus, atau pengecilan tetap melalui Hayro.
- [Cache layar](../crates/pdf-core/src/pixels.rs) menyimpan warna seragam sebagai empat byte dan abu-abu opak sebagai R8. Untuk warna lain, batas palet adalah 8.192 warna persis. Indeks memakai R8 hingga 256 warna atau R16 di atasnya. Versi blok 8 × 8 dipilih bila ukuran data turun setidaknya 25% dibanding indeks 16-bit tanpa palet. Warna terlalu beragam, transparansi nonseragam atau tabrakan hash berlebih memakai RGBA. [Shader](../crates/pdf-app/src/cache/packed.wgsl) membaca warna sebelum interpolasi bilinear. Ukuran cache memperhitungkan data piksel, indeks, padding dan palet. Alokasi internal driver bisa lebih besar.
- Saat ukuran tile cocok dengan batas piksel layar, posisi gambar mengikuti koordinat piksel bulat. Saat zoom, pratinjau tetap memakai interpolasi. Pada zoom tinggi untuk halaman bergambar, PDFast mulai menyiapkan tile hingga 256 poin di luar area terlihat dan tepi halaman berikutnya hingga 320 poin sebelum muncul.
- [Pencetakan](../crates/pdf-app/src/app/printing.rs) tetap mengirim delapan potongan ke simulasi driver, total 7.488.000 byte per halaman uji. Untuk halaman tanpa XObject, setiap proses hanya memerlukan buffer per potongan hingga 1 MiB. Halaman dengan XObject tetap mengelompokkan empat potongan agar gambar tidak didekode ulang untuk setiap potongan. Pembatalan diperiksa per potongan. Pengujian tidak mengirim apa pun ke printer fisik.

## Metode

Mengikuti [prosedur v0.2.1](PERFORMANCE_021.md) dengan profil sementara, delapan salinan terpisah dan satu proses PDF aktif. Dokumen teks sintetis terdiri dari 100 halaman dengan diagram berwarna. Dokumen scan berisi 12 JPEG 1500 × 1950. Setiap sesi memuat 300 interval scroll, 300 zoom dan 300 scroll pada zoom tinggi. Skenario perpindahan menjalankan 80 aktivasi tab sebelum rangkaian tersebut.

RAM privat adalah jumlah PrivateWorkingSetSize jendela dan semua proses PDF yang hidup pada sampel yang sama, dalam MB desimal. Nilai diam memakai median. Puncak mencakup seluruh sesi termasuk simulasi cetak serta penutupan. Sampling sekitar 25 ms bisa melewatkan lonjakan singkat. Working set total mencakup memori bersama dan dapat menghitung halaman yang sama beberapa kali. Penggunaan VRAM tidak diukur tersendiri.

Pengujian terpisah menggambar ke tekstur DX12 1325 × 975, menyalakan panel Pages dan mencari “brown fox” (2.000 kecocokan teks, nol pada scan). Pengukuran kerja mencakup UI, unggahan dan penantian hingga GPU selesai. Laju iterasi juga memperhitungkan penjadwalan 60 Hz. Pengukuran ini tidak mencakup presentasi pada monitor.

## Mengulang pengujian

Gunakan Rust stable MSVC, Python dengan Pillow dan ReportLab, serta Arial di Windows. Jalankan dari root repositori.

```powershell
cargo build --release --locked --bin pdfast --example frame_budget
python tools/daily_use.py --fixtures-only
cargo test --workspace --locked
cargo test --locked -p pdf-core --lib direct_jpeg_matches_hayro -- --ignored
cargo test --locked -p pdf-app --bin pdfast gpu_pixels -- --ignored

$env:PDFAST_BENCH_PRINT='1'
$env:PDFAST_BENCH_PACED='1'
foreach ($doc in 'text','scan') {
    python tools/benchmark.py "target/daily/$doc.pdf" --desktop --tabs 8 --label "p22-$doc"
}
$env:PDFAST_BENCH_SWITCHES=80
python tools/benchmark.py target/daily/scan.pdf --desktop --tabs 8 --label p22-switch
$env:PDFAST_BENCH_SWITCHES=$null
$env:PDFAST_BENCH_PACED=$null
$env:PDFAST_BENCH_FIND='brown fox'
foreach ($doc in 'text','scan') {
    python tools/benchmark.py "target/daily/$doc.pdf" --desktop --tabs 8 --label "p22-budget-$doc" --exe target/release/examples/frame_budget.exe
}
$env:PDFAST_BENCH_FIND=$null
$env:PDFAST_BENCH_PACED='1'
python tools/benchmark.py target/daily/text.pdf --desktop --tabs 8 --label p22-repeat-text
python tools/tab_results.py --version 022 --repeat-text
```
