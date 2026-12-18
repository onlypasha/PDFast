# Keamanan PDFast

## Cakupan

Gunakan [rilis stabil terbaru](https://github.com/onlypasha/PDFast/releases/latest). Perbaikan keamanan ditujukan ke versi terbaru. Tidak ada jaminan pemeliharaan untuk cabang lama.

## Batas perlindungan

Worker memisahkan parsing, ekstraksi teks dan rasterisasi PDF dari jendela. Windows Job Object mengendalikan penggunaan sumber daya dan jumlah proses. Build desktop Windows v0.3.0 mewajibkan [AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation) tanpa kapabilitas tambahan untuk setiap worker. Kegagalan membuat profil, memverifikasi token atau memasang Job Object membatalkan peluncuran. Versi publik v0.2.2 dan worker Unix belum memiliki batas akses OS ini.

Akses tetap bergantung pada kebijakan Windows, termasuk ACL untuk semua paket aplikasi, direktori profil sementara dan pengecualian jaringan lokal. Proses utama masih memiliki izin pengguna, membuka berkas, menangani balasan IPC, dan menjalankan fitur cetak serta pembaruan. Hindari membuka lampiran yang mencurigakan dalam sesi yang memiliki akses ke data sensitif.

### Worker Linux dan macOS

[Launcher desktop](crates/pdf-app/src/worker/isolated.rs) mengirim byte PDF dan kata sandi lewat pipe; worker tidak menerima path dokumen. Batas ukuran IPC, batas ruang alamat (`RLIMIT_AS`) dan watchdog per permintaan membatasi penggunaan sumber daya. Ketiganya **bukan** batas izin berkas atau jaringan.

Pada build yang memuat perbaikan ini, sebelum membaca IPC, worker Unix mengatur batas lunak dan keras ukuran berkas core ke nol. Di Linux worker juga menonaktifkan dump memori oleh kernel (`PR_SET_DUMPABLE=0`) dan mewajibkan [`no_new_privs`](https://docs.kernel.org/userspace-api/no_new_privs.html) agar eksekusi program berikutnya tidak memperoleh hak tambahan. Jika pemasangan kebijakan gagal, worker berhenti sebelum parsing; tidak ada percobaan ulang tanpa kebijakan. Pengaturan ini hanya berlaku pada worker, bukan pada UI atau pemanggil pustaka `pdf-core`. Pengaturan core bukan jaminan bahwa tidak ada swap, laporan diagnostik OS, atau rekaman oleh administrator.

**Batas yang masih terbuka:** Linux dan macOS masih menjalankan worker dengan izin akun pengguna. Perbaikan ini tidak memblokir akses berkas pribadi, jaringan, atau pembuatan proses. Untuk PDF yang tidak dipercaya, gunakan lingkungan terpisah tanpa data sensitif dan tanpa jaringan.

Sebelum mengklaim sandbox Unix: tetapkan kebijakan filesystem hanya-baca untuk runtime/font yang diperlukan, tolak akses ke data pengguna dan jaringan, batasi proses turunan serta deskriptor warisan. Uji tiap OS secara native: berkas uji privat dan soket lokal sintetis harus ditolak, sedangkan render font, teks, scan dan PDF berkunci lewat pipe harus tetap berhasil. Worker harus menolak mulai bila kebijakan tersebut tidak bisa dipasang. Ini kriteria penerimaan, bukan fitur yang sudah tersedia.

### Cakupan uji AppContainer

[Tes Windows](crates/pdf-windows/src/sandbox.rs) menjalankan proses uji melalui launcher worker dan memeriksa bahwa pembacaan satu berkas privat ditolak. Tes membuka penerima TCP dan UDP pada port sementara IPv4 127.0.0.1. Proses induk harus berhasil menjangkau keduanya sebelum dan sesudah percobaan anak. Tes gagal jika koneksi TCP anak berhasil atau penerima mendapat datagram anak.

Pada pengujian lokal, koneksi TCP anak melewati batas dua detik dan penerima tidak menerima koneksi. API UDP anak melaporkan enam byte terkirim, tetapi penerima hanya mendapat datagram kontrol. Hasil ini terbatas pada loopback IPv4 di mesin penguji. Akses LAN, internet dan IPv6 belum diuji. Belum ada audit independen. Jalankan `cargo test -p pdf-windows --locked sandbox -- --nocapture` pada Windows untuk mengulang tes.

Batas waktu dan memori dapat menghentikan dokumen yang sah. Batas tersebut tidak mencakup seluruh jendela, GPU, driver dan spooler cetak. Lihat [arsitektur](docs/ARCHITECTURE.md).

Updater v0.2.2 memercayai metadata GitHub. Untuk [migrasi manual](docs/SIGNED_UPDATES.md), konfirmasikan kunci publik lengkap melalui saluran independen. Build v0.3.0 tanpa kunci publik menonaktifkan updater. Build dengan kunci memeriksa tanda tangan Minisign atas manifest sebelum meminta persetujuan unduhan. SHA-256 dan panjang file harus cocok dengan manifest tersebut.

Jika kunci atau rilis diragukan, tolak pembaruan dan tetapkan `PDFAST_NO_UPDATE_CHECK=1` sebelum menjalankan aplikasi. Jangan mengirim kunci privat atau frasa sandi. Tidak ada pencabutan kunci otomatis. Prosedur rotasi dan pemulihan tersedia dalam [panduan penerbit](docs/SIGNED_UPDATES.md).

## Melaporkan masalah

Jika tersedia, gunakan **Security → Report a vulnerability** di [repositori](https://github.com/onlypasha/PDFast/security). Jika tombol itu tidak tersedia, buka issue yang hanya meminta kontak privat. Jangan sertakan dokumen rahasia, kata sandi, path pribadi atau detail sensitif di issue publik.

Dalam laporan privat, sertakan versi PDFast, sistem operasi, gejala, dampak dan contoh sintetis yang aman jika tersedia. Hapus informasi pribadi dari log dan tangkapan layar.
