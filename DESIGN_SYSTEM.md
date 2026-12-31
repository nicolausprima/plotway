# DESIGN_SYSTEM: `Plotway`

> **Status:** v1.0 (terkunci)
> **UI Language:** English (matching `src/`)
> **Gaya:** Clean Light · Graphite Minimal (`#18181B`) · Flat Hairline · Modern Soft (`6px / 8px`) · Compact Pro Desktop
> **Acuan:** [PRD.md](./PRD.md)

---

## 1. Prinsip Desain

1. **Data di atas segalanya:** Chrome UI nyaris monokrom (putih, abu netral, graphite `#18181B`) agar mata langsung fokus ke visualisasi dan angka.
2. **Padat tapi rapi:** Ukuran komponen compact ala desktop pro (toolbar tipis, panel sempit, area canvas maksimal) tanpa terasa sesak.
3. **Datar & cepat render:** Pemisah pakai garis tipis `1px` (*flat hairline*), bukan shadow berat. Hanya popover/modal/tooltip mengambang yang memakai shadow sangat halus.
4. **Sinyal semantik jelas:** Warna kuat di luar chart hanya dipakai untuk hal bermakna: terutama **pill biru (*Dimension*)** dan **pill hijau (*Measure*)**.

---

## 2. Token Warna (CSS Variables)

### 2.1 Layer 1: Primitives & Surface (Clean Light + Graphite Minimal)

```css
:root {
  /* Surfaces */
  --bg-app: #f7f7f8;           /* latar belakang workspace luar */
  --bg-surface: #ffffff;       /* panel, sidebar, card, canvas chart */
  --bg-surface-subtle: #f1f2f4;/* hover baris, header tabel, area shelf */
  --bg-surface-active: #e8eaed;/* state pressed / selected netral */

  /* Borders (Flat Hairline) */
  --border-subtle: #e5e7eb;    /* pemisah internal halus */
  --border-default: #d1d5db;   /* input, tombol outline, batas drop-zone */
  --border-strong: #8b929d;    /* fokus hover kuat / divider drag */

  /* Text */
  --text-primary: #18181b;     /* teks utama, judul, nilai penting */
  --text-secondary: #52525b;   /* label UI, nama kolom sekunder */
  --text-muted: #63636c;       /* placeholder, metadata, status bar */
  --text-inverse: #ffffff;     /* teks di atas tombol graphite */

  /* Primary Accent (Graphite Minimal) */
  --accent: #18181b;
  --accent-hover: #27272a;
  --accent-active: #09090b;
  --accent-soft: #f4f4f5;
  --focus-ring: rgba(24, 24, 27, 0.22);
}
```

### 2.2 Layer 2: Semantik & Pill Shelf (Dimension vs Measure)

```css
:root {
  /* Dimension Pill (Kategorikal / Diskrit: Biru Muda) */
  --pill-dim-bg: #dbeafe;
  --pill-dim-bg-hover: #bfdbfe;
  --pill-dim-border: #93c5fd;
  --pill-dim-text: #1e3a8a;
  --pill-dim-icon: #2563eb;

  /* Measure Pill (Numerik / Agregasi: Hijau Muda) */
  --pill-meas-bg: #dcfce7;
  --pill-meas-bg-hover: #bbf7d0;
  --pill-meas-border: #86efac;
  --pill-meas-text: #14532d;
  --pill-meas-icon: #16a34a;

  /* Filter / Invalid / Status */
  --pill-filter-bg: #f4f4f5;
  --pill-filter-border: #a1a1aa;
  --pill-filter-text: #18181b;

  --status-success: #15803d;
  --status-success-bg: #f0fdf4;
  --status-warning: #b45309;
  --status-warning-bg: #fffbeb;
  --status-danger: #b91c1c;
  --status-danger-bg: #fef2f2;
  --status-info: #1d4ed8;
  --status-info-bg: #eff6ff;
}
```

> **Aturan:** Pill *Calculated Field* tetap memakai warna sesuai tipe hasilnya (biru jika dimensi, hijau jika metrik) dan dibedakan lewat ikon `fx` kecil di kiri.

### 2.3 Layer 3: Palet Warna Chart (Terpisah dari UI)

Dipakai oleh **Apache ECharts** dan **Vega-Lite** (aman untuk latar `#ffffff` dan kontras baik):

- **Categorical (10 warna default):**
  `#2563EB` · `#0F766E` · `#D97706` · `#DC2626` · `#7C3AED` · `#0891B2` · `#65A30D` · `#DB2777` · `#EA580C` · `#52525B`
- **Sequential (Heatmap / Choropleth):** `#EFF6FF` → `#93C5FD` → `#3B82F6` → `#1E3A8A`
- **Diverging (Perbandingan +/-):** `#B91C1C` → `#F4F4F5` → `#15803D`
- **Grid & Axis chart:** gridline `#F1F2F4`, garis axis `#D1D5DB`, label axis `#52525B`.

---

## 3. Tipografi

- **UI Sans:** `Inter` (`font-family: "Inter", "Segoe UI", system-ui, sans-serif`)
- **Mono (Angka Kode, SQL, Rumus, Log):** `JetBrains Mono` (`font-family: "JetBrains Mono", ui-monospace, monospace`)
- **Wajib untuk semua angka tabel, axis, KPI, dan status bar:**
  `font-variant-numeric: tabular-nums;`

| Peran | Font | Ukuran | Weight | Line Height |
| :--- | :--- | :--- | :--- | :--- |
| KPI Hero Value | Inter | `28px` | `600` | `1.15` |
| Page / Modal Title | Inter | `15px` | `600` | `1.3` |
| Section Header / Panel Title | Inter | `11px` uppercase | `600` | `1.2` (`letter-spacing: 0.04em`) |
| Body / Menu / Label | Inter | `12.5px` | `400` / `500` | `1.4` |
| Pill / Toolbar Button | Inter | `12px` | `500` | `1.2` |
| Table Cell / Axis Label | Inter | `12px` | `400` | `1.35` |
| Status Bar / Caption | Inter | `11px` | `400` | `1.2` |
| SQL / Expression / ID | JetBrains Mono | `12px` | `400` | `1.45` |

> **Packaging font:** Bundle subset `woff2` (Regular 400, Medium 500, SemiBold 600) agar tetap tajam secara offline tanpa bergantung CDN internet.

---

## 4. Radius, Border & Elevation

| Elemen | Nilai |
| :--- | :--- |
| **Border default** | `1px solid var(--border-subtle)` / `var(--border-default)` |
| **Radius komponen** (button, input, select, dropdown item) | `--radius-sm: 6px` |
| **Radius panel / card / modal / widget dashboard** | `--radius-md: 8px` |
| **Radius pill shelf** | `--radius-pill: 9999px` |
| **Radius tiny badge / keycap** | `--radius-xs: 4px` |
| **Shadow flat (default panel & widget)** | `none` |
| **Shadow floating (popover, dropdown, tooltip, drag ghost)** | `0 4px 16px rgba(24, 24, 27, 0.10), 0 0 0 1px var(--border-subtle)` |

---

## 5. Spacing & Layout Shell (Compact / Pro Desktop)

Skala spacing dasar kelipatan `4px`: `2, 4, 6, 8, 12, 16, 20, 24px`.

### Dimensi Shell Utama (Min window: `1024 × 640`, target nyaman: `1366 × 768`+)

```text
+-------------------------------------------------------------------+
| Top Toolbar (36px): logo, file, save, undo/redo, refresh, export |
+---------------+-----------------------------------+---------------+
|               | Columns Shelf (32px min)          |               |
|               +-----------------------------------+  Inspector &  |
|   Data Pane   | Rows Shelf (32px min)             |  Chart Picker |
|    (220px,    +---------------+-------------------+    (240px,    |
|   resizable   | Marks /       |                   |   collapsible |
|  180–340px)   | Filters       |   Canvas Chart /  |   resizable)  |
|               | (160px strip  |   Data Table      |               |
|               |  opsional)    |   (flex: 1)       |               |
+---------------+---------------+-------------------+---------------+
| Sheet / Dashboard Tab Bar + Status Bar (30px): rows · ms · RAM   |
+-------------------------------------------------------------------+
```

- **Top Toolbar:** tinggi `36px`, padding horizontal `8px`, gap item `4px`.
- **Data Pane (kiri):** default `220px`, resizable `180–340px`.
- **Inspector / Chart Picker (kanan):** default `240px`, dapat di-collapse jadi strip tipis `36px`.
- **Shelf Row (*Columns*, *Rows*):** tinggi minimal `32px`, padding `4px 8px`, bisa *wrap* jika pill banyak.
- **Tab Bar & Status Bar (bawah):** tinggi `30px` gabungan (kiri tab sheet/dashboard, kanan info `baris · waktu query (ms) · RAM`).
- **Padding Canvas:** `12px` di luar, `12px–16px` di dalam frame chart putih.

---

## 6. Spesifikasi Komponen Inti

### 6.1 Pill di Shelf (*Dimension* & *Measure*)
- Tinggi: `22px`, padding horizontal `8px`, radius `9999px`, border `1px`.
- Konten kiri→kanan: `[ikon tipe / agregasi kecil] [nama field / SUM(sales)] [caret ▼ opsional]`.
- **Dimension:** `--pill-dim-bg`, border `--pill-dim-border`, teks `--pill-dim-text`.
- **Measure:** `--pill-meas-bg`, border `--pill-meas-border`, teks `--pill-meas-text`.
- **Hover:** sedikit lebih gelap (`-bg-hover`).
- **Dragging:** ghost pill dengan shadow floating, opacity `0.9`, kursor `grabbing`.
- **Drop zone aktif:** border dashed `1.5px var(--accent)` + latar `var(--accent-soft)`.
- **Invalid / Error:** border `--status-danger`, teks `--status-danger`, tooltip jelaskan penyebab.

### 6.2 Data Pane
- Header `DATA` (11px uppercase), diikuti dropdown sumber aktif + tombol `Data`.
- Kotak search field tipis (`26px` tinggi).
- Dua grup terpisah garis hairline:
  - **Dimensions** (ikon warna `--pill-dim-icon`: `Abc` teks, `📅` tanggal, `✓` boolean, `🌐` geo).
  - **Measures** (ikon warna `--pill-meas-icon`: `#` angka, `fx` calculated).
- Tinggi baris item: `24px`, hover `--bg-surface-subtle`, double-click langsung kirim ke shelf default.

### 6.3 Tombol & Input
- **Primary Button:** latar `--accent` (`#18181B`), teks putih, tinggi `28px`, radius `6px`, hover `--accent-hover`.
- **Secondary / Outline Button:** latar putih, border `1px var(--border-default)`, teks `--text-primary`.
- **Icon / Ghost Button (toolbar):** `28 × 28px`, transparan, hover `--bg-surface-subtle`.
- **Input / Select:** tinggi `28px`, radius `6px`, border `1px var(--border-default)`, focus ring `2px var(--focus-ring)`.

### 6.4 Data Table & Pivot Table
- Header sticky: latar `--bg-surface-subtle`, tinggi `28px`, teks `600`, border bawah `1px var(--border-default)`.
- Baris data: tinggi `26px`, border bawah `1px var(--border-subtle)`, tanpa zebra berat (cukup hover baris).
- Kolom teks **rata kiri**, kolom angka **rata kanan** + `tabular-nums`.

### 6.5 Empty, Loading & Error States
- **Empty Canvas:** tampilkan ikon garis sederhana, 1 kalimat aksi (contoh: *"Drag fields to Columns and Rows to build a chart"*), tanpa ilustrasi ramai.
- **Loading Query:** indikator progres tipis di tepi atas canvas + badge `"Computing..."` + tombol **Cancel** jika > 1 detik.
- **Error:** banner ringkas `--status-danger-bg` dengan border tipis, pesan singkat bahasa Inggris, dan toggle *"Technical details"* untuk stack/query.

---

## 7. Aksesibilitas & Interaksi Keyboard

- Kontras teks terhadap latar minimal **WCAG AA (4.5:1)**.
- Semua tombol, tab, pill, dan menu dapat difokuskan via `Tab` dan menampilkan `--focus-ring`.
- Jangan hanya mengandalkan warna: *Dimension* vs *Measure* juga dibedakan oleh **ikon tipe** (`Abc`/`📅` vs `#`/`fx`).
- Shortcut desktop dasar: `Ctrl+O` (buka data), `Ctrl+S` (simpan `.tabrust`), `Ctrl+Z` / `Ctrl+Y` (undo/redo shelf), `Ctrl+R` (refresh query), `Delete` (hapus pill terpilih).

---

## 8. Aturan Do / Don't

| Lakukan (Do) | Hindari (Don't) |
| :--- | :--- |
| Pakai token CSS dari dokumen ini. | Hardcode kode hex baru di komponen UI. |
| Jaga UI tetap netral graphite + putih. | Memberi gradasi atau warna mencolok pada toolbar/sidebar. |
| Pakai border `1px` untuk memisah panel. | Menumpuk shadow tebal atau card di dalam card. |
| Gunakan `tabular-nums` pada semua angka data. | Membiarkan lebar angka bergeser saat sorting/update. |
| Beri tooltip jelas pada setiap ikon toolbar. | Memakai ikon ambigu tanpa label atau title. |
