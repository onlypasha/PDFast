# PDFast v0.2.1 · Riset RAM

15 Desember 2026 · Windows x64 · Intel Iris Xe · DX12 · commit `b720aae`

**Prioritas pertama untuk scan adalah menghindari dua buffer warna berukuran penuh. Untuk dokumen teks, uji penyimpanan tile abu-abu secara selektif.** Keduanya bisa diteliti tanpa mengganti keseluruhan antarmuka. Build distribusi tetap sama.

## Ke mana RAM pergi?

Data berikut memakai [sampel jendela v0.2.1](profiling/tabs-021.csv) dengan delapan tab dan satu proses PDF aktif. Kolom jendela dan PDF diambil pada sampel yang sama saat jumlah keduanya paling tinggi. Semua ukuran menggunakan MB desimal.

| Skenario | Jendela termasuk grafis | Proses PDF | Puncak privat gabungan | Puncak total termasuk memori bersama |
| --- | ---: | ---: | ---: | ---: |
| Teks 100 halaman | 50,29 | 5,12 | 55,41 | 106,66 |
| Scan 12 halaman | 45,77 | 28,33 | 74,10 | 125,45 |
| Scan setelah 80 perpindahan | 48,21 | 28,08 | 76,29 | 128,42 |

Jendela menyumbang 91% dari puncak privat pada teks dan 62% pada scan. Angka jendela mencakup aplikasi, pustaka, buffer CPU dan grafis yang tercatat di proses tersebut. Tidak tersedia pemisahan akurat seluruh biaya driver, VRAM dan swapchain. Puncak total dapat terjadi pada waktu lain dan dapat menghitung halaman memori bersama lebih dari sekali. Target 80 MB diterapkan pada RAM privat aktif. Lihat [metode pengukuran jendela](PERFORMANCE_021.md).

## Pengukuran ulang per komponen

[Data komponen](profiling/ram-021/components.csv) memakai tiga proses baru per konfigurasi dari [memory_profile.rs](../crates/pdf-app/src/memory_profile.rs) dalam mode release. Pengukuran Windows mengambil median lima sampel pada setiap titik jeda. Tabel merangkum median hasil proses. Setiap operasi diuji terpisah. **Jangan menjumlahkan baris dengan angka aplikasi atau mencampurkan puncak heap dengan working set.**

| Operasi | Perubahan terukur | Metrik |
| --- | ---: | --- |
| Mengunggah 12 tekstur 512 × 512 melalui egui-wgpu, termasuk wgpu dan DX12 | +21,54 MB | Privat, dari sumber piksel siap hingga 12 tekstur terisi |
| Render satu tile scan pada zoom tinggi | +20,51 MB | Puncak heap Rust sementara di atas baseline setelah bitmap keluaran dialokasikan |
| Render scan pada ukuran pas halaman | +10,44 MB | Puncak heap sementara dengan bitmap keluaran sudah tersedia |
| Menyiapkan wgpu, adapter, device dan pipeline egui-wgpu tanpa jendela | +9,58 MB | Privat |
| Memuat file scan 6,01 MB ke buffer | +6,02 MB | Privat |
| egui, font dan layar sambutan tanpa GPU | +4,36 MB | Privat, termasuk sekitar 1,96 MB untuk font dan gaya |
| Dua tile siap diunggah | +2,11 MB | Privat |
| Render satu tile teks pada zoom tinggi | +1,41 MB | Puncak heap sementara |
| Memuat dan mengurai file teks 100 halaman | +0,41 MB | Privat |
| Dua thread Rayon setelah tugas kosong | +0,06 MB | Privat |

**Grafis.** Dua belas tile RGBA berisi 12,58 MB piksel. Pengujian serupa dengan wgpu langsung, tanpa jalur pembaruan tekstur egui, menambah 19,15 MB privat. Angka ini menunjukkan biaya besar di lapisan penyimpanan dan transfer grafis. Selisih antarproses tidak cukup untuk menentukan biaya eksklusif egui. Sesudah tekstur dibebaskan dan GPU selesai, working set tidak langsung menyusut. Perilaku ini belum membuktikan kebocoran memori.

**Scan.** [Renderer](../crates/pdf-core/src/renderer.rs) meminta tile keluaran 512 × 512, sedangkan JPEG sumber tetap 1500 × 1950. Kode yang terkunci di Cargo.lock menggunakan Hayro 0.10.0. Di jalur JPEG standar, `hayro-syntax/src/filter/dct.rs` menghasilkan RGB dan `hayro/src/image.rs` dapat membangun RGBA sebelum melepas RGB saat tidak perlu memperkecil gambar. Ukuran kedua buffer mencapai 8,775 + 11,700 = 20,475 MB. Hasil ini konsisten dengan puncak sementara 20,51 MB. Setelah render selesai, tambahan RAM privat di titik ukur tile hanya 0,086 MB. Pengambilan sampel biasa bisa melewatkan lonjakan ini.

## Eksperimen JPEG

Saya memisahkan 12 JPEG DeviceRGB dari file sintetis tanpa mengodekan ulang. Setiap metode diuji enam kali per JPEG, dengan urutan diputar. Waktu memakai median 72 pengukuran per metode. Puncak heap mencakup dekoder dan buffer keluaran di atas baseline yang sudah memiliki data terkompresi. [Data pengujian JPEG](profiling/ram-021/jpeg.csv).

| Metode | Puncak heap tambahan | Waktu median | Perbedaan piksel dari acuan |
| --- | ---: | ---: | ---: |
| Dekode RGB lalu salin ke RGBA | 20,71 MB | 28,06 ms | Acuan |
| Dekode langsung ke RGBA | 11,95 MB | 22,04 ms | 0 pada 12 gambar |
| Dekode RGB lalu perluas dari belakang pada buffer yang sama | 11,95 MB | 26,25 ms | 0 pada 12 gambar |

Pada percobaan ini, dekode langsung memangkas **8,75 MB atau 42,3% puncak heap tahap JPEG** dan menurunkan waktu median 21,4%. Hasil ini belum mengukur penghematan aplikasi. Metode ini perlu diterapkan di jalur Hayro yang menyerahkan piksel ke renderer. Menambah dekode kedua di aplikasi justru akan menggandakan pekerjaan.

Gunakan [opsi RGBA zune-jpeg](https://docs.rs/zune-jpeg/latest/zune_jpeg/#decode-a-jpeg-file-to-rgba-format) ketika membuat decoder. Percobaan awal yang mengubah format sesudah membaca header menghasilkan ketidakcocokan piksel. Opsi sejak awal memberi hasil identik. Alternatif [decode_into](https://docs.rs/zune-jpeg/latest/zune_jpeg/struct.JpegDecoder.html#method.decode_into) dapat mengisi bagian RGB dalam buffer berkapasitas RGBA. Untuk halaman yang diperkecil, membentuk RGBA penuh terlalu dini bisa lebih mahal daripada jalur RGB yang ada.

Uji awal integrasi sebaiknya terbatas pada JPEG RGB opak 8-bit tanpa transformasi warna khusus, mask atau pengubahan nilai kanal, pada skala yang tidak memerlukan pengecilan. Pertahankan jalur standar untuk CMYK, ICC, transparansi, mask, JPEG progresif yang belum diuji dan seluruh kasus yang meragukan. Bandingkan piksel layar dan cetak, lalu ukur ulang seluruh proses termasuk waktu kerja frame. Pertahankan pemeriksaan sumber, isolasi proses, pembatas waktu dan kuota memori.

## Tekstur dan alternatif lain

[Pemeriksaan piksel](profiling/ram-021/tile-colors.csv) memakai tiga halaman awal per dokumen pada 1715 × 2229 piksel per halaman, masing-masing dibagi menjadi 20 tile termasuk tepi. Pemeriksaan dilakukan pada keluaran asli. Tile memenuhi syarat satu kanal hanya jika semua piksel opak dan ketiga kanal warnanya identik.

- Teks dengan diagram warna menghasilkan 36 dari 60 tile yang memenuhi syarat. Sebanyak 15 di antaranya berwarna seragam. Selama satu halaman penuh, penyimpanan satu kanal untuk bagian yang memenuhi syarat mengurangi data piksel sebesar 6,20 dari 15,29 MB. Alternatif paling sederhana adalah menggambar tile seragam sebagai persegi warna yang menghemat 1,60 MB data piksel per halaman. Angka kedua termasuk di dalam potensi pertama.
- Scan berwarna menghasilkan nol tile yang memenuhi syarat. Jangan memaksakan grayscale pada kasus tersebut. Sebagian halaman saja yang terlihat secara bersamaan sehingga angka per halaman penuh tidak sama dengan penghematan RAM proses.
- [Format R8Unorm wgpu](https://docs.rs/wgpu/latest/wgpu/enum.TextureFormat.html#variant.R8Unorm) menyimpan satu byte per piksel. Satu tile penuh memerlukan 256 KiB dibandingkan 1 MiB untuk RGBA. Jalur standar [egui-wgpu](https://github.com/emilk/egui/blob/main/crates/egui-wgpu/src/renderer.rs) mengharapkan RGBA8. Untuk R8, gunakan [callback rendering kustom](https://docs.rs/egui-wgpu/latest/egui_wgpu/trait.CallbackTrait.html) yang mengembalikan luminans ke tiga kanal warna. Verifikasi penyaringan tekstur dan konversi gamma di tepi tile.

## Perbandingan penyimpanan grafis

[Eksperimen DX12](profiling/ram-021/textures.csv) mengukur 16 proses baru, empat per varian, dengan urutan diputar. Setiap proses menggunakan wgpu 27.0.1, wgpu-hal 27.0.4, Iris Xe, 2.048 descriptor dan opsi MemoryUsage. Selisih dihitung dari saat sumber CPU siap hingga GPU selesai menerima 12 unggahan, dengan sinkronisasi setiap dua unggahan. Tidak ada jendela, shader untuk menampilkan tile, atau renderer egui di uji ini. Satu atlas berukuran 1536 × 2048 menampung 12 kotak 512 × 512. Data sumber berwarna putih untuk mengisolasi format penyimpanan.

| Penyimpanan | Muatan piksel | Median tambahan RAM privat | Rentang |
| --- | ---: | ---: | ---: |
| 12 tekstur RGBA8 | 12,58 MB | 19,17 MB | 19,16–19,27 MB |
| Atlas RGBA8 | 12,58 MB | 19,14 MB | 19,12–19,20 MB |
| 12 tekstur R8 | 3,15 MB | 8,17 MB | 8,13–8,28 MB |
| Atlas R8 | 3,15 MB | 8,03 MB | 8,01–8,08 MB |

Mengubah format seluruh kelompok ke R8 menghemat 11,00 MB privat pada uji 12 tekstur terpisah. Itu skenario khusus ketika semua tile memenuhi syarat. Menggabungkan tile RGBA8 ke dalam satu atlas hanya berbeda 0,03 MB dan rentang pengukuran bertumpang tindih. Mengisi ulang tekstur tidak menambah working set terukur dalam 16 sesi. PDFast sudah menggunakan [set_partial](https://docs.rs/egui/latest/egui/struct.TextureHandle.html#method.set_partial) untuk menggunakan ulang tekstur yang sama ukurannya di [cache.rs](../crates/pdf-app/src/cache.rs).

Pada Iris Xe, wgpu-hal versi yang diuji menonaktifkan subalokasi. Lihat [riwayat masalah pada wgpu](https://github.com/gfx-rs/wgpu/issues/3552), [alokasi resource DX12](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12device-createcommittedresource), dan [pemeriksaan versi lokal](DX12_EVALUATION.md). Perangkat berbeda perlu diukur ulang.

## Urutan keputusan

1. **Scan besar saat zoom tinggi.** Uji jalur RGBA langsung di dalam proses PDF. Jika perubahan antarmuka internal Hayro terlalu besar, uji perluasan RGB di tempat dengan buffer yang disiapkan sejak awal. Kedua metode memberi [hasil piksel identik](profiling/ram-021/pixel-check.txt) pada sampel terpilih.
2. **Dokumen teks.** Mulai dari tile warna seragam yang bisa diganti dengan persegi tanpa tekstur. Selanjutnya ukur biaya pemeriksaan kanal, transfer, shader R8 dan RGBA campuran pada halaman yang benar-benar terlihat. Pertahankan warna asli, efek dark/sepia, dan seleksi teks. Jangan menambahkan potensi penghematan R8 dan JPEG karena jenis halaman dan saat puncaknya berbeda.
3. **Thumbnail dan fit page.** [jpeg-decoder](https://docs.rs/jpeg-decoder/latest/jpeg_decoder/struct.Decoder.html#method.scale) mendukung pengecilan saat dekode dengan rasio 1/2, 1/4 dan 1/8. Uji ketajaman teks kecil dan kecepatan. Cara ini tidak menyelesaikan zoom tinggi yang membutuhkan resolusi penuh.
4. **File jauh lebih besar.** Hayro 0.10.0 menerima PdfData yang dibungkus Arc, sehingga pemetaan file layak diuji secara terpisah. Untuk sampel scan di sini, seluruh file hanya 6,01 MB. [Dokumentasi memmap2](https://docs.rs/memmap2/latest/memmap2/struct.MmapOptions.html#safety) memperingatkan bahaya jika file diubah pihak lain. Perlu jaminan keutuhan file sepanjang pembacaan. Pemetaan juga bisa menggeser pembebanan dari RAM privat ke memori bersama.
5. **Penggantian backend.** [egui_software_backend 0.0.3](https://docs.rs/crate/egui_software_backend/0.0.3) memerlukan egui 0.34 sedangkan PDFast memakai 0.33.3. [Softbuffer](https://docs.rs/softbuffer/latest/softbuffer/) dapat menampilkan hasil gambar CPU, tetapi tetap memerlukan rasterisasi UI dan buffer tampilan. Belum ada hasil PDFast yang membuktikan jalur ini lebih hemat sambil mempertahankan FPS. Pertahankan wgpu + DX12 hingga ada pembandingan setara.

Untuk menerima sebuah perubahan, ulangi [skenario delapan tab](PERFORMANCE_021.md) pada build release, ukur proses induk dan semua proses PDF secara serentak, lalu bandingkan puncak privat, working set total, durasi render p99, jumlah frame di atas 16,67 ms dan area kosong. Uji akhir presentasi memerlukan layar lokal dengan refresh rate setidaknya 60 Hz. Eksperimen ini belum mengukur FPS aplikasi sesudah integrasi.
