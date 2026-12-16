# Audit dependensi PDFast 0.2.3

16 Desember 2026 · Windows x64 · cargo-deny 0.22.3

## Hasil

| Pemeriksaan | Hasil lokal setelah perubahan |
| --- | --- |
| Advisori RustSec dan paket yang ditarik | Lulus |
| Lisensi menurut deny.toml | Lulus |
| Sumber dependensi | Lulus |
| Paket dalam Cargo.lock, termasuk workspace | 461 |
| Paket eksternal pada jalur dependensi normal Windows x64 | 217 |

Audit awal menemukan [RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253.html) pada lru 0.16.4. Versi minimum di pdf-app dinaikkan menjadi 0.18.2. Cargo.lock memilih 0.18.5. Pemeriksaan ulang lulus tanpa mengabaikan advisori. Temuan dependensi ini belum membuktikan dampak pada dokumen tertentu.

Pemeriksaan menggunakan [kebijakan workspace](../deny.toml) dengan semua fitur dan tanpa filter target. Angka 217 dihitung terpisah dengan menghitung pasangan nama dan versi unik di jalur normal pdf-app untuk target Windows, setelah mengeluarkan ketiga crate workspace. Angka ini tidak mengukur jumlah kode yang tertaut ke executable.

## Lisensi dan distribusi

Kode PDFast menggunakan [Apache-2.0](../LICENSE). Kebijakan mengizinkan lisensi font OFL-1.1 dan Ubuntu-font-1.0 khusus untuk epaint_default_fonts 0.33.3. Crate r-efi menawarkan MIT atau Apache-2.0 atau LGPL-2.1-or-later. Kebijakan dapat memenuhi ekspresi itu melalui MIT atau Apache-2.0. Lisensi dependensi tetap berlaku secara terpisah.

Sebelum mendistribusikan binary, tinjau dan sertakan pemberitahuan yang diperlukan untuk dependensi yang didistribusikan. Untuk font bawaan, periksa berkas Hack-Regular.txt, OFL.txt, UFL.txt dan emoji-icon-font-mit-license.txt di direktori fonts milik epaint_default_fonts. Audit otomatis belum menghasilkan paket pemberitahuan distribusi.

## Reproduksi

```text
cargo deny --locked check advisories licenses sources
cargo tree --locked -p pdf-app --target x86_64-pc-windows-msvc --edges normal --prefix none --format "{p}"
```

Hasil RustSec dapat berubah saat basis data diperbarui. Pemeriksaan ini tidak menilai seluruh kode sumber atau menjamin ketiadaan kerentanan. CI mengulangi audit pada push, pull request, pemicu manual dan jadwal harian.
