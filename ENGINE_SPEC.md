# ENGINE_SPEC: `Plotway`

> **Status:** v1.0
> **Engine:** Polars (pure Rust, `LazyFrame`)
> **Acuan:** [PRD.md](./PRD.md) · [ARCHITECTURE.md](./ARCHITECTURE.md)

---

## 1. Tujuan Engine

`crates/tabrust-core` bertindak sebagai **visual query engine ringan**: menerjemahkan struktur deklaratif **`VizSpec`** (dari drag-and-drop shelf) menjadi rencana eksekusi **`Polars LazyFrame`** yang cepat, aman, dan teragregasi sebelum dikirim ke UI.

---

## 2. Klasifikasi Tipe & Peran Kolom

### Tipe Logis (`LogicalType`)
- `String`: teks/kategorikal
- `Integer`: `Int8..Int64`, `UInt8..UInt64`
- `Float`: `Float32`, `Float64`, `Decimal`
- `Boolean`: `bool`
- `Date`: tanggal tanpa jam
- `DateTime`: timestamp

### Aturan Klasifikasi Otomatis (`FieldRole`)
| Tipe Data | Role Default | Ikon Data Pane |
| :--- | :--- | :--- |
| `String`, `Boolean`, `Date`, `DateTime` | **Dimension** (biru) | `Abc`, `✓`, `📅` |
| `Integer`, `Float` | **Measure** (hijau) | `#` |
| Calculated field (F2) | Mengikuti tipe hasil evaluasi | `fx` |

*Catatan:* Pengguna dapat meng-override role (mis. kolom `year` integer diubah menjadi **Dimension**).

---

## 3. Skema `VizSpec` (JSON Internal)

```ts
export type ChartType =
  | "auto"
  | "bar"
  | "column"
  | "bar_stacked"
  | "line"
  | "area"
  | "scatter"
  | "pie"        // Fase 2
  | "donut"      // Fase 2
  | "heatmap"    // Fase 2
  | "pivot"      // Fase 2
  | "table"
  | "kpi"
  | "map"        // Fase 3
  | "vega_lite"; // Fase 3

export type Aggregation =
  | "none"
  | "sum"
  | "avg"
  | "count"
  | "count_distinct"
  | "min"
  | "max"
  | "median";

export type DateGranularity =
  | "year"
  | "quarter"
  | "month"
  | "week"
  | "day"
  | "hour";

export interface ShelfItem {
  field: string;
  role: "dimension" | "measure";
  agg?: Aggregation;              // wajib untuk measure saat mode agregasi
  date_part?: DateGranularity;    // opsional untuk Date / DateTime
  alias?: string;
}

export type FilterSpec =
  | { kind: "in"; field: string; values: string[]; exclude?: boolean }
  | { kind: "range"; field: string; min?: number; max?: number }
  | { kind: "date_range"; field: string; start?: string; end?: string }
  | { kind: "not_null"; field: string };

export interface SortSpec {
  field: string;                  // field atau alias hasil agregasi
  direction: "asc" | "desc";
}

export interface VizSpec {
  version: 1;
  dataset_id: string;
  chart_type: ChartType;
  columns: ShelfItem[];
  rows: ShelfItem[];
  marks: {
    color?: ShelfItem;
    size?: ShelfItem;
    label?: ShelfItem;
    tooltip?: ShelfItem[];
  };
  filters: FilterSpec[];
  sort: SortSpec[];
  limit?: number;                 // Top-N / Limit
  options?: {
    normalize_stack?: boolean;
    orientation?: "vertical" | "horizontal";
    vega_spec_json?: string;      // Fase 3
  };
}
```

---

## 4. Pipeline Kompilasi `VizSpec` → `Polars LazyFrame`

Urutan eksekusi wajib konsisten agar prediksi hasil dan optimasi Polars maksimal:

1. **Resolve Source:** Ambil `LazyFrame` dasar dari `DatasetRegistry` (atau hasil join pada Fase 2).
2. **Calculated Fields (Fase 2):** Tambahkan kolom turunan lewat `.with_columns(...)` bila dirujuk oleh filter/shelf.
3. **Pre-Aggregation Filters:** Terapkan `filters` menggunakan `.filter(...)` (memanfaatkan predicate pushdown Polars).
4. **Deteksi Mode Query:**
   - **Raw Table Mode** (`chart_type === "table"` dan semua shelf `agg === "none"`): hanya `.select(...)` + `.sort(...)` + `.slice(offset, limit)`.
   - **Aggregated Mode** (default untuk semua chart, KPI, pivot):
     - `group_keys` = semua `ShelfItem` bertipe `dimension` di `columns`, `rows`, `marks.color`.
     - Jika ada `date_part`, proyeksikan kolom ekspresi waktu (`dt.year()`, `dt.quarter()`, `dt.month()`, dll.) sebagai key grup.
     - `aggs` = semua `ShelfItem` bertipe `measure` di `columns`, `rows`, `marks.size`, `marks.label`, `marks.tooltip`.
     - Bila `group_keys` kosong (mis. **KPI Card**), lakukan agregasi global langsung via `.select(aggs)`.
     - Bila ada `group_keys`, lakukan `.group_by(group_keys).agg(aggs)`.
5. **Sort & Top-N Limit:** Terapkan `.sort(...)` lalu `.limit(n)` (default safety cap `10_000` baris untuk chart non-table).
6. **Collect:** Jalankan `.collect()` (opsi streaming Polars bila dataset sangat besar).
7. **Serialize ke `VizResult`:**

```ts
export interface VizResult {
  columns: { name: string; logical_type: LogicalType; role: "dimension" | "measure" }[];
  rows: (string | number | boolean | null)[][];
  elapsed_ms: number;
  source_rows: number;
  returned_rows: number;
  truncated: boolean;
  effective_chart: ChartType; // hasil resolusi jika chart_type = "auto"
}
```

---

## 5. Aturan Resolusi `ChartType = "auto"`

Saat pengguna drag field tanpa memilih chart secara manual:

| Kombinasi Shelf | Chart Otomatis |
| :--- | :--- |
| 0 dim, 1 measure | `kpi` |
| 1 dim (`Date`/`DateTime`), ≥1 measure | `line` |
| 1 dim (`String`/`Bool`), ≥1 measure | `column` |
| 2 dim, 1 measure | `bar_stacked` (atau `heatmap` bila diklik di picker) |
| 0 dim, 2 measure | `scatter` |
| ≥1 dim, 0 measure (atau hanya `none`) | `table` |

---

## 6. Strategi Performa 1–10 Juta Baris (~1–2 GB)

1. **Lazy-first untuk CSV/NDJSON:** Gunakan `LazyCsvReader` / `LazyJsonLineReader` dengan *projection pushdown* (hanya baca kolom yang dipakai) dan *predicate pushdown* (filter sebelum agregasi).
2. **Feature Polars minimal:** Aktifkan hanya yang dipakai (`lazy`, `csv`, `json`, `parquet`, `dtype-date`, `dtype-datetime`, `temporal`, `strings`, `abs`, `round_series`, `rank`, `streaming` bila diperlukan).
3. **Excel (`.xlsx`):** `calamine` membaca eager ke `DataFrame` karena format XML zip tidak bisa streaming kolumnar sejati; setelah terbaca, simpan di registry sebagai `DataFrame` (opsi cache ke Parquet pada Fase 3).
4. **Database (Fase 2):** Dorong filter awal lewat query SQL `SELECT ... WHERE ...` sebelum masuk ke Polars bila memungkinkan.
5. **Parquet Internal Cache (Fase 3):** Saat membuka file CSV/XLSX besar (> 100 MB), tawarkan konversi otomatis ke cache `.parquet` di direktori app data agar buka ulang < 1 detik.
6. **Upgrade IPC Tabel Besar (Fase 3):** Jika JSON serialization terasa lambat untuk tabel/scatter padat, tambahkan jalur biner Apache Arrow IPC.

---

## 7. Spesifikasi Analitik Lanjutan

- **Sorting & Top-N (Fase 1):** Sort berdasarkan dimensi alfabet/kronologis atau berdasarkan nilai metrik agregasi (`ASC` / `DESC`), lalu `limit`.
- **Calculated Fields (Fase 2):** Parser ekspresi aritmatika sederhana & aman (`+`, `-`, `*`, `/`, `( )`, `if/else`, fungsi dasar `round`, `abs`, `lower`, `upper`, `coalesce`) yang dikompilasi langsung ke `polars::prelude::Expr`. Tidak memakai `eval` atau eksekusi kode arbitrer.
- **Join / Relasi (Fase 2):** `Inner`, `Left`, `Right`, `Full` join berdasarkan pasangan key kolom antar dua `DatasetId`. Validasi tipe key sebelum join.
- **Cross-Filtering (Fase 2):** Klik elemen chart (bar/slice/point) mengirim filter `{ kind: "in" }` dinamis ke sheet lain di dashboard yang sama tanpa mengubah definisi dataset sumber.
- **Drill-Down Hierarchy (Fase 3):** Urutan tanggal bawaan `year → quarter → month → week → day` + definisi hierarchy kustom (mis. `Negara → Provinsi → Kota`).
