# ROADMAP: `Plotway`

> **Status:** v1.0 (siap dieksekusi bertahap)
> **Acuan:** [PRD.md](./PRD.md) · [DESIGN_SYSTEM.md](./DESIGN_SYSTEM.md) · [ARCHITECTURE.md](./ARCHITECTURE.md) · [ENGINE_SPEC.md](./ENGINE_SPEC.md)

---

## Fase 0: Fondasi & Kerangka Aplikasi
**Tujuan:** Repo berjalan di Windows, build Rust cepat, layout *Clean Light / Graphite Minimal* tampil.

- [x] **0.1** Inisialisasi project Tauri v2 + Svelte 5 + TypeScript + Vite di root `tabrust`.
- [x] **0.2** Buat Cargo workspace (`Cargo.toml` root) dengan member: `crates/tabrust-core`, `crates/tabrust-connectors`, `src-tauri`.
- [x] **0.3** Konfigurasi profile dev (`opt-level = 2` untuk dependency) *(linker `lld` opsional belum terpasang)*.
- [x] **0.4** Buat `src/styles/tokens.css` sesuai `DESIGN_SYSTEM.md` *(bundle font `Inter`/`JetBrains Mono` `woff2` lokal masih fallback system font)*.
- [x] **0.5** Bangun shell layout *Compact / Pro Desktop*: `Toolbar`, `DataPane`, `ShelfBar` (`Columns`, `Rows`), `Canvas`, `Inspector` (collapsible), `StatusBar`.
- [x] **0.6** Wiring IPC awal (`get_app_info`) + format `IpcError` seragam.

**Definition of Done (DoD):** `npm run tauri dev` membuka window bersih, resize panel halus, `get_app_info` tampil di Status Bar.

---

## Fase 1: MVP Inti (File Lokal + Drag-and-Drop Shelf + Chart Inti)
**Tujuan:** Analisis data lokal end-to-end (hingga 1M+ baris) sudah nyaman dipakai harian.

### Backend (`tabrust-core` & `tabrust-connectors`)
- [x] **1.1** Implementasi `schema.rs`, `error.rs`, `viz_spec.rs`, `registry.rs`.
- [x] **1.2** Loader CSV (`LazyCsvReader`) & JSON/NDJSON (`LazyJsonLineReader`).
- [x] **1.3** Loader Excel `.xlsx` (`calamine`, feature `excel`).
- [x] **1.4** Compiler `VizSpec` → `Polars LazyFrame`: filter (`in`, `range`, `date_range`, `not_null`), `group_by`, agregasi (`sum`, `avg`, `count`, `count_distinct`, `min`, `max`, `median`), `date_part`, `sort`, `limit` (Top-N).
- [x] **1.5** Executor async + `cancel_query` + `preview_dataset` + `query_table_page` + `get_field_values`.
- [x] **1.6** Simpan & muat workspace lokal `.plotway` (JSON dengan field `version: 1`).

### Frontend (`src/`)
- [x] **1.7** Modal buka data (`CSV`, `JSON/NDJSON`, `XLSX`) + daftar sumber di `DataPane` (Dimensions biru, Measures hijau, search kolom).
- [x] **1.8** Komponen `FieldPill` & `ShelfBar` drag-and-drop penuh:
  - Drag ke `Columns`, `Rows`, `Filters`, `Marks` (`Color`, `Size`, `Label`, `Tooltip`).
  - Reorder pill, drag keluar untuk hapus, klik caret untuk ubah agregasi / `date_part`.
- [x] **1.9** Modal / popover `Filter` (categorical checklist + search, numeric range, date range) + kontrol Sorting & Top-N.
- [x] **1.10** Integrasi **Apache ECharts** + tema default sesuai `DESIGN_SYSTEM.md`:
  - Bar / Column (normal, grouped, stacked)
  - Line / Area
  - Scatter plot
  - KPI Card
  - Data Table (pagination server-side, `tabular-nums`, sticky header)
- [x] **1.11** Undo / Redo (`Ctrl+Z` / `Ctrl+Y`), shortcut dasar (`Ctrl+O`, `Ctrl+S`, `Ctrl+R`, `Delete`), indikator loading + tombol batal query.
- [x] **1.12** Uji performa dengan file CSV 1 juta baris (cek waktu load, query < 1 dtk, tidak freeze): **PASS** (`load 312 ms`, agregasi `51–77 ms`, pagination `46 ms`).

**DoD:** CSV 1M baris terbuka mulus, drag-and-drop shelf menghasilkan 5 visualisasi akurat, `.plotway` bisa disimpan & dibuka ulang utuh.

---

## Fase 2: Database, Visualisasi Lanjutan, Dashboard & Analitik
**Tujuan:** Multi-sumber data (DB lokal & remote), visualisasi lengkap, dashboard interaktif, dan export utama.

### Konektor Database (feature-gated)
- [ ] **2.1** Konektor `SQLite` (`rusqlite`) *(scaffold + read-only guard siap; driver feature-gated belum diaktifkan agar build dev cepat)*.
- [ ] **2.2** Konektor `DuckDB` lokal *(scaffold + read-only guard siap; driver feature-gated belum diaktifkan)*.
- [ ] **2.3** Konektor `PostgreSQL` & `MySQL` *(scaffold + read-only guard siap; driver feature-gated belum diaktifkan)*.
- [x] **2.4** UI Connection Manager + validasi SQL read-only (`SELECT` / `WITH`).

### Visualisasi & Dashboard
- [x] **2.5** Tambah chart: **Pie / Donut**, **Heatmap**, dan **Pivot Table / Crosstab**.
- [x] **2.6** Multi-sheet tab bar (`+ Sheet`, pindah sheet, hapus sheet, persist `.plotway`).
- [x] **2.7** Halaman **Dashboard** (grid 1x/2x) + **Cross-filtering** antar chart.

### Analitik & Export
- [x] **2.8** **Calculated Fields** (`expr.rs` + `CalcFieldModal.svelte`, ikon `fx`).
- [x] **2.9** **Join / Relasi** dasar antar 2 dataset (`Inner`, `Left`, `Right`, `Full`).
- [x] **2.10** Export chart ke **PNG / SVG**.
- [x] **2.11** Export hasil tabel/query ke **CSV / Parquet**.

**DoD:** Terhubung ke SQLite & Postgres/MySQL, dashboard multi-widget dengan cross-filter berjalan, export PNG/SVG/CSV/Parquet valid.

---

## Fase 3: Geospasial, Vega-Lite, Skala 10M & Rilis Windows
**Tujuan:** Fitur penuh tercapai, siap di-build menjadi installer Windows ringan dan stabil.

- [x] **3.1** Visualisasi **Map** (point/bubble map Indonesia offline via ECharts GeoJSON di `geo-id.ts`).
- [ ] **3.2** Integrasi **Vega-Lite** opsional *(ditahan agar bundle UI tetap ringan; aktifkan bila butuh custom declarative spec di luar preset ECharts)*.
- [x] **3.3** **Drill-down Hierarchy** tanggal (`↑ Drill Up` / `↓ Drill Down`: `Year → Quarter → Month → Week → Day → Hour` di `FieldPill.svelte`).
- [x] **3.4** **Export Dashboard/Chart ke PDF** (`@media print` + `window.print()` via menu Export).
- [x] **3.5** Optimasi 1–10 juta baris: **Cache ke Parquet** (`cache_dataset_parquet`) + loader `.parquet` langsung di `tabrust-connectors`.
- [x] **3.6** Packaging Windows installer NSIS (`tauri.conf.json`: `publisher`, `shortDescription`, `icon`, `downloadBootstrapper`).

**DoD:** Seluruh item scope PRD v1.1 terpenuhi, installer Windows berjalan bersih di mesin target tanpa error.

---

## Catatan Disiplin Pengerjaan
- Kerjakan **satu task bernomor per iterasi** agar diff mudah dicek.
- Jangan mengaktifkan dependency Fase 2/3 saat masih di Fase 0–1 (jaga build tetap ringan).
- Perubahan desain atau arsitektur wajib diperbarui di file `.md` terkait sebelum lanjut coding.
