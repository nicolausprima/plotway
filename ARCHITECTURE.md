# ARCHITECTURE: `Plotway`

> **Status:** v1.0
> **Acuan:** [PRD.md](./PRD.md) · [DESIGN_SYSTEM.md](./DESIGN_SYSTEM.md) · [ENGINE_SPEC.md](./ENGINE_SPEC.md)

---

## 1. Gambaran Umum Arsitektur

```text
+------------------------------------------------------------------+
|                   Frontend: Svelte 5 + TS + Vite                |
|  Stores (workspace, activeSheet, queryStatus, selection)         |
|  UI: DataPane · Shelves · Marks · ChartPicker · Inspector        |
|  Renderers: ECharts Adapter · DataTable/Pivot · Vega-Lite (F3)   |
+------------------------------+-----------------------------------+
                               | Tauri v2 IPC (`invoke` / events)
                               v
+------------------------------------------------------------------+
|                  Backend Shell: `src-tauri`                     |
|  Commands · AppState (Mutex/RwLock) · CancelToken · File Dialog  |
|  Project IO (`.plotway`) · Keyring Credentials (F2) · Export     |
+---------------+----------------------------------+---------------+
                |                                  |
                v                                  v
+-------------------------------+  +-------------------------------+
|   `crates/tabrust-core`       |  | `crates/tabrust-connectors`   |
|  Dataset Registry (LazyFrame) |  | Feature-gated loaders:        |
|  VizSpec AST & Validation     |  |  - csv, json (default)        |
|  Query Compiler → Polars      |  |  - excel (`calamine`)         |
|  Aggregator / Table Pager     |  |  - sqlite (`rusqlite`, F2)    |
|  Calculated Field Expr (F2)   |  |  - duckdb (optional, F2)      |
|  Join / Hierarchy (F2/F3)     |  |  - postgres / mysql (F2)      |
+-------------------------------+  +-------------------------------+
```

**Prinsip utama:**
1. **Semua kerja berat di Rust.** UI tidak pernah mengolah jutaan baris mentah.
2. **Modular via Cargo workspace.** Ubah kode shell atau konektor tidak me-recompile seluruh engine.
3. **Feature-gated connectors.** Dependency berat (`duckdb`, `sqlx` DB drivers) hanya aktif saat feature dibutuhkan.
4. **Cancelable async queries.** Setiap query memakai `request_id` / token pembatalan agar UI tetap responsif.

---

## 2. Struktur Folder Repository

```text
tabrust/
├── PRD.md
├── DESIGN_SYSTEM.md
├── ARCHITECTURE.md
├── ENGINE_SPEC.md
├── ROADMAP.md
├── Cargo.toml                  # Cargo workspace root + dev/release profile
├── package.json                # Svelte 5 + Vite + TS + ECharts
├── vite.config.ts
├── tsconfig.json
├── crates/
│   ├── tabrust-core/           # Pure Rust engine (tanpa dependency Tauri/UI)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── error.rs        # CoreError (serializable)
│   │       ├── schema.rs       # FieldSchema, FieldRole, DataType
│   │       ├── viz_spec.rs     # VizSpec, ShelfItem, FilterSpec, SortSpec
│   │       ├── compiler.rs     # VizSpec → Polars LazyFrame
│   │       ├── executor.rs     # Run query, pagination, cancel, timing
│   │       ├── expr.rs         # Parser ekspresi calculated field (F2)
│   │       ├── join.rs         # Relasi/join antar dataset (F2)
│   │       └── registry.rs     # DatasetManager (in-memory handles + cache)
│   └── tabrust-connectors/     # Loader sumber data (feature flags)
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs
│           ├── csv_loader.rs
│           ├── json_loader.rs
│           ├── excel_loader.rs # calamine (feature: excel)
│           ├── sqlite_loader.rs# Fase 2 (feature: sqlite)
│           ├── duckdb_loader.rs# Fase 2 (feature: duckdb)
│           └── sql_loader.rs   # Fase 2 (features: postgres, mysql)
├── src-tauri/                  # Tauri v2 shell
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/
│   └── src/
│       ├── main.rs
│       ├── lib.rs
│       ├── state.rs            # AppState (Registry, active queries, settings)
│       ├── commands/
│       │   ├── mod.rs
│       │   ├── data.rs         # open/list/remove/preview dataset
│       │   ├── query.rs        # execute_viz, query_table_page, cancel_query
│       │   ├── project.rs      # save_project, load_project (.plotway)
│       │   └── export.rs       # export_csv, export_parquet, export_pdf
│       └── project_io.rs       # Serialisasi & migrasi versi .plotway
└── src/                        # Frontend Svelte 5 + TypeScript
    ├── main.ts
    ├── App.svelte
    ├── styles/
    │   ├── tokens.css          # Token dari DESIGN_SYSTEM.md
    │   └── base.css
    ├── lib/
    │   ├── ipc.ts              # Wrapper typed `invoke(...)`
    │   ├── types.ts            # Cermin TypeScript untuk schema & VizSpec
    │   ├── stores/
    │   │   ├── workspace.svelte.ts
    │   │   ├── history.svelte.ts   # Undo/Redo stack
    │   │   └── ui.svelte.ts        # Resize panel, collapse, theme
    │   ├── charts/
    │   │   ├── echarts-theme.ts
    │   │   ├── adapter.ts      # QueryResult + VizSpec → EChartsOption
    │   │   └── vega-adapter.ts # Fase 3 (opsional)
    │   └── utils/
    │       ├── format.ts       # Angka, persen, mata uang, tanggal
    │       └── dnd.ts          # Helper drag-and-drop shelf
    └── components/
        ├── Toolbar.svelte
        ├── DataPane.svelte
        ├── ShelfBar.svelte
        ├── FieldPill.svelte
        ├── MarksPanel.svelte
        ├── FilterPanel.svelte
        ├── ChartCanvas.svelte
        ├── DataTable.svelte
        ├── PivotTable.svelte   # Fase 2
        ├── DashboardGrid.svelte# Fase 2
        ├── Inspector.svelte
        ├── StatusBar.svelte
        └── modals/
            ├── ConnectDataModal.svelte
            ├── FilterModal.svelte
            ├── CalcFieldModal.svelte   # Fase 2
            └── ExportModal.svelte      # Fase 2
```

---

## 3. Kontrak IPC Tauri v2

Semua command mengembalikan `Result<T, IpcError>`.

### Struktur Error Seragam
```ts
export interface IpcError {
  code:
    | "FILE_NOT_FOUND"
    | "UNSUPPORTED_FORMAT"
    | "SCHEMA_ERROR"
    | "QUERY_ERROR"
    | "QUERY_CANCELLED"
    | "CONNECTOR_ERROR"
    | "IO_ERROR"
    | "VALIDATION_ERROR";
  message: string;      // Pesan ringkas untuk UI
  detail?: string;      // Detail teknis (toggle di UI)
}
```

### Command Fase 0–1 (Inti)

| Command | Input | Output | Fungsi |
| :--- | :--- | :--- | :--- |
| `get_app_info` | - | `{ name, version, polars_version, os }` | Health check & info status |
| `load_dataset` | `{ path, format?, options? }` | `DatasetMeta` | Muat CSV / JSON / XLSX ke registry |
| `list_datasets` | - | `DatasetMeta[]` | Daftar sumber aktif |
| `remove_dataset` | `{ dataset_id }` | `void` | Tutup dataset & bebaskan RAM |
| `preview_dataset` | `{ dataset_id, offset, limit }` | `TablePage` | Preview cepat (default 100 baris) |
| `execute_viz` | `{ request_id, spec: VizSpec }` | `VizResult` | Kompilasi `VizSpec` → Polars → agregasi |
| `query_table_page` | `{ request_id, spec: VizSpec, offset, limit }` | `TablePage` | Pagination server-side untuk Data Table |
| `get_field_values` | `{ dataset_id, field, search?, limit }` | `string[]` | Daftar nilai unik untuk filter kategorikal |
| `cancel_query` | `{ request_id }` | `boolean` | Batalkan query aktif |
| `save_project` | `{ path, project: ProjectFile }` | `void` | Simpan file `.plotway` |
| `load_project` | `{ path }` | `ProjectFile` | Muat file `.plotway` |

### Command Fase 2–3 (Tambahan)
- `test_db_connection` / `load_db_query` (SQLite, DuckDB, Postgres, MySQL)
- `validate_calc_field` (parse & uji tipe ekspresi sebelum disimpan)
- `create_join_dataset` (gabung 2 dataset terdaftar)
- `export_data` (CSV / Parquet), `export_pdf` (dashboard)
- `cache_dataset_parquet` (Fase 3: snapshot cache cepat untuk 1–10M baris)

---

## 4. Alur Data End-to-End

1. Pengguna drag pill field ke **Rows / Columns / Marks / Filters**.
2. Svelte store (`workspace.svelte.ts`) memperbarui `VizSpec` dan menyimpan snapshot ke stack **Undo/Redo**.
3. Frontend memanggil `execute_viz({ request_id, spec })` dengan debounce ringan (`~120ms` untuk perubahan beruntun).
4. Rust (`tabrust-core::compiler`) memvalidasi `VizSpec`, menyusun `Polars LazyFrame` (filter pushdown → calculated field → group_by → agg → sort → limit).
5. Eksekusi berjalan di thread pool async (`tauri::async_runtime::spawn_blocking`) agar UI thread & IPC tidak pernah terblokir.
6. Hasil agregasi kompak dikirim kembali sebagai `VizResult` (kolom + baris kecil + `elapsed_ms` + `source_rows` + `truncated`).
7. `adapter.ts` mengubah `VizResult` + `VizSpec` menjadi `EChartsOption` lalu merender ulang chart.

---

## 5. Strategi Threading, Memori & Keamanan

- **Non-blocking:** Semua I/O disk dan eksekusi Polars dibungkus `spawn_blocking`.
- **Single-flight per sheet:** Jika sheet yang sama mengirim query baru sebelum yang lama selesai, query lama otomatis dibatalkan via `cancel_query`.
- **Batas payload UI:** `VizResult` dibatasi (default max `10.000` bucket/titik; flag `truncated: true` bila terpotong).
- **Kredensial DB (Fase 2):** Disimpan via OS Credential Manager (`keyring` crate), bukan plaintext di `.plotway`.
- **Mode DB read-only:** Hanya izinkan query `SELECT` / `WITH` pada konektor SQL.
- **Dev build hygiene:**
  ```toml
  [profile.dev.package."*"]
  opt-level = 2

  [profile.dev]
  opt-level = 0
  ```
