# PRD: `Plotway`

> **Status:** Disetujui v1.1 (seluruh keputusan awal terkunci)
> **Platform Target:** Windows (Fase 1)
> **Pengguna:** Pribadi / internal tim (alat analisis data cepat & ringan)
> **Stack Utama:** Tauri v2 · Rust (`Polars`) · Svelte 5 + TypeScript + Vite · Apache ECharts (+ Vega-Lite opsional)

---

## 1. Latar Belakang & Tujuan

### Masalah
Aplikasi BI desktop tradisional sering berat di RAM, lambat dibuka, mahal, dan berlebihan untuk kebutuhan analisis data lokal/internal berukuran menengah–besar.

### Tujuan Produk
Membangun aplikasi desktop analitik visual (**`tabrust`**) yang:
- **Ringan & cepat** berkat backend Rust + engine `Polars` (hanya hasil agregasi yang dikirim ke UI).
- **Fokus pada produktivitas desktop** dengan tampilan *Clean Light* dan kepadatan *Compact / Pro Desktop*.
- **Interaktif** dengan mekanisme *drag-and-drop shelf* penuh (Data Pane → Rows / Columns / Color / Size / Label / Filter).
- **Terukur & modular** agar bisa dikerjakan bertahap per fase tanpa scope creep.

### Non-Goals (Bukan Tujuan Awal)
- Kolaborasi cloud real-time / server multi-user / RBAC.
- Versi macOS/Linux pada Fase 1 (arsitektur tetap dijaga lintas-OS).
- Kloning 100% fitur BI enterprise berskala server.

---

## 2. Keputusan Teknis & Arsitektur

| Lapisan | Pilihan | Alasan |
| :--- | :--- | :--- |
| **Desktop Shell** | **Tauri v2** | Binary kecil, RAM jauh di bawah Electron, integrasi OS native. |
| **Data Engine** | **Polars (pure Rust, `LazyFrame`)** | Tanpa beban compile C++ DuckDB, query kolumnar cepat, pushdown filter/proyeksi. |
| **Frontend Framework** | **Svelte 5 + TypeScript + Vite** | Bundle paling ringan, reaktivitas halus, cocok untuk aplikasi desktop ringan dengan state visualisasi kompleks. |
| **Chart Engine Primer** | **Apache ECharts (Canvas/WebGL)** | Lengkap, cepat untuk ribuan titik hasil agregasi, tooltip/zoom/brush matang. |
| **Chart Engine Sekunder** | **Vega-Lite (opsional, Fase 3)** | Grammar of graphics deklaratif untuk kustomisasi visualisasi lanjut. |
| **Drag & Drop / Grid** | HTML5 Drag API / pointer events (shelf) + `gridstack.js` (dashboard, Fase 2) | Ringan, tanpa dependency UI besar. |
| **Konektor Data** | `polars` (CSV/JSON), `calamine` (`.xlsx`), `rusqlite` (SQLite), `sqlx` (Postgres/MySQL), `duckdb` opsional/terpisah di Fase 2 | Tetap modular via feature flags agar build dev cepat. |
| **Komunikasi IPC** | Tauri `invoke` + JSON ringkas (opsi upgrade ke Arrow IPC untuk tabel besar) | UI tidak pernah menerima jutaan baris mentah. |

### Strategi Build Ringan (Rust)
- Pisahkan repo menjadi Cargo workspace:
  - `crates/tabrust-core`: skema `VizSpec`, tipe data, translasi shelf → `Polars LazyFrame`, agregasi.
  - `crates/tabrust-connectors`: loader CSV, JSON/NDJSON, Excel, dan database (pakai Cargo feature flags per konektor).
  - `src-tauri`: command IPC Tauri, window, file dialog, state aplikasi, penyimpanan project.
- Aktifkan feature **minimal** di `polars` (hindari `full`).
- Gunakan linker cepat (`lld` di Windows) dan `opt-level = 2` untuk dependency di profile dev.

---

## 3. Target Performa & Kapasitas (NFR)

| Metrik | Target |
| :--- | :--- |
| **Ukuran dataset utama** | 1–10 juta baris (~1–2 GB di disk) tetap responsif. |
| **RAM idle aplikasi** | ~100–250 MB (Tauri WebView2 + shell kosong), di luar ukuran dataset aktif. |
| **Eksekusi agregasi (1M baris)** | < 1 detik untuk agregasi sederhana (sum/avg/count + group by) pada SSD & CPU modern. |
| **Respons UI** | Drag-and-drop dan resize panel tanpa lag (60 fps); query berat berjalan async non-blocking. |
| **Penyimpanan data ke UI** | Default hasil chart maksimal beberapa ribu bucket/titik; Data Table memakai pagination/virtual scrolling dari sisi Rust. |
| **Keamanan lokal** | Kueri database default *read-only* (`SELECT`), kredensial DB tidak disimpan plaintext di file `.plotway`. |
| **Target OS & Packaging** | Windows 10/11 (x64), installer NSIS/MSI, cek ketersediaan WebView2. |

---

## 4. Arah Desain UI/UX

- **Tema:** **Clean Light** + dukungan **Dark Mode** via CSS tokens (latar netral, kontras data tinggi, aksen graphite terukur untuk UI, palet warna kategorikal terpisah khusus untuk chart).
- **Kepadatan:** **Compact / Pro Desktop**:
  - Top toolbar tipis (buka data, simpan, undo/redo, tab sheet/dashboard, tombol jalankan/refresh).
  - Panel kiri sempit: **Data Pane** (daftar tabel, dimensi, metrik, ikon tipe data).
  - Area tengah: **Shelf** (*Columns*, *Rows*, *Filters*, *Marks*: Color / Size / Label / Tooltip) + **Canvas Visualisasi** maksimal.
  - Panel kanan kontekstual (opsional collapse): **Chart Picker** & **Inspector** (format angka, axis, warna, sorting).
  - Bottom tab bar: `+ Sheet`, `+ Dashboard`, status bar (jumlah baris aktif, durasi query, estimasi RAM).
- Detail token warna, tipografi, spacing, dan spesifikasi komponen akan diatur di **`DESIGN_SYSTEM.md`**.

---

## 5. Rencana Fitur per Fase

> Karena target mencakup semua jenis chart (`a–g`), banyak sumber data, dan drag-and-drop shelf penuh, fitur dibagi ketat per fase agar MVP cepat jalan dan tidak melebar.

### Fase 0: Fondasi & Kerangka Aplikasi
**Target:** Aplikasi Windows terbuka, ringan, koneksi UI ↔ Rust jalan.
- [ ] Inisialisasi repo Tauri v2 + Svelte 5 + TypeScript + Vite.
- [ ] Setup Cargo workspace (`tabrust-core`, `tabrust-connectors`, `src-tauri`).
- [ ] Shell layout *Clean Light / Compact*: toolbar, Data Pane kosong, Shelf kosong, Canvas, status bar.
- [ ] Kontrak IPC dasar (`ping`, `get_app_info`, error serialization terstruktur).
- [ ] Konfigurasi `Cargo.toml` dev profile & minimal Polars features.

### Fase 1: MVP Inti (File Lokal + Drag-and-Drop Shelf + Visualisasi Inti)
**Target:** Alur analisis file lokal end-to-end sudah enak dipakai kerja harian.
- [ ] **Konektor lokal:** CSV, JSON / NDJSON, Excel (`.xlsx` via `calamine`).
- [ ] **Deteksi skema otomatis:** klasifikasi *Dimension* (string, date/datetime, boolean) vs *Measure* (integer, float), preview 100 baris pertama.
- [ ] **Data engine & `VizSpec`:** skema JSON internal yang merepresentasikan shelf, filter, agregasi, sort, limit, dan tipe chart.
- [ ] **Drag-and-drop shelf penuh:**
  - Drag field dari Data Pane ke **Rows**, **Columns**, **Color**, **Size**, **Label**, dan **Filters**.
  - Reorder pill di dalam shelf, drag keluar untuk menghapus.
  - Klik pill untuk ubah agregasi (`SUM`, `AVG`, `COUNT`, `COUNT_DISTINCT`, `MIN`, `MAX`) atau granularitas tanggal dasar.
- [ ] **Filter & urutan dasar:** categorical include/exclude, numeric range, date range, Sorting, Top-N, dan Limit.
- [ ] **Visualisasi Fase 1 (ECharts + Table):**
  - Bar / Column chart (normal, grouped, stacked)
  - Line / Area chart
  - Scatter plot
  - Data Table (server-side pagination / virtual scroll dari Rust)
  - KPI Card / Single Metric
- [ ] **Persistensi project:** Simpan & buka workspace lokal sebagai file `.plotway` (JSON).
- [ ] **Status & performa:** tampilkan waktu eksekusi query (ms), jumlah baris sumber, dan cancel query jika lama.

### Fase 2: Konektor Database, Visualisasi Lanjutan & Dashboard
**Target:** Terhubung ke database, semua chart analitik utama tersedia, bisa merangkai dashboard interaktif.
- [ ] **Konektor database lokal:** `SQLite`, `DuckDB` (opsional lewat Cargo feature agar tidak membebani build dasar jika tidak dipakai).
- [ ] **Konektor database remote:** `PostgreSQL`, `MySQL` (connection manager lokal, mode read-only, query preview lalu load ke Polars `DataFrame`).
- [ ] **Visualisasi Fase 2:**
  - Pie / Donut chart
  - Pivot Table / Crosstab (row & column grouping)
  - Heatmap
- [ ] **Dashboard & Interaksi:**
  - Multi-sheet & halaman Dashboard (drag-resize widget grid).
  - Cross-filtering interaktif antar chart di dalam satu dashboard.
- [ ] **Analitik lanjutan:**
  - Calculated fields dasar (ekspresi aritmatika kolom, mis. `profit / sales`).
  - Join / relasi dasar antar beberapa tabel/file.
- [ ] **Export Fase 2:**
  - Export chart ke PNG / SVG.
  - Export hasil tabel/query ke CSV / Parquet.

### Fase 3: Geospasial, Vega-Lite, Skala Besar & Polish
**Target:** Lengkap untuk analisis berat dan kustomisasi lanjut.
- [ ] **Visualisasi Map:** Choropleth / point map via ECharts GeoJSON.
- [ ] **Vega-Lite Engine (opsional):** mode editor JSON spec untuk grafik kustom di luar preset ECharts.
- [ ] **Optimasi 1–10 juta baris:**
  - Cache internal otomatis ke format Parquet di folder temp/cache project agar reopen instan.
  - Profiling memori & batas aman *out-of-core* / streaming Polars.
  - Upgrade jalur tabel besar ke Arrow IPC bila JSON menjadi bottleneck.
- [ ] **Analitik lanjut:**
  - Drill-down / hierarchy (Tahun → Kuartal → Bulan → Hari).
- [ ] **Export lanjut:**
  - Export dashboard ke PDF.
- [ ] **Build & rilis Windows:** Installer NSIS/MSI, ikon aplikasi, cek ukuran binary & RAM akhir.

---

## 6. Kriteria Sukses MVP (Fase 1)
1. Pengguna dapat membuka file CSV **1 juta baris**, melihat skema kolom dalam hitungan detik, tanpa aplikasi freeze.
2. Drag field ke *Rows / Columns / Color / Filter* langsung menghasilkan chart ECharts yang akurat dan teragregasi di sisi Rust.
3. Berpindah antara Bar, Line, Scatter, Table, dan KPI Card tanpa reload sumber data.
4. Workspace dapat disimpan ke `.plotway` dan dibuka kembali dengan state shelf & filter utuh.

---

## 7. Keputusan Final Scope (#10 & #11)

Seluruh opsi pada pertanyaan #10 dan #11 masuk **scope resmi `tabrust`** dan didistribusikan ke fase berikut agar pengerjaan tetap terkendali:
- **Analitik (#10: semua masuk):** Sorting/Top-N/Limit (Fase 1) · Cross-filter, Calculated fields, Join/relasi (Fase 2) · Drill-down hierarchy (Fase 3).
- **Export (#11: semua masuk):** `.plotway` (Fase 1) · PNG/SVG & CSV/Parquet (Fase 2) · PDF (Fase 3).

---

## 8. Rencana Dokumen Acuan Berikutnya

Setelah PRD ini dikonfirmasi, kita buat bertahap agar tiap keputusan terkunci jelas:
1. **`DESIGN_SYSTEM.md`**: token warna *Clean Light*, tipografi, spacing *Compact*, spesifikasi komponen shelf/pill/panel/tabel. *(Akan tanyakan preferensi visual singkat dulu bila perlu.)*
2. **`ARCHITECTURE.md`**: struktur folder lengkap Rust + Svelte 5, kontrak IPC Tauri, alur data & error handling.
3. **`ENGINE_SPEC.md`**: skema JSON `VizSpec`, aturan deteksi tipe, translasi shelf → `Polars LazyFrame`, strategi cache 1–10M baris.
4. **`ROADMAP.md`**: checklist task teknis per fase siap dieksekusi satu per satu.
