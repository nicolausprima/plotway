<div align="center">
  <img src="./src/assets/logo.svg" alt="Plotway logo" width="96" height="96" />
  <h1>Plotway</h1>
  <p>
    <strong>Fast, lightweight desktop visual analytics powered by Rust, Polars, and Tauri v2.</strong>
  </p>
  <p>
    <img src="https://img.shields.io/badge/Tauri-v2-2563EB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Rust-1.80+-18181B?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/Polars-0.46-16A34A?style=flat-square" alt="Polars" />
    <img src="https://img.shields.io/badge/Svelte-5-FF3E00?style=flat-square&logo=svelte&logoColor=white" alt="Svelte 5" />
    <img src="https://img.shields.io/badge/Apache%20ECharts-Canvas-2563EB?style=flat-square" alt="Apache ECharts" />
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=flat-square" alt="MIT License" />
  </p>
</div>

---

## Overview

**Plotway** is a local-first desktop BI and visual analytics app designed for analysts and developers who want fast exploratory charts without heavy RAM overhead.

Every query, filter, join, aggregation, and export runs natively in **Rust (`Polars LazyFrame`)**. Only compact aggregated results are sent to the UI, keeping drag-and-drop interactions smooth even on large datasets (1M+ rows).

---

## Preview

<div align="center">
  <img src="./docs/screenshots/plotway-workspace.png" alt="Plotway workspace screenshot" width="100%" />
</div>

---

## Highlights

| Area | Capabilities |
| :--- | :--- |
| **Data Sources** | CSV, TSV, JSON, NDJSON, Excel (`.xlsx` / `.xls`), Parquet, and **SQLite** (read-only). Optional feature-gated slots for DuckDB, PostgreSQL, and MySQL. |
| **Interactive Builder** | Pointer-based drag-and-drop for **Columns**, **Rows**, **Filters**, and **Marks** (`Color`, `Size`, `Label`). Works reliably on Windows WebView2. |
| **Visualizations** | Auto, Column, Bar, Stacked Bar, Line, Area, Scatter, Pie, Donut, Heatmap, Pivot Table, Map (offline schematic geo), Data Table (server-side pagination), and KPI Card. |
| **Analytics** | `SUM`, `AVG`, `COUNT`, `COUNTD`, `MIN`, `MAX`, `MEDIAN`; **Quick Table Calculations** (`% of Total`, `Running Total`, `Diff vs Previous`); **Date Drill-down** (`Year -> Quarter -> Month -> Week -> Day -> Hour`); **Calculated Fields** (`fx`, safe parser compiled to Polars `Expr`, no `eval`); **Joins** (`Inner`, `Left`, `Right`, `Full`); Sorting & Top-N limits. |
| **Dashboards** | Multi-sheet tabs (right-click for Rename / Duplicate / Delete); **Tiled** and **Floating** freeform drag/resize layouts; **Text**, **Divider**, and **Blank** objects; custom **Text Style** popover (font, size, bold/italic, align, color); Sheet visibility checklist; cross-filtering; and **Full Screen** presentation mode (`F11` / `Esc`). |
| **Formatting & Export** | Per-sheet number formats (`Automatic`, `Number`, `Rupiah (IDR)`, `Percent`, `Compact`) with decimal control (`0-4`). Export to `CSV`, `Parquet`, `PNG`, `SVG`, and `PDF` (print). Save and reopen full `.plotway` workspaces including dashboard layouts. |
| **Performance** | One-click **Cache to Parquet** (with auto-suggestion for files >= 250k rows), non-blocking async execution, and cancelable queries. |

---

## Built With

- **Desktop Shell:** [Tauri v2](https://v2.tauri.app/) (Windows x64, WebView2)
- **Data Engine:** [Rust](https://www.rust-lang.org/) + [Polars](https://pola.rs/) (`LazyFrame`, minimal features)
- **Local Connectors:** [calamine](https://github.com/tafia/calamine) (Excel), [rusqlite](https://github.com/rusqlite/rusqlite) (bundled SQLite, read-only)
- **Frontend:** [Svelte 5](https://svelte.dev/) + TypeScript + [Vite](https://vite.dev/)
- **Charting:** [Apache ECharts](https://echarts.apache.org/) (Canvas renderer)

---

## Quick Start

### Prerequisites

- **Node.js** (LTS)
- **Rust** stable toolchain (`x86_64-pc-windows-msvc`)
- **Visual Studio Build Tools** with **Desktop development with C++** (MSVC + Windows SDK)

### Development

```powershell
npm install
npm run tauri dev
```

### Build Windows Installer (NSIS)

```powershell
npm run tauri build
```

### Checks & Benchmark

```powershell
npm run check
npm run build
cargo check --workspace
```

Run the optional 1M-row CSV benchmark:

```powershell
$env:TABRUST_BENCH_CSV="C:\path\to\your_1m.csv"
cargo test -p tabrust-connectors --test perf_1m -- --nocapture
```

---

## Project Structure

```text
.
├── crates/
│   ├── tabrust-core/        # VizSpec, schema inference, expr parser, join, Polars compiler, executor
│   └── tabrust-connectors/  # CSV, JSON/NDJSON, Excel, Parquet, SQLite (read-only), DB guard
├── src-tauri/               # Tauri v2 shell, IPC commands, dialogs, .plotway project I/O
└── src/                     # Svelte 5 UI, pointer DnD, ECharts adapter, Dashboard builder, icons
```

---

## Privacy & Security

- **100% local processing:** No telemetry, no cloud uploads, and no external analytics calls.
- **No `eval`:** Calculated fields use a strict recursive-descent expression parser compiled directly to Polars expressions.
- **Read-only SQL guard:** Database queries are restricted to `SELECT` and `WITH` statements.
- **Content Security Policy:** Configured in `src-tauri/tauri.conf.json`.

---

## License

Licensed under the **MIT License**. See [LICENSE](./LICENSE) for details.
