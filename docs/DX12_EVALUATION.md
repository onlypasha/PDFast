# Evaluasi wgpu dan DirectX 12

13 Desember 2026 · Windows · Intel(R) Iris(R) Xe Graphics · 1060 × 780 poin · skala 125%

## Hasil uji pembanding

**Pertahankan konfigurasi saat ini untuk MVP.** Semua sesi PDF memenuhi target RAM privat 80 MB. Selisih median puncak dari kedua eksperimen kurang dari 1 MB. Layar awal masih memakai lebih dari 24 MB. Jika anggaran turun ke 10 MB, prioritaskan pembanding biaya jendela dan presentasi sebelum mengganti parser atau UI.

| Konfigurasi | Layar awal | PDF diam | Puncak privat | Rentang puncak privat | Setelah tutup tab | Puncak total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Saat ini | 24,44 | 34,66 | 57,78 | 57,14–58,03 | 52,89 | 96,02 |
| 2.048 descriptor | 24,06 | 34,28 | 56,79 | 56,09–57,04 | 52,43 | 95,16 |
| Gunakan ulang tekstur | — | 34,65 | 57,06 | 56,91–57,52 | 51,99 | 96,82 |

Semua nilai dalam MB, median tiga sesi kecuali kolom rentang. Puncak total mencakup memori bersama dan melebihi 80 MB. Angka layar awal berasal dari [enam sesi tanpa dokumen](profiling/dx12-0.csv). Penggunaan ulang tekstur PDF hanya aktif ketika ada dokumen. Kolom lainnya berasal dari [sembilan sesi PDF 100 halaman](profiling/dx12-100.csv).

**Dampak pengaturan.** Batas 2.048 menghemat 0,38 MB di layar awal dan 0,99 MB pada median puncak. Uji ini belum memeriksa kapasitas descriptor pada banyak tab atau layar DPI tinggi. Penggunaan ulang mengurangi jumlah pembuatan tekstur PDF dari 63 menjadi 54 dengan 9 penulisan ulang di setiap sesi. Median puncak turun 0,72 MB, tetapi rentang hasil bertumpang tindih dengan konfigurasi awal. Puncak ukuran tekstur yang teramati tetap 15,79 MB untuk ketiga varian. Jumlah alokasi sepanjang sesi dan jumlah piksel yang dibutuhkan bersamaan adalah dua hal berbeda.

**Setelah tutup tab.** Pada akhir scroll zoom tinggi, semua sesi memiliki 15 tekstur (14,37 MB). Setelah 180 frame, tersisa satu tekstur (1,05 MB) dan buffer 0,62 MB di penghitung wgpu. Sebagai pembanding, layar awal sejak startup memakai satu tekstur 1,05 MB dan buffer 0,60 MB. RAM privat konfigurasi saat ini masih 52,89 MB, sekitar 28,45 MB di atas median layar awal. Tidak ada bukti 14 tekstur PDF tadi masih aktif. Penghitung tidak mengidentifikasi pemilik seluruh RAM yang bertahan. Pengujian berulang buka–tutup dalam satu proses dan pelacakan alokasi native diperlukan untuk menyimpulkan kebocoran.

### Waktu frame

| Konfigurasi | FPS scroll | FPS zoom | FPS scroll zoom tinggi | P99 per gerakan, ms¹ | >16,67 ms² | >20 ms | Terlama |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| Saat ini | 60,00 | 60,00 | 59,98 | 19,27 / 18,90 / 18,87 | 1.476 | 10 | 21,06 ms |
| 2.048 descriptor | 59,99 | 59,98 | 59,96 | 19,09 / 19,13 / 19,24 | 1.454 | 14 | 21,45 ms |
| Gunakan ulang tekstur | 60,01 | 59,99 | 60,00 | 18,80 / 19,18 / 18,64 | 1.467 | 5 | 21,74 ms |

¹ Urutan P99 mengikuti ketiga kolom FPS. ² Ambang persis 1.000/60 ms. Masing-masing baris mencakup 2.700 interval gerakan. Waktu diukur di loop aplikasi, termasuk waktu menunggu presentasi.

Rata-rata mendekati 60 FPS, tetapi waktu setiap frame bervariasi. Aplikasi tidak melaporkan halaman tanpa piksel selama 8.100 interval gerakan. Detail akhir tersedia setelah 8–9 frame pratinjau tambahan sesudah zoom, sekitar 133–150 ms. Tiga sesi per varian belum cukup untuk memastikan keunggulan konsisten pada frame lambat yang jarang terjadi.

## Mengapa laporan allocator kosong

PDFast memakai wgpu 27.0.1 dan wgpu-hal 27.0.4 sesuai [Cargo.lock](../Cargo.lock). Pada versi yang diuji, kode DX12 di `wgpu-hal/src/dx12/adapter.rs` mengatur `suballocation_supported` menjadi false untuk nama adapter yang memuat `Iris(R) Xe`. Nama GPU yang dilaporkan PDFast cocok. Ini spesifik untuk perangkat dan versi tersebut.

Dalam `dx12/suballocation.rs`, fungsi `create_texture` memilih `create_committed_texture` pada cabang ini. DX12 membuat resource dengan alokasi tersendiri melalui `CreateCommittedResource`. Laporan `generate_allocator_report` di `dx12/device.rs` membaca allocator untuk resource yang berbagi blok. Hasil nol di [profil sebelumnya](MEMORY_PROFILE.md) konsisten dengan cabang ini. Mengubah ukuran blok lewat `MemoryHints` tidak mengubah cabang pembuatan tekstur tersebut.

Uji ini mengaktifkan fitur `wgpu/counters` untuk membaca `Device::get_internal_counters().hal`. Pada jalur ini wgpu menghitung ukuran tekstur berdasarkan format dan dimensinya, lalu mengurangi penghitung ketika resource dilepas. Nilai tersebut membantu melacak masa hidup resource. Angka ini tidak mengukur RAM fisik, alokasi internal driver, seluruh swapchain, atau VRAM aktual. Jangan menjumlahkannya dengan working set Windows.

## Desain eksperimen

- `baseline` memakai pengaturan PDFast, 8.192 descriptor non-sampler, `MemoryHints::MemoryUsage`, preferensi daya rendah dan latensi satu frame.
- `small` hanya mengubah batas descriptor menjadi 2.048. Ini menguji manfaat tambahan setelah optimasi awal dari 1.000.000 menjadi 8.192 di [benchmark release](BENCHMARK.md).
- `reuse` mempertahankan 8.192 descriptor. Saat memasukkan bitmap, jika LRU mengeluarkan tekstur dengan lebar dan tinggi yang sama, bitmap baru ditulis lewat `set_partial([0, 0], …)`. Cara ini mempertahankan resource dan bind group egui-wgpu. Eksperimen tidak menyimpan tekstur cadangan lintas frame, mengubah jumlah tile yang dimuat, atau menurunkan resolusi.
- Uji PDF memakai dokumen sintetis 100 halaman berisi teks dan diagram vektor. Setiap konfigurasi dijalankan tiga kali dalam proses baru, dengan urutan yang dirotasi tiap putaran. Satu sesi mengukur 300 interval scroll 84,1%, 300 interval zoom 84,1–228,6% dan 300 interval scroll 228,6%. Yang dilintasi adalah beberapa halaman awal. Selama zoom, aplikasi menggunakan pratinjau.
- Setelah tab ditutup, aplikasi terus menggambar layar awal selama 180 frame. RAM akhir adalah median sampel berjarak 0,25–1,25 detik sebelum akhir pengamatan. Sampel terakhir sengaja dihindari karena Windows sudah bisa membongkar proses. Ini pengamatan jangka pendek.
- Windows mengambil sampel RAM setiap sekitar 25 ms. Satuan MB desimal. Puncak privat adalah maksimum sampel tiap sesi, lalu median atau rentang antarsesi sesuai tabel. Penghitung wgpu dibaca sekali per siklus input. FPS memakai jumlah interval dibagi total durasi ketiga sesi. P99 adalah median dari tiga P99 per sesi. Cakupan halaman diperiksa melalui penanda renderer aplikasi, tanpa membandingkan tangkapan layar.
- Semua varian memakai build uji yang sama. Overhead instrumentasi dan variasi aktivitas sistem dapat memengaruhi hasil. Gunakan benchmark release untuk memeriksa ulang kandidat sebelum mengadopsinya. Pengujian tidak membandingkan backend lain atau membuktikan bahwa satu pustaka memiliki seluruh RAM yang tersisa.

## Reproduksi

Jalankan di Windows dengan EX2, Rust stable dan Python 3.10 atau lebih baru. Biarkan jendela tetap terlihat dan hindari interaksi selama pengukuran.

```powershell
cargo build --release --example dx12_eval --features dx12-eval --locked
python tools/evaluate_dx12.py --pages 100
python tools/evaluate_dx12.py --pages 0 --variants baseline small
```

[Runner Python](../tools/evaluate_dx12.py) menjalankan [contoh Rust](../crates/pdf-app/src/dx12_eval.rs). Data mentah dan rekap tersimpan di `target/benchmarks`. Tambahkan `--summarize` ke perintah Python untuk membangun ulang rekap dari log yang ada. Kolom `created` dan `rewritten` adalah hitungan kumulatif sejak awal sesi. `textures`, `texture_bytes` dan `buffer_bytes` adalah nilai di akhir fase. Kolom `peak_texture_bytes` dan `peak_buffer_bytes` adalah maksimum yang teramati selama fase itu. `run_peak_ws` dan `total_peak_ws` diulang untuk setiap fase dari sesi yang sama.
