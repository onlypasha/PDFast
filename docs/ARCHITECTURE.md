# Arsitektur PDFast v0.3.0

Dokumen ini menjelaskan kode desktop. [PRD](PRD.md) mencatat sasaran produk. Pengukuran kinerja untuk v0.3.0 tersedia di [laporan benchmark](PERFORMANCE_030.md).

## Batas proses

```text
pdfast  (satu jendela per profil)
  ├─ egui / eframe / wgpu     input, tata letak, cache GPU
  ├─ instance dan profil      penerusan path, riwayat dan posisi baca
  ├─ Rayon                    dua thread untuk tugas latar, IPC dan indeks R-tree
  ├─ cetak Windows            thread terpisah, berbagi proses dokumen
  └─ updater Windows x64      opsional, hanya jika ada kunci publik
          │
  pipe per dokumen melalui worker.rs dan worker/isolated.rs
          │
pdfast --pdfast-worker  (satu proses per dokumen yang dimuat)
  ├─ pdf-core                 validasi, Hayro, teks, outline
  └─ vello_cpu                rasterisasi, filter, pengemasan piksel
```

[main.rs](../crates/pdf-app/src/main.rs) memilih mode worker sebelum inisialisasi jendela. [Instance](../crates/pdf-app/src/instance.rs) memakai kunci profil dan antrean file untuk meneruskan path ke jendela aktif. [Profil](../crates/pdf-app/src/app/profile.rs) menyimpan tema, preferensi dan riwayat lokal. Pengguna Windows dapat mengubah direktori lewat `PDFAST_PROFILE_DIR`.

## Siklus hidup dokumen

1. [App](../crates/pdf-app/src/app.rs) menerima hingga delapan tab. Tab yang belum aktif cukup menyimpan path dan kontrol baca. Saat dipilih, status bergerak dari Dormant ke Loading, lalu Ready, Password atau Error.
2. [Worker Rayon](../crates/pdf-app/src/worker.rs) menjalankan tugas tanpa menunggu parsing di thread UI. Saluran balasan menampung hingga 12 pesan. ID dokumen membedakan balasan yang masih berlaku dari balasan untuk tab yang sudah dilepas.
3. [Session](../crates/pdf-app/src/worker/isolated.rs) membuat proses dengan executable yang sama. Proses utama membuka file dan memeriksa metadata dari handle. Setelah worker siap, ukuran dan kata sandi dikirim lewat stdin, diikuti byte PDF sepanjang ukuran yang sudah diperiksa. Path dan handle file tetap di proses utama. Metadata halaman dikembalikan lewat stdout. Mutex menserialkan permintaan per dokumen. Pesan terstruktur memakai JSON dengan prefiks panjang. Piksel dikirim sebagai byte biner dengan ukuran yang dihitung dari dimensi dan format.
4. Saat berpindah tab biasa, aplikasi melepas proses, cache, indeks teks dan seleksi. Pemulihan membaca ulang file, mengembalikan posisi dan mengulang pencarian bila perlu. Tab dengan kata sandi atau pekerjaan cetak aktif mempertahankan prosesnya.

## Dari halaman ke piksel

- [Viewport](../crates/pdf-app/src/ui/viewport.rs) menangani transformasi, rotasi dan zoom. Hingga skala 1,5, halaman yang muat dalam batas bitmap dapat dirender utuh. Di atasnya, tile berukuran hingga 512 × 512 piksel fisik. Selama zoom, pratinjau dapat dipakai hingga detail siap.
- [Renderer](../crates/pdf-core/src/renderer.rs) memeriksa kelayakan halaman dan tile. Hayro memakai vello_cpu. [Jalur JPEG](../crates/pdf-core/src/jpeg.rs) dapat mendekode langsung ke RGBA untuk satu citra JPEG baseline DeviceRGB opak tanpa pengecilan atau operasi tambahan yang tidak didukung. Kasus lain kembali ke jalur Hayro.
- [Pengemas](../crates/pdf-core/src/pixels.rs) memilih bidang warna seragam, abu-abu R8, indeks palet R8/R16, blok 8 × 8 atau RGBA. [Shader](../crates/pdf-app/src/cache/packed.wgsl) memulihkan warna sebelum interpolasi. Jalur thumbnail dan cetak tetap menggunakan RGBA.
- [Cache LRU](../crates/pdf-app/src/cache.rs) memakai ID dokumen dan spesifikasi tile sebagai kunci. Anggaran mengikuti kebutuhan area terlihat dan prefetch, ditambah 512 KiB. Jalur GPU adaptif memakai 2–48 MiB dan jalur tekstur biasa 8–48 MiB, hingga 512 entri. Ini anggaran data gambar. Driver dan buffer sementara dapat memakai memori tambahan.
- [Teks](../crates/pdf-core/src/text_index.rs) berasal dari glyph Unicode. Pencarian dibagi per kelompok halaman. UI memakai indeks spasial untuk seleksi. PDF gambar tanpa lapisan teks memerlukan OCR eksternal.

## Integrasi OS dan kepercayaan

[Crate pdf-windows](../crates/pdf-windows/src/lib.rs) membungkus operasi Win32 melalui windows-sys, termasuk pemanggilan unsafe. Operasi ini mencakup Job Object, dialog dan antrean cetak, fokus jendela dan pendaftaran pembaca. [Cetak](../crates/pdf-app/src/app/printing.rs) memakai warna asli, memeriksa pembatalan per potongan hingga 1 MiB dan menggabungkan hingga empat potongan pada halaman dengan XObject.

| Batas | Cakupan |
| --- | --- |
| 512 MiB, 20.000 halaman | Dokumen sumber |
| 4.194.304 piksel, sisi hingga 4096 | Satu bitmap keluaran |
| 12 detik | Batas waktu satu permintaan IPC |
| 96 MiB + ukuran file | Batas memori komit satu worker Windows |
| 896 MiB | Jumlah anggaran reservasi worker dalam satu aplikasi |
| 224 MiB + ukuran file | Batas ruang alamat yang diminta saat membuka dokumen pada Unix |

Job Object juga membatasi jumlah proses dalam job dan menghentikannya ketika handle terakhir ditutup. [Launcher Windows](../crates/pdf-windows/src/sandbox.rs) membuat profil AppContainer unik tanpa kapabilitas. CreateProcessW menahan thread utama sampai SID, status AppContainer, daftar kapabilitas kosong dan pemasangan Job Object terverifikasi. Handle yang diwariskan terbatas pada kedua ujung pipe milik anak dan NUL untuk stderr. Lingkungan awal berisi SystemRoot dan LOCALAPPDATA. Worker memeriksa kembali token sebelum membaca stdin. Peluncuran gagal jika isolasi gagal. Watchdog menghentikan worker dan meminta Windows menghapus profil ketika sesi berakhir. Penghentian paksa aplikasi atau kegagalan penghapusan dapat menyisakan profil. Unix masih memakai batas memori dan izin pengguna. Pemanggil langsung pustaka pdf-core tidak otomatis mendapatkan perlindungan proses desktop. Lihat [batas keamanan](../SECURITY.md) dan [Fase 3](PHASE3.md).

[Updater](../crates/pdf-app/src/app/update.rs) berjalan pada Windows x64 jika build memuat kunci publik Minisign Ed25519. GitHub menyediakan metadata dan file. Aplikasi memilih versi stabil lebih baru, membatasi URL dan ukuran, lalu membandingkan manifest dengan representasi kanonis metadata. Verifikasi tanda tangan menghasilkan kandidat terverifikasi yang diperlukan untuk menawarkan dan mengunduh pembaruan.

Setelah persetujuan, updater mengalirkan executable hingga 64 MiB ke file sementara dan memeriksa panjang serta SHA-256 yang disahkan manifest. Updater memeriksa ulang file dan format PE x64 sebelum menutup jendela dan sebelum pemasangan. Setelah penggantian, file tujuan diperiksa sambil menahan handle baca yang mencegah penulisan dan penggantian hingga peluncuran. Jika verifikasi akhir atau peluncuran gagal, aplikasi mencoba memulihkan cadangan. Lihat [format dan migrasi](SIGNED_UPDATES.md).

## Pengujian

Tes unit UI dapat menggunakan dokumen lokal langsung. [Tes integrasi worker](../crates/pdf-app/tests/worker.rs) menjalankan executable sebenarnya. [Panduan kontribusi](../CONTRIBUTING.md) mencakup audit dan tes acak. CI tidak menguji presentasi monitor, driver printer fisik atau instalasi pembaruan.
