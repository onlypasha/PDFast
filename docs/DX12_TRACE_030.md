# Pengukuran per frame DX12 · PDFast v0.3.0

Pengujian diagnostik lokal Windows x64 pada 16 Desember 2026 menggunakan Intel Iris Xe dan Remote Display 32 Hz. Lihat juga [benchmark aplikasi tanpa instrumentasi](PERFORMANCE_030.md).

## Hasil

**Sebagian besar waktu frame terpakai saat mengambil buffer layar dan menyiapkan upload.** Selama 900 frame gerakan teks, kedua tahap menyerap 45,82% dan 42,13% waktu. Untuk 900 frame gerakan IRS, porsinya 50,12% dan 46,02%. Durasi render pass GPU tertinggi selama gerakan hanya 4,88 ms untuk teks dan 2,48 ms untuk IRS. Pengukuran ini belum membuktikan 60 FPS di layar lokal.

| Skenario | FPS | UI | Acquire | Submit | Present | GPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Kosong, diam | 32,02 | 0,29 | 26,90 | 1,11 | 0,45 | 0,70 |
| Teks, scroll | 31,98 | 0,82 | 16,55 | 0,86 | 0,27 | 1,56 |
| Teks, zoom | 5,37 | 0,80 | 82,19 | 0,68 | 0,32 | 2,85 |
| Teks, scroll setelah zoom | 5,60 | 0,73 | 81,13 | 0,98 | 0,30 | 2,12 |
| IRS, scroll | 5,48 | 0,46 | 92,82 | 0,57 | 0,24 | 1,49 |
| IRS, zoom | 5,60 | 0,54 | 93,40 | 0,59 | 0,27 | 2,22 |
| IRS, scroll setelah zoom | 5,46 | 0,65 | 90,74 | 1,14 | 0,35 | 1,91 |

Kolom waktu berisi median dalam ms. Median upload selama gerakan hanya 1,29 ms untuk teks dan 1,13 ms untuk IRS, tetapi ada lonjakan panjang. Dalam seluruh 2.460 frame termasuk pemanasan, upload melampaui 100 ms sebanyak 321 kali. Pada 313 kejadian, bagian terlama adalah Queue::write_buffer_with untuk staging indeks. Delapan sisanya didominasi pembaruan tekstur. Contoh pada frame teks 489 selama jeda cetak, staging indeks mencapai 503,12 ms dengan GPU 2,06 ms. Lonjakan juga terjadi selama zoom dan scroll.

Data lengkap tersedia untuk [jendela kosong](profiling/dx12-030/trace30-empty-frames.csv), [teks sintetis](profiling/dx12-030/trace30-text-frames.csv) dan [IRS 1960](profiling/dx12-030/trace30-irs-frames.csv). Lihat pula [ringkasan tiap fase](profiling/dx12-030/). Laporan interaktif dihasilkan sebagai `target/benchmarks/frame-trace.html`. Pilih fase, lalu geser pemilih frame atau klik **Slowest frame**.

Masing-masing kasus memakai satu sesi dari build diagnostik SHA-256 `a7c0fd3f665c6c4380ac95ebdf686eec36e4ba36c2761f8063dc2f6aa0ff18be`. Pada percobaan awal DX12 mengembalikan OutOfMemory saat membuat perangkat sebelum pengukuran. Pengulangan berhasil tanpa mengubah konfigurasi. Akar kegagalan inisialisasi belum diketahui. Performa berubah antarsesi, termasuk dalam [kontrol tanpa instrumentasi](PERFORMANCE_030.md). Hindari mengaitkan perbedaan antardokumen hanya dengan kompleksitas PDF.

Durasi panggilan menunjukkan lokasi penantian. Belum dapat dibedakan apakah staging terhenti akibat alokasi, sinkronisasi driver, tekanan antrean atau penjadwalan. Langkah berikutnya adalah mengulang di monitor lokal, kemudian membandingkan batas antrean satu dan dua frame dengan input yang sama sebelum menguji penggunaan ulang staging buffer. Mengubah keduanya sekaligus akan menyulitkan atribusi.

## Cara membaca data

Setiap baris CSV adalah satu frame. Waktu memakai milidetik. Nomor frame dimulai dari nol. Satu jendela kosong memiliki 150 frame. Tiap PDF memiliki 1.155 frame, termasuk pemanasan, diam, simulasi cetak, dan stabilisasi. Perbandingan gerakan mencakup 300 interval scroll, 300 zoom dan 300 scroll setelah zoom.

| Kolom | Yang diukur |
| --- | --- |
| interval | Waktu antarinput benchmark setelah pengaturan laju. FPS dihitung dari 1.000 dibagi rata-rata interval. |
| total | Waktu dari akhir persiapan input sintetis hingga pengaturan laju frame berikutnya selesai. Selisih terhadap interval mencakup persiapan input dan administrasi benchmark. |
| ui | Pemrosesan aplikasi, egui, tessellation dan pekerjaan lain sebelum masuk painter. |
| upload | Persiapan encoder dan sumber daya sebelum meminta surface texture. |
| acquire | Durasi panggilan get_current_texture(), termasuk waktu tunggu ketersediaan buffer. |
| encode | Pembuatan view, perekaman perintah render dan penyelesaian encoder. |
| submit | Durasi Queue::submit di thread pemanggil. |
| cleanup | Pembersihan sumber daya antara submit dan present. |
| present | Durasi panggilan SurfaceTexture::present di CPU. Waktu ketika piksel benar-benar muncul di monitor tidak diukur. |
| event_gap | Dari kembalinya present hingga raw_input_hook berikutnya. Termasuk pekerjaan eframe dan penjadwalan Windows. |
| pacing | Pengaturan input sintetis 60 Hz sebelum interval berikutnya. |
| cpu_work | Jumlah ui, upload, encode dan cleanup. Ini waktu yang berlalu di sisi CPU, termasuk kemungkinan menunggu driver atau lock. |
| thread_cycles | Siklus thread jendela selama pemrosesan sampai present kembali, tanpa worker, jeda event loop dan pacing. Frekuensi CPU berubah sehingga siklus tidak dikonversi ke milidetik. |
| gpu | Selisih dua timestamp GPU di awal dan akhir render pass egui, dikalikan timestamp period dari queue. Tidak mencakup operasi salin di luar pass, antrean sebelum pass, komposisi desktop atau scanout. |

Sembilan tahap dari ui sampai pacing membentuk total. Nilai gpu bertumpang tindih dengan aktivitas CPU. Kolom cpu_work dan rincian upload juga sudah tercakup dalam total. Persentase dihitung dari jumlah durasi tahap dibagi jumlah total dalam kelompok yang sama. Median tidak dijumlahkan.

Rincian upload mencakup command_encoder, renderer_lock, textures, index_stage dan vertex_stage untuk pemanggilan write_buffer_with, index_commit dan vertex_commit untuk pelepasan staging view, serta callbacks. Sisa upload_other mencakup persiapan uniform, penghitungan mesh, resize, penyalinan byte serta overhead alat ukur. Bagian ini tidak mengukur waktu transfer fisik pada bus GPU.

## Reproduksi

Siapkan berkas uji dengan [petunjuk korpus dan fixture](PERFORMANCE_030.md). Gunakan Windows x64, Rust dan Python 3.10 atau lebih baru. Perintah berikut dijalankan dari root repositori.

```powershell
cargo fetch --locked --target x86_64-pc-windows-msvc
python -B tools/build_trace.py
python -B tools/test_trace_dx12.py
python -B tools/trace_dx12.py empty text irs
```

Untuk validasi pada desktop lokal, tambahkan `--local` ke perintah terakhir. Opsi ini menolak sesi remote dan layar utama di bawah 59 Hz. Jalankan pada monitor utama. Gunakan `--summarize` untuk membaca ulang log yang tersedia tanpa meluncurkan aplikasi. Hasil per frame dan ringkasan P50/P99 ada di `target/benchmarks/trace30-*-frames.csv` dan `target/benchmarks/trace30-*-summary.csv`. Pengulangan menimpa file kasus yang sama.

[Builder](../tools/build_trace.py) memakai salinan sementara workspace dan egui-wgpu 0.33.3 dari Cargo. Builder memeriksa setiap titik penyisipan dan gagal bila tidak unik. File asli tetap utuh. Hanya `pdfast-trace.exe` yang meminta fitur TIMESTAMP_QUERY. Build diagnostik memerlukan DX12 dengan dukungan fitur ini dan tidak ditujukan untuk distribusi. Tidak ada perubahan konfigurasi latency, present mode atau backend.

[Pengukur](../tools/frame_trace.rs) mengalokasikan dua timestamp per frame hingga 2.048 frame dan menunda resolve, salin serta map sampai pengukuran selesai. Thread CPU tidak menunggu readback di setiap frame. [Pembaca](../tools/trace_dx12.py) memeriksa kelengkapan frame, fase, nilai numerik, timestamp GPU, total durasi dan rincian upload. Instrumentasi tetap menambah overhead sehingga hasil RAM dari build diagnostik tidak menggantikan benchmark rilis.
