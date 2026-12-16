# Keamanan PDFast

## Cakupan

PDFast 0.3.0 adalah prarilis untuk pengujian tanpa tanda tangan Minisign. Rilis stabil terakhir saat dokumen ini ditulis adalah 0.2.2. Perbaikan ditujukan ke versi terbaru. Belum ada jaminan pemeliharaan cabang lama.

## Batas perlindungan

Worker memisahkan parsing, ekstraksi teks dan rasterisasi PDF dari jendela. Windows Job Object mengendalikan penggunaan sumber daya dan jumlah proses. Build desktop Windows v0.3.0 mewajibkan [AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation) tanpa kapabilitas tambahan untuk setiap worker. Kegagalan membuat profil, memverifikasi token atau memasang Job Object membatalkan peluncuran. Versi publik v0.2.2 dan worker Unix belum memiliki batas akses OS ini.

Akses tetap bergantung pada kebijakan Windows, termasuk ACL untuk semua paket aplikasi, direktori profil sementara dan pengecualian jaringan lokal. Proses utama masih memiliki izin pengguna, membuka berkas, menangani balasan IPC, dan menjalankan fitur cetak serta pembaruan. Hindari membuka lampiran yang mencurigakan dalam sesi yang memiliki akses ke data sensitif.

### Cakupan uji AppContainer

[Tes Windows](crates/pdf-windows/src/sandbox.rs) menjalankan proses uji melalui launcher worker dan memeriksa bahwa pembacaan satu berkas privat ditolak. Tes membuka penerima TCP dan UDP pada port sementara IPv4 127.0.0.1. Proses induk harus berhasil menjangkau keduanya sebelum dan sesudah percobaan anak. Tes gagal jika koneksi TCP anak berhasil atau penerima mendapat datagram anak.

Pada pengujian lokal, koneksi TCP anak melewati batas dua detik dan penerima tidak menerima koneksi. API UDP anak melaporkan enam byte terkirim, tetapi penerima hanya mendapat datagram kontrol. Hasil ini terbatas pada loopback IPv4 di mesin penguji. Akses LAN, internet dan IPv6 belum diuji. Belum ada audit independen. Jalankan `cargo test -p pdf-windows --locked sandbox -- --nocapture` pada Windows untuk mengulang tes.

Batas waktu dan memori dapat menghentikan dokumen yang sah. Batas tersebut tidak mencakup seluruh jendela, GPU, driver dan spooler cetak. Lihat [arsitektur](docs/ARCHITECTURE.md).

Updater v0.2.2 memercayai metadata GitHub. Untuk [migrasi manual](docs/SIGNED_UPDATES.md), konfirmasikan kunci publik lengkap melalui saluran independen. Build v0.3.0 tanpa kunci publik menonaktifkan updater. Build dengan kunci memeriksa tanda tangan Minisign atas manifest sebelum meminta persetujuan unduhan. SHA-256 dan panjang file harus cocok dengan manifest tersebut.

Jika kunci atau rilis diragukan, tolak pembaruan dan tetapkan `PDFAST_NO_UPDATE_CHECK=1` sebelum menjalankan aplikasi. Jangan mengirim kunci privat atau frasa sandi. Tidak ada pencabutan kunci otomatis. Prosedur rotasi dan pemulihan tersedia dalam [panduan penerbit](docs/SIGNED_UPDATES.md).

## Melaporkan masalah

Jika tersedia, gunakan **Security → Report a vulnerability** di [repositori](https://github.com/onlypasha/PDFast/security). Jika tombol itu tidak tersedia, buka issue yang hanya meminta kontak privat. Jangan sertakan dokumen rahasia, kata sandi, path pribadi atau detail sensitif di issue publik.

Dalam laporan privat, sertakan versi PDFast, sistem operasi, gejala, dampak dan contoh sintetis yang aman jika tersedia. Hapus informasi pribadi dari log dan tangkapan layar.
