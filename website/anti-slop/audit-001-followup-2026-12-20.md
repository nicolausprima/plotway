# antislop Audit 001 — Follow-up Report

**Tanggal:** 2026-12-20  
**Cakupan:** Seluruh temuan `#1`–`#17` dari `audit-001-2026-12-20.md` (disetujui: `semua`).

---

## Status Perbaikan

| # | Aturan | Status | Perubahan yang Diterapkan |
|---|---|---|---|
| 1 | R-02 | FIXED | Em dash (`—`) di `pages/pelengkap.html` diganti koma (`, tanpa eval.`). Total em dash: **0**. |
| 2 | R-17/R-36/R-38 | FIXED | Klaim `210 MS` dan kartu palsu `LAZYFRAME` dihapus dari `pages/landing.html`. |
| 3 | R-17/R-36/R-38 | FIXED | Klaim `~15 MB` dihapus dari `pages/alur-konversi.html` langkah `01`. |
| 4 | R-18/R-36/R-38 | FIXED | 3 testimoni fiktif dihapus dan diganti section **Bukti Teknis & Stack Terbuka** (MIT + perintah benchmark `perf_1m` asli dari `README.md`). |
| 5 | R-23 | FIXED | Logo asli `src/assets/logo.svg` disalin ke `assets/logo.svg` dan dipakai di header & footer ketiga halaman. Screenshot asli `docs/screenshots/plotway-workspace.png` disalin ke `assets/plotway-workspace.png`. |
| 6 | R-26 | FIXED | `<form>` mati di `pages/alur-konversi.html` dihapus (karena Recto melarang `<script>`) dan diganti panduan perintah build nyata (`npm install`, `npm run tauri dev`, `npm run tauri build`, `cargo check --workspace`) dengan label jujur bahwa installer publik belum tersedia (`coming soon`). |
| 7 | R-27 | FIXED | Ditambahkan referensi eksplisit status runtime aplikasi (*Empty state*, *Loading state*, *Error state* `IpcError`) di `pages/alur-konversi.html`. |
| 8 | R-03 | FIXED | Seluruh tautan navigasi, tombol pill, `<summary>`, dan footer diberi `min-height: 44px` (48px untuk CTA utama). |
| 9 | R-32/R-39 | FIXED | Ditambahkan `<style data-recto-motion>` di ketiga halaman untuk `cursor: pointer`, `:focus-visible` ring 2px `--color-brand`, `:hover`, `:active`, dan `prefers-reduced-motion: reduce`. |
| 10 | R-35 | VERIFIED | Pemeriksaan otomatis `responsive.py` dan audit kode (`img`, `href`, anchor `#id`, `<details>`, em dash, script, form) lulus semua. Klik manual di browser tidak dijalankan karena ini file desain statis Recto. |
| 11 | R-09 | FIXED | Pill kapsul berulang di atas H1/H2 dihapus dari semua halaman; diganti keterangan teks tenang satu baris. |
| 12 | R-14 | FIXED | **Manfaat** diubah menjadi layout asimetris 2 kolom (3 baris horizontal berbatas garis atas). **Fitur** diubah menjadi 1 kartu unggulan lebar + 4 item grid 2×2. |
| 13 | R-22 | FIXED | Grid dekoratif `LAZYFRAME` di hero `pages/landing.html` diganti screenshot produk asli `../assets/plotway-workspace.png` (`width="1366" height="768" fetchpriority="high"`). |
| 14 | R-06 | FIXED | `Doto` (`--font-matrix`) dibatasi hanya untuk angka/step (`1-10M`, `< 1 S`, `100-250`, `100%`, `01`–`04`, `10K`, `120`, `250K+`). Metadata non-numerik dipindahkan ke `Inter`. |
| 15 | R-05 | FIXED | Ritme section di `pages/landing.html` divariasikan: Hero split screenshot -> NFR band -> Manfaat asimetris -> Fitur unggulan + grid 2×2 -> Bukti teknis & benchmark -> Accordion FAQ -> Closing CTA kompak. |
| 16 | R-31 | FIXED | Komentar `Design Read` dan dial (`ENERGY/RHYTHM/MOTION`) ditambahkan di baris awal setiap file halaman. |
| 17 | R-39 | FIXED | FAQ di `pages/landing.html` diubah ke accordion native `<details><summary>` (aksesibel via keyboard tanpa JS). |
