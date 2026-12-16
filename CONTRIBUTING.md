# Berkontribusi ke PDFast

Buat satu perubahan terfokus per commit. Pisahkan pembaruan dependensi, perilaku aplikasi dan dokumentasi bila memungkinkan. Jelaskan alasan, cara verifikasi dan platform yang benar-benar diuji. Ikuti [panduan keamanan](SECURITY.md) untuk laporan sensitif.

Gunakan Rust stable dan simpan Cargo.lock bersama perubahan dependensi. CI menjalankan pemeriksaan berikut pada Windows x64 dan Ubuntu x64.

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked --bin pdfast
```

Untuk audit, gunakan cargo-deny 0.22.3. Jalankan `cargo deny --locked check advisories licenses sources`. Periksa temuan dan perubahan lisensi sebelum memperbarui [kebijakan](deny.toml). Pemeriksaan ini mencakup dependensi transitif. Hasilnya mengikuti data RustSec saat perintah dijalankan.

## Pengujian acak

Tes `generated_page_crops` menghasilkan halaman PDF valid dan memeriksa hasil render pada empat pilihan rotasi, warna dan koordinat acak. Setiap potongan dibandingkan dengan piksel halaman penuh. Satu piksel referensi dihitung dari geometri sumber. Ini adalah fuzzing terstruktur untuk kebenaran gambar. Cakupannya belum meliputi masukan PDF arbitrer, font kompleks atau kerusakan stream.

Tes biasa menjalankan 32 kasus. Job terpisah menjalankan 512 kasus pada push dan pull request serta 10.000 kasus terjadwal. Gunakan seed dan jumlah kasus dari log CI untuk mengulangnya.

```powershell
$env:PDFAST_SEED='2323'
$env:PDFAST_CASES='4096'
cargo test --locked -p pdf-core --test render generated_page_crops -- --exact
```

Jangan commit PDF pribadi. Tes GPU dan JPEG tambahan memerlukan adapter dan fixture lokal. Lihat [prosedur](docs/PERFORMANCE_022.md). Tes updater publik hanya berlaku saat versi Cargo sama dengan rilis terbaru yang ditandatangani oleh kunci yang tertanam.

## Sebelum penerbitan

- Periksa hasil CI, lisensi dan pemberitahuan pihak ketiga, termasuk lisensi font bawaan. Pastikan build berasal dari commit yang ditinjau.
- Verifikasi perilaku jendela, cetak, dan updater secara terpisah. Nyatakan batas hasil pengukuran.
- Ikuti [prosedur kunci dan penandatanganan offline](docs/SIGNED_UPDATES.md). Tinjau pengamanan akun dan penguncian aset sebelum distribusi. Workflow CI tidak memiliki langkah penerbitan.
