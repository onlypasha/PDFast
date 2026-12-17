# Pembaruan bertanda tangan untuk Windows x64

**Transisi dari prarilis v0.3.0.** Prarilis tersebut tidak memuat kunci produksi atau manifest. Penggunanya harus bermigrasi secara manual saat paket bertanda tangan tersedia. CI boleh menyiapkan executable tanpa tanda tangan; kunci rahasia dan penandatanganan tetap di perangkat offline penerbit.

## Migrasi satu kali dari v0.2.2

Updater lama hanya memeriksa metadata GitHub dan mencari aset bernama `pdfast.exe`. Ia tidak mengenali tanda tangan Minisign. Rilis baru memakai nama lain sehingga klien lama tidak akan menawarkan aset resmi baru. Pemeriksaan manual versi lama dapat melaporkan aset tidak tersedia. Ini tidak mencabut kepercayaan klien lama kepada GitHub. Hindari memakai tombol pembaruan lama selama transisi.

Setelah rilis pertama bertanda tangan tersedia, lakukan langkah berikut. Jika kunci tepercaya belum tersedia, tunda instalasi.

1. Tutup PDFast. Jika perlu menjalankan v0.2.2 sambil menunggu, tetapkan `$env:PDFAST_NO_UPDATE_CHECK='1'` di PowerShell lalu jalankan aplikasi dari sesi yang sama. Ini hanya menonaktifkan pemeriksaan otomatis.
2. Dapatkan **seluruh baris kunci publik Ed25519** dari penerbit melalui saluran independen yang identitasnya sudah kamu kenal. Jangan mengandalkan kunci atau skrip yang hanya tersedia bersama unduhan di GitHub. Konfirmasi juga versi yang ingin dipasang. Gunakan [Minisign resmi](https://jedisct1.github.io/minisign/) yang diperoleh melalui jalur tepercaya.
3. Unduh tiga aset ke folder kosong milikmu. Jangan menjalankan executable sebelum selesai memverifikasi.
4. Dari folder itu, jalankan pemeriksaan berikut di PowerShell 7. Contoh ini memakai versi 0.3.1. Sesuaikan jika versi pertama yang ditandatangani berbeda.

```powershell
$ErrorActionPreference = 'Stop'
$pin = (Read-Host 'Kunci publik dari saluran tepercaya').Trim()
if ($pin -cnotmatch '\ARW[A-Za-z0-9+/]{54}\z') { throw 'Kunci tidak valid' }
$v = '0.3.1'
$exe = Get-Item -LiteralPath './pdfast-windows-x86_64.exe'
if ($exe.Length -lt 70 -or $exe.Length -gt 64MB) { throw 'Ukuran tidak valid' }
$hash = (Get-FileHash -LiteralPath $exe.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
$canonical = "PDFast v$v`nwindows-x86_64`n$($exe.Name)`n$($exe.Length)`n$hash`n"
$manifest = Get-Item -LiteralPath './pdfast-update.txt'
if ($manifest.Length -gt 512) { throw 'Manifest terlalu besar' }
$bytes = [IO.File]::ReadAllBytes($manifest.FullName)
if ([Convert]::ToBase64String($bytes) -cne [Convert]::ToBase64String([Text.Encoding]::ASCII.GetBytes($canonical))) { throw 'File tidak cocok' }
minisign -V -H -P $pin -m ./pdfast-update.txt -x ./pdfast-update.txt.minisig
if ($LASTEXITCODE -ne 0) { throw 'Tanda tangan tidak valid' }
Write-Output "Terverifikasi PDFast $v SHA-256 $hash"
```

5. Lanjutkan hanya jika pemeriksaan selesai dengan pesan **Terverifikasi**. Simpan executable lama sebagai cadangan terpisah. Ganti nama file terverifikasi menjadi `pdfast.exe`, pindahkan ke lokasi aplikasi lama dan jalankan. Pertahankan direktori profil yang sama agar riwayat dan posisi baca tetap tersedia. Hapus cadangan lama setelah yakin migrasi berhasil. Jika paket berubah, ulangi verifikasi.

Setelah migrasi, **File → Check for Updates** tersedia pada build yang memuat kunci. Aplikasi memverifikasi manifest sebelum menampilkan penawaran. Persetujuan tetap diperlukan sebelum mengunduh executable.

## Penerbit · persiapan kunci

Gunakan perangkat offline yang dikuasai penerbit dan [Minisign 2.0.1](https://github.com/jedisct1/minisign/releases/tag/2.0.1). Gunakan mode Ed25519 secara eksplisit. Pilih lokasi penyimpanan terenkripsi di luar repo dan folder sinkronisasi. Berikut contoh path pada perangkat offline.

```powershell
minisign -G -E -p E:\PDFast\release.pub -s E:\PDFast\release.key
if ($LASTEXITCODE) { throw 'Pembuatan kunci gagal' }
```

- Masukkan frasa sandi melalui prompt interaktif. Jangan gunakan opsi tanpa enkripsi atau opsi penimpaan. Jangan kirim rahasia ke chat, variabel lingkungan, log, perangkat build atau CI.
- Simpan salinan cadangan terenkripsi di lokasi fisik terpisah. Simpan frasa sandi secara terpisah dan uji pemulihan dengan menandatangani file percobaan di perangkat offline.
- Transfer hanya file publik ke mesin build. Salin **baris kedua saja** dari file publik ke [release.pub](../crates/pdf-app/src/app/update/release.pub). Isinya harus satu baris Base64 56 karakter berawalan RW. Cocokkan seluruh baris melalui saluran independen. Commit dan tinjau perubahan kunci sebelum build. Publikasikan baris itu melalui saluran independen kepada pengguna sebelum migrasi.
- Jangan gunakan kunci uji di source code. File publik yang diubah sesudah kompilasi tidak memengaruhi aplikasi terpasang.

## Penerbit · build dan tanda tangan

Di Windows x64 pada commit bersih yang sudah ditinjau, jalankan tes dan periksa versi Cargo. Gunakan PowerShell 7. Perintah staging akan berhenti jika kunci belum dikonfigurasi atau tidak cocok.

```powershell
$pin = (Read-Host 'Kunci publik terkonfirmasi').Trim()
./tools/release/Stage-Pdfast.ps1 -PublicKey $pin
```

Transfer executable dari `target/staging/v0.3.1` ke direktori kosong pada mesin offline. Periksa versi, commit dan SHA-256 terhadap catatan build tepercaya. Jangan menjalankan binary pada mesin penandatangan. Pakai salinan terpisah dari skrip verifikasi yang sudah ditinjau. Jangan menjalankan skrip baru yang datang bersama kandidat rilis pada perangkat ini.

```powershell
$pin = (Get-Content -LiteralPath E:\PDFast\release.pub -Tail 1).Trim()
$argsVerify = @{ Directory='D:\staging'; Version='0.3.1'; PublicKey=$pin }
./Verify-Pdfast.ps1 @argsVerify -PrepareOffline
Get-Content D:\staging\pdfast-update.txt
# Periksa kelima baris termasuk ukuran dan hash sebelum melanjutkan.
minisign -S -s E:\PDFast\release.key -m D:\staging\pdfast-update.txt -x D:\staging\pdfast-update.txt.minisig
if ($LASTEXITCODE) { throw 'Penandatanganan gagal' }
./Verify-Pdfast.ps1 @argsVerify
```

Setelah verifikasi, pindahkan hanya tiga aset berikut ke mesin distribusi. Ulangi verifikasi menggunakan kunci publik tepercaya pada mesin tersebut.

| Aset | Isi |
| --- | --- |
| `pdfast-windows-x86_64.exe` | Executable final, hingga 64 MiB |
| `pdfast-update.txt` | Lima baris ASCII dengan LF terakhir, tanpa BOM |
| `pdfast-update.txt.minisig` | Tanda tangan Minisign Ed25519 prehashed, hingga 1024 byte |

Urutan baris manifest adalah `PDFast vMAJOR.MINOR.PATCH`, `windows-x86_64`, nama aset .exe, panjang desimal dalam byte dan SHA-256 heksadesimal huruf kecil. Jangan mengedit atau mengonversi akhir baris. Jika executable berubah, buat dan tandatangani ulang manifest di folder baru. Jangan tambahkan alias aset `pdfast.exe`. Pastikan digest GitHub cocok, semua aset lengkap dan tag sesuai versi sebelum menandai rilis stabil. Skrip tidak melakukan publikasi. CI Windows pada branch `release/...` menjalankan staging yang sama dan menyediakan artefak kandidat yang belum ditandatangani, beserta commit, ukuran, dan SHA-256 pada ringkasan run. Jangan publikasikan artefak CI secara langsung; verifikasi dan tandatangani manifest secara offline terlebih dahulu.

## Rotasi dan batas jaminan

Untuk rotasi terencana, buat pasangan berikutnya secara offline. Siapkan satu build transisi dengan kunci publik baru yang diperiksa secara independen. Verifikasi kunci baru saat staging. Tanda tangani manifest transisi dengan kunci lama dan gunakan kunci lama untuk memeriksa paket transisi. Uji perjalanan klien lama → transisi → rilis berikutnya sebelum distribusi. Klien yang melewatkan transisi perlu migrasi manual karena updater hanya melihat rilis terbaru.

Jika kunci hilang atau diduga bocor, hentikan penandatanganan, beri tahu pengguna lewat saluran lain, nonaktifkan pemeriksaan otomatis dan hindari pembaruan manual lewat aplikasi terdampak. Migrasikan ulang dengan kunci baru yang dikonfirmasi di luar GitHub. Belum ada mekanisme pencabutan otomatis.

Tanda tangan mengikat metadata ke executable melalui SHA-256. Ia tidak menjamin keamanan mesin build, mencegah penyembunyian rilis baru, atau menggantikan Authenticode. Prinsip kepercayaan awal dan pemisahan kunci dijelaskan di [The Update Framework](https://theupdateframework.io/docs/metadata/).
