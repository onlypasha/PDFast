# Keamanan PDFast

## Cakupan

PDFast 0.2.3 sedang dikembangkan. Rilis publik terakhir saat dokumen ini ditulis adalah 0.2.2. Perbaikan ditujukan ke versi terbaru. Belum ada jaminan pemeliharaan cabang lama.

## Batas perlindungan

Worker memisahkan parsing, ekstraksi teks dan rasterisasi PDF dari jendela. Windows Job Object mengendalikan penggunaan sumber daya dan jumlah proses. Worker mewarisi izin pengguna. PDFast belum membatasi akses worker ke file lain atau jaringan dengan sandbox OS. Hindari membuka lampiran yang mencurigakan dalam sesi yang memiliki akses ke data sensitif.

Batas waktu dan memori dapat menghentikan dokumen yang sah. Batas tersebut tidak mencakup seluruh jendela, GPU, driver dan spooler cetak. Lihat [arsitektur](docs/ARCHITECTURE.md).

Updater Windows x64 meminta persetujuan sebelum mengunduh. SHA-256 berasal dari GitHub yang juga menyimpan executable. Pemeriksaan ini belum mengautentikasi penerbit secara independen. Jika meragukan sumber rilis, tolak pembaruan. Untuk menonaktifkan pemeriksaan otomatis, tetapkan `PDFAST_NO_UPDATE_CHECK=1` sebelum menjalankan aplikasi.

## Melaporkan masalah

Jika tersedia, gunakan **Security → Report a vulnerability** di [repositori](https://github.com/onlypasha/PDFast/security). Jika tombol itu tidak tersedia, buka issue yang hanya meminta kontak privat. Jangan sertakan dokumen rahasia, kata sandi, path pribadi atau detail sensitif di issue publik.

Dalam laporan privat, sertakan versi PDFast, sistem operasi, gejala, dampak dan contoh sintetis yang aman jika tersedia. Hapus informasi pribadi dari log dan tangkapan layar.
