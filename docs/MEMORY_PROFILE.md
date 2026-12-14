# Profil memori per komponen PDFast

Pengukuran Windows pada 13 Desember 2026, Intel Iris Xe, DX12, skala 125%, jendela 1060 × 780 poin. Profil memakai build release dengan pencatat alokasi khusus. Aplikasi yang didistribusikan tetap memakai allocator bawaan.

**Fokus optimasi pertama adalah alokasi tekstur.** Dalam uji terisolasi, memasukkan 12 tile ke renderer menambah 21,44 MB RAM privat. Di jalur CPU, membaca dan mengurai seluruh PDF uji 100 halaman hanya menambah 0,41 MB. Hasil ini mendukung pengujian penggunaan ulang tekstur sebelum memutuskan mengganti pustaka.

## Perbandingan komponen

Setiap baris mengukur perubahan selama operasi tertentu. **Jangan menjumlahkan baris.** Pengujian berjalan dalam proses terpisah, beberapa baris mencakup komponen yang sama, dan sebagian heap Rust juga tercakup di RAM privat. Nilai RAM memakai MB desimal. Kolom heap menunjukkan perubahan bersih byte yang masih dialokasikan ketika operasi selesai.

| Operasi terisolasi | Δ RAM privat | Δ heap Rust (byte) | Mode dan titik ukur |
| --- | ---: | ---: | --- |
| egui-wgpu + wgpu + DX12, buat dan isi 12 tekstur | +21,438 MB | +30.464 | gpu, source → twelve_textures |
| Inisialisasi wgpu + DX12 sampai pipeline egui-wgpu, tanpa jendela | +7,991 MB | +219.088 | gpu, options → pipeline |
| rfd + dialog Open Windows | +7,713 MB | +264 | dialog, worker_ready → dialog_open |
| egui, font, dan layar sambutan tanpa GPU | +4,354 MB | +4.272.396 | egui, baseline → ui_ready |
| Dua tile RGBA siap diunggah, termasuk antrean egui | +2,105 MB | +2.097.780 | cache, cache_empty → staging_pair |
| Satu bitmap RGBA 631 × 820 | +2,073 MB | +2.069.680 | document 100, parse → pixels |
| Font Segoe UI, Semibold dan style, bagian dari uji egui | +1,950 MB | +1.936.746 | egui, context → fonts_style |
| Satu tile RGBA 512 × 512 | +1,053 MB | +1.048.576 | tile 100, parse → pixels |
| Hayro dan vello_cpu setelah render satu halaman ke bitmap yang tersedia | +0,463 MB | +2.238 | document 100, pixels → render |
| Baca file PDF 100 halaman | +0,254 MB | +249.208 | document 100, baseline → file |
| Parsing Hayro dan struktur Document 100 halaman | +0,156 MB | +133.864 | document 100, file → parse |
| Rayon, dua worker setelah menerima tugas kosong | +0,061 MB | +19.064 | pool, channel → pool |
| Crossbeam, satu kanal setelah kirim dan terima | +0,004 MB | +3.744 | pool, baseline → channel |
| Metadata LRU dan egui untuk 12 tile setelah antrean piksel dikosongkan | 0,000 MB | +2.412 | cache, cache_empty → cache_metadata |

Dua worker memiliki reservasi stack masing-masing 8 MiB. Saat menganggur, hanya sebagian kecil yang aktif di RAM. Saat bekerja, tiap worker juga dapat memegang bitmap dan struktur render. Dialog Windows diukur terpisah dengan worker asli. Setelah Cancel, selisih terhadap kondisi sebelum dialog masih +6,726 MB. Uji jendela PDFast memakai simulasi tarik file sehingga tidak memicu dialog.

## Pemakaian aplikasi

Jendela kontrol eframe dengan wgpu, DX12, egui bawaan dan tanpa inisialisasi PDFast memakai **19,41 MB** RAM privat setelah 49 frame. Dari angka itu, 1,78 MB tercatat sebagai heap Rust. Bahkan jendela kontrol sudah melampaui target 10 MB pada perangkat ini. Membatasi tile membantu saat membaca PDF, tetapi target startup juga memerlukan pengurangan biaya jendela dan grafis.

Mode `native` menjalankan aplikasi, membuka dokumen, menggulir, kembali ke halaman awal, melakukan zoom dan menggulir lagi. Tabel ini berisi median absolut pada titik pengamatan setelah tampilan siap. Kolom heap dan tekstur merujuk pada uji 100 halaman.

| Tahap | Privat 12 hlm | Privat 100 hlm | Heap Rust | Tekstur PDF | Muatan piksel PDF |
| --- | ---: | ---: | ---: | ---: | ---: |
| Layar awal | 24,39 MB | 24,38 MB | 5,72 MB | 0 | 0 MB |
| Fit page 84,1% | 38,70 MB | 39,07 MB | 6,14 MB | 3 | 6,21 MB |
| Setelah scroll | 38,81 MB | 39,05 MB | 6,15 MB | 5 | 10,35 MB |
| Zoom 228,6% | 43,29 MB | 43,00 MB | 6,16 MB | 7 | 8,36 MB |
| Setelah scroll pada zoom tinggi | 49,79 MB | 51,22 MB | 6,20 MB | 14 | 13,32 MB |
| 35 frame setelah tab ditutup | 49,88 MB | 50,66 MB | 5,80 MB | 0 | 0 MB |

Pada 100 halaman, median selisih per proses antara layar awal dan setelah tab ditutup masih +26,29 MB RAM privat. Heap Rust hanya bertambah 78.356 byte dan egui tidak mencatat tekstur PDF aktif. Pengukuran ini belum menunjukkan siapa yang menahan seluruh selisih atau berapa lama memori itu bertahan. Uji grafis di bawah memperlihatkan perilaku serupa tanpa memuat parser atau renderer PDF.

## Grafik dan masa hidup tekstur

[Evaluasi lanjutan wgpu dan DirectX 12](DX12_EVALUATION.md) menguji penggunaan ulang tekstur pada aplikasi dan melacak masa hidup resource dengan penghitung internal wgpu.

Uji `gpu` memakai satu sumber piksel 1.048.576 byte yang sudah dialokasikan saat titik awal `source`. Renderer membuat tekstur 512 × 512 RGBA menggunakan `egui_wgpu::Renderer::update_texture`. Setiap dua unggahan diikuti submit dan tunggu GPU. Tidak ada jendela atau dokumen PDF. Inisialisasi termasuk pemilihan adapter (+4,620 MB), pembuatan device (+1,929 MB), serta pipeline (+0,967 MB).

- Dua tekstur pertama menambah 8,548 MB. Untuk 12 tekstur total kenaikannya 21,438 MB, dengan rentang 20,402–21,455 MB. Isi RGBA hanya 12,583 MB. Selisih dapat mencakup alokasi internal, driver, dan buffer transfer.
- Sesudah `free_texture` dan sinkronisasi GPU, median RAM privat tetap 31,54 MB. Dua siklus berikutnya memakai ID baru dan masing-masing melepas 12 tekstur. Median setelah siklus kedua 31,89 MB dan setelah siklus ketiga 32,99 MB. Perubahan berpasangan dari batch pertama ke ketiga +1,442 MB. Tiga siklus belum cukup untuk memastikan ada atau tidaknya kebocoran.
- Uji pembanding `storage` memakai descriptor tekstur dan format salinan yang sama langsung melalui wgpu. Pembuatan 12 tekstur kosong menambah 16,892 MB. Pengisian pertama menambah 2,232 MB. Pengisian ulang ke tekstur yang sama menunjukkan perubahan 0 byte pada ketiga pengulangan. Uji ini menghilangkan langkah seperti pembuatan bind group egui. Angkanya tidak bisa langsung dikonversi menjadi prediksi penghematan aplikasi.

## Puncak render CPU

Pada PDF uji 100 halaman, buffer file dan struktur dokumen memakai 383.072 byte heap. Pada 12 halaman keduanya memakai 47.342 byte. Dalam kedua kasus heap kembali ke nilai awal setelah dokumen dan bitmap dilepas. Untuk satu halaman 631 × 820, `Document::render_into` memerlukan **puncak tambahan 1.415.357 byte** di luar bitmap. Pada satu tile, puncak tambahan 1.414.442 byte.

Pengujian `stages` memisahkan bagian render PDF 100 halaman dan mencocokkan setiap byte hasilnya dengan renderer aplikasi. Kolom puncak dihitung terhadap awal masing-masing langkah sehingga puncak antarbaris tidak dapat dijumlahkan.

| Langkah | Δ heap bersih (byte) | Puncak tambahan (byte) |
| --- | ---: | ---: |
| hayro_syntax dan akses halaman | +132.664 | 134.992 |
| Membuat RenderContext vello_cpu | +25.403 | 25.403 |
| Interpretasi Hayro, membangun dan flush scene vello_cpu | +1.105.286 | 1.370.054 |
| Rasterisasi vello_cpu | +257.344 | 284.668 |
| Melepas scene | −1.385.795 | 0 |

## Metode dan batas pengukuran

- [Data per proses](profiling/measurements.csv) dan [median](profiling/median.csv) memakai byte kecuali jumlah tekstur, nomor proses uji dan halaman. Mode serta jumlah halaman yang berbeda selalu memakai proses baru. Setiap skenario dijalankan tiga kali. Setiap titik menunggu lima sampel Windows dengan jeda 5 ms. Laporan menggunakan median per titik lalu median ketiga pengulangan. Selisih dihitung dalam proses yang sama sebelum diambil mediannya.
- `private_ws` adalah RAM privat aktif proses dari Windows K32GetProcessMemoryInfo EX2. `total_ws` juga mencakup halaman memori bersama. `private_commit` mengukur komitmen memori privat. Pengukuran titik tertentu dapat melewatkan puncak singkat.
- `heap_live` dan `heap_peak` berasal dari peak_alloc pada global allocator Rust. Puncak direset pada setiap titik. Pencatat ini mengukur byte alokasi yang diminta, tidak termasuk stack, fragmentasi, alokasi native Windows atau driver. Instrumentasi dan jeda sampling dapat mengubah perilaku alokasi. Untuk FPS dan puncak RAM build biasa gunakan [benchmark aplikasi](BENCHMARK.md).
- `texture_count`, `pdf_texture` dan `ui_texture` berasal dari pengelola tekstur egui bila tersedia. Ukuran tersebut adalah muatan piksel logis. Uji langsung `gpu` dan `storage` melewati pengelola ini. Laporan allocator wgpu mengembalikan nol atau tidak tersedia meski tekstur aktif, sehingga `gpu_allocated` dan `gpu_reserved` dikosongkan. Pengukuran tidak memisahkan VRAM, driver Intel, runtime DX12 dan wgpu secara eksklusif.
- [PDF sintetis](../tools/sample.py) memuat teks dan diagram vektor. Angka ini berlaku untuk halaman awal pada satu tab, ukuran jendela dan perangkat uji tersebut. PDF hasil pemindaian, font tertanam besar, banyak tab, dan perangkat grafis lain dapat menghasilkan profil berbeda.

## Mengulang di Windows

Jalankan dari root proyek dengan Rust stable dan Python 3.10 atau lebih baru di Windows yang mendukung EX2. Biarkan jendela pada ukuran awal. Uji otomatis menutup jendelanya sendiri.

```powershell
cargo build --release --example memory_profile --locked
python tools/profile_memory.py --repeat 3 --label components
```

Untuk uji dialog opsional, tunggu setidaknya dua detik setelah jendela muncul lalu tekan Esc tanpa memilih file. Ulangi untuk ketiga proses.

```powershell
python tools/profile_memory.py --modes dialog --repeat 3 --label dialog
```

[Program Rust](../crates/pdf-app/src/memory_profile.rs) dan [pengambil sampel Windows](../tools/profile_memory.py) menghasilkan CSV per proses dan median di `target/profiling`. Gunakan `--modes gpu storage` untuk mengulang hanya uji grafis atau `--modes native --pages 100` untuk aplikasi dengan satu PDF 100 halaman.
