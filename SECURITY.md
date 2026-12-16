# Keamanan PDFast

## Cakupan

PDFast 0.2.4 sedang dikembangkan. Rilis publik terakhir saat dokumen ini ditulis adalah 0.2.2. Perbaikan ditujukan ke versi terbaru. Belum ada jaminan pemeliharaan cabang lama.

## Batas perlindungan

Worker memisahkan parsing, ekstraksi teks dan rasterisasi PDF dari jendela. Windows Job Object mengendalikan penggunaan sumber daya dan jumlah proses. Worker mewarisi izin pengguna. PDFast belum membatasi akses worker ke file lain atau jaringan dengan sandbox OS. Hindari membuka lampiran yang mencurigakan dalam sesi yang memiliki akses ke data sensitif.

Batas waktu dan memori dapat menghentikan dokumen yang sah. Batas tersebut tidak mencakup seluruh jendela, GPU, driver dan spooler cetak. Lihat [arsitektur](docs/ARCHITECTURE.md).

Updater v0.2.2 memercayai metadata GitHub. Untuk [migrasi manual](docs/SIGNED_UPDATES.md), konfirmasikan kunci publik lengkap melalui saluran independen. Build v0.2.4 tanpa kunci publik menonaktifkan updater. Build dengan kunci memeriksa tanda tangan Minisign atas manifest sebelum meminta persetujuan unduhan. SHA-256 dan panjang file harus cocok dengan manifest tersebut.

Jika kunci atau rilis diragukan, tolak pembaruan dan tetapkan `PDFAST_NO_UPDATE_CHECK=1` sebelum menjalankan aplikasi. Jangan mengirim kunci privat atau frasa sandi. Tidak ada pencabutan kunci otomatis. Prosedur rotasi dan pemulihan tersedia dalam [panduan penerbit](docs/SIGNED_UPDATES.md).

## Melaporkan masalah

Jika tersedia, gunakan **Security → Report a vulnerability** di [repositori](https://github.com/onlypasha/PDFast/security). Jika tombol itu tidak tersedia, buka issue yang hanya meminta kontak privat. Jangan sertakan dokumen rahasia, kata sandi, path pribadi atau detail sensitif di issue publik.

Dalam laporan privat, sertakan versi PDFast, sistem operasi, gejala, dampak dan contoh sintetis yang aman jika tersedia. Hapus informasi pribadi dari log dan tangkapan layar.
