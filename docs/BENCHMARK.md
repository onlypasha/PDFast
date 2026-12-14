# Benchmark PDFast di Windows

## Hasil build release 13 Desember 2026

**RAM privat aktif di bawah 80 MB pada kedua dokumen uji.** Saat scroll dan zoom, rata-rata mendekati 60 FPS. Dari 5.400 interval frame, 3.021 melebihi 16,67 ms dan 21 melebihi 20 ms. Interval terlama 24,93 ms. Dengan demikian waktu per frame masih bervariasi meskipun rata-ratanya mencapai target.

Pengujian memakai DirectX 12 pada Intel Iris Xe dengan jendela 1060 × 780 poin dan skala Windows 125%. Windows melaporkan 59 Hz. Setiap PDF diuji tiga kali dalam proses terpisah. Hasil per skenario menggabungkan seluruh sampel dari ketiga pengulangan. Pengukuran jendela kosong dilakukan sekali.

| Dokumen | Median privat saat diam | Puncak privat saat scroll biasa | Puncak privat saat zoom | Puncak privat seluruh uji | Puncak total termasuk memori bersama |
| --- | ---: | ---: | ---: | ---: | ---: |
| Kosong | 24,57 MB | — | — | 24,57 MB | 69,63 MB |
| 12 halaman | 34,32 MB | 43,80 MB | 41,98 MB | 56,97 MB | 99,56 MB |
| 100 halaman | 34,44 MB | 44,23 MB | 42,35 MB | 58,01 MB | 101,19 MB |

Puncak privat terjadi saat scroll pada zoom 228,6%. Jika anggaran 80 MB diterapkan pada total working set termasuk memori bersama, hasil ini masih melampaui batas tersebut.

| Skenario | Interval | FPS | P95 | P99 | Terlama | Lebih dari 20 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Scroll 84,1% | 1.800 | 59,98 | 18,18 ms | 19,39 ms | 21,11 ms | 7 |
| Zoom 84,1–228,6% | 1.800 | 59,99 | 18,23 ms | 19,22 ms | 20,97 ms | 7 |
| Scroll 228,6% | 1.800 | 59,98 | 18,27 ms | 19,29 ms | 24,93 ms | 7 |

Selama gerakan zoom, semua 1.800 frame menggunakan pratinjau. Setelah gerakan berakhir, pratinjau masih digunakan selama 8–9 frame per pengulangan, sekitar 133–150 ms, sebelum detail akhir siap. Pengukur tidak mendeteksi area halaman tanpa tekstur selama ketiga skenario maupun transisi ke resolusi akhir. Pengujian tidak menjamin hasil serupa untuk seluruh file PDF, ukuran layar, atau GPU.

Ukuran executable 15.700.480 byte. SHA-256 `36CA06BFED30BB561CE96FF774981C63B34D91FCF723CF7334308B5272824628`.

## Cara mengulang

Gunakan Python 3.10 atau lebih baru di Windows yang mendukung `PROCESS_MEMORY_COUNTERS_EX2`. Python hanya diperlukan untuk pengujian. Jalankan dari root proyek, biarkan jendela tetap terlihat pada ukuran awal, dan hindari interaksi lain selama pengukuran.

```powershell
cargo build --release --locked
python tools/sample.py
python tools/benchmark.py --label empty
python tools/benchmark.py target/bench-12.pdf --label pages12 --repeat 3
python tools/benchmark.py target/bench-100.pdf --label pages100 --repeat 3
```

Untuk PDF lain, ganti path dengan satu file tanpa password. Setiap pengulangan memulai proses baru, menggerakkan tampilan, lalu menutup jendela. Data per frame dan sampel RAM disimpan di `target/benchmarks`. Gunakan label berbeda untuk mempertahankan hasil sebelumnya.

## Metode

- PDF sintetis berukuran 600 × 780 poin berisi teks dan diagram batang vektor. Pengujian membandingkan dua panjang dokumen, 12 dan 100 halaman. Scroll melewati beberapa halaman awal, tidak menelusuri seluruh dokumen. Foto resolusi tinggi, PDF hasil pemindaian, dan beban banyak tab memerlukan pengukuran terpisah.
- Mode `--benchmark` memakai jendela eframe dan renderer aplikasi yang sama. Input roda mouse ditambahkan lewat `raw_input_hook`. Waktu antar-frame diukur dengan `Instant` pada awal siklus input native. Ini mengukur laju frame aplikasi termasuk waktu menunggu presentasi, tanpa mengukur setiap frame yang benar-benar dipindai monitor.
- Setelah pemanasan 60 frame, tampilan diam diukur selama 90 frame dengan redraw aktif. Scroll turun dan naik masing-masing 150 frame pada 18 poin per frame. Zoom memakai tiga rentang 100 frame dengan Ctrl dan roda mouse, dilanjutkan 60 frame untuk menunggu hasil resolusi akhir. Scroll diulang 300 frame pada zoom tinggi.
- Baris `coverage` berisi nama tahap, jumlah frame dengan area halaman yang belum tersedia, lalu jumlah frame memakai pratinjau. Pratinjau dapat terlihat lebih lunak saat zoom. Baris `result` memuat rentang halaman serta skala minimum dan maksimum.
- FPS dihitung dari jumlah interval dibagi total waktu. P95 dan P99 memakai peringkat terdekat ke atas. Pada 60 FPS anggaran satu frame sekitar 16,67 ms. Angka rata-rata dekat 60 tidak menjamin setiap frame selesai dalam anggaran. Kolom di atas 20 ms membantu membedakan keterlambatan yang lebih besar dari variasi kecil di sekitar waktu sinkronisasi layar.
- Python mengambil sampel memori proses setiap sekitar 25 ms lewat Windows `K32GetProcessMemoryInfo`. Satuan MB desimal. RAM privat aktif memakai `PrivateWorkingSetSize`, metrik yang sama dengan evaluasi MVP sebelumnya. Total working set juga mencakup halaman memori bersama. Puncak privat merupakan maksimum sampel sehingga lonjakan yang lebih singkat bisa terlewat.

## Titik awal

Windows, Intel Iris Xe, ukuran jendela 1060 × 780 poin pada skala 125%. Pengukuran awal memakai satu proses per backend dengan PDF 12 halaman yang sama. Vulkan diuji pada build pembanding. Build Windows akhir memakai DirectX 12.

| Backend sebelum optimasi | Median privat saat diam | Puncak privat saat scroll | Puncak privat saat zoom |
| --- | ---: | ---: | ---: |
| DirectX 12 | 101,51 MB | 107,94 MB | 228,89 MB |
| Vulkan | 127,42 MB | 130,04 MB | 378,89 MB |

Pada DirectX 12, jendela kosong memakai 88,14 MB RAM privat aktif. Batas descriptor GPU diturunkan dari 1.000.000 ke 8.192 untuk cache maksimal 512 tekstur. Worker mengisi buffer egui secara langsung. Cache mengikuti kebutuhan halaman terlihat dan area muat awal. Selama zoom roda mouse, pratinjau diskalakan langsung dan render detail dimulai setelah input berhenti 65 ms.
