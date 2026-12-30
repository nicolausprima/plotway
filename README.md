<div align="center">
  <img src="./src/assets/logo.svg" alt="Plotway logo" width="96" height="96" />
  <h1>Plotway</h1>
  <p>
    <strong>Free, offline desktop visual analytics for 1M+ row datasets.</strong>
  </p>
  <p>
    Built with Rust, Polars, Tauri v2, Svelte 5, and Apache ECharts. The desktop app processes data locally without uploading datasets.
  </p>

  <p>
    <a href="https://github.com/nicolausprima/plotway/releases/download/v0.4.1/Plotway_0.4.1_x64-setup.exe">
      <img src="https://img.shields.io/badge/Download%20for%20Windows-v0.4.1%20(x64)-2563EB?style=for-the-badge&logo=windows&logoColor=white" alt="Download Plotway for Windows" />
    </a>
    <a href="https://plotway.vercel.app/">
      <img src="https://img.shields.io/badge/Website-plotway.vercel.app-16A34A?style=for-the-badge" alt="Visit Plotway Website" />
    </a>
    <a href="https://github.com/nicolausprima/plotway/releases">
      <img src="https://img.shields.io/badge/Releases-All%20Versions-18181B?style=for-the-badge&logo=github&logoColor=white" alt="All Releases" />
    </a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/Tauri-v2-2563EB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Rust-1.80+-18181B?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/Polars-0.46-16A34A?style=flat-square" alt="Polars" />
    <img src="https://img.shields.io/badge/Svelte-5-FF3E00?style=flat-square&logo=svelte&logoColor=white" alt="Svelte 5" />
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=flat-square" alt="MIT License" />
  </p>
</div>

> **Windows SmartScreen note:** Plotway builds are open source and not yet code-signed with a paid certificate. If Windows shows an "Unknown publisher" warning when opening the installer, click **More info -> Run anyway**.

---

## Preview

<div align="center">
  <img src="./docs/screenshots/plotway-workspace.png" alt="Plotway workspace screenshot" width="100%" />
</div>

---

## Quick Install (Windows x64)

No Node.js, Rust, or Visual Studio Build Tools required for normal users:

1. Download **[Plotway_0.4.1_x64-setup.exe](https://github.com/nicolausprima/plotway/releases/download/v0.4.1/Plotway_0.4.1_x64-setup.exe)** (~19 MiB, includes `plotway-mcp.exe`).
2. Run the installer (if Windows SmartScreen prompts, click **More info -> Run anyway**).
3. Launch **Plotway** and click **Try Sample Data** to explore the built-in 500-row retail sales dashboard right away.

---

## Measured 1M-Row Performance

Tested locally on **Windows x64** (`13th Gen Intel Core i7-13650HX`, `16 GB RAM`, `SSD`) using the included `perf_1m` integration benchmark on a 1-million-row CSV file:

| Metric | Measured Result |
| :--- | :--- |
| **Load 1M-row CSV** | **`312 ms`** |
| **Aggregations (1M rows)** | **`51-77 ms`** |
| **Table Pagination (1M rows)** | **`46 ms`** |
| **Windows Installer Size (`v0.4.1`)** | **`~19 MiB`** (NSIS x64, with built-in MCP) |
| **Peak RAM (1M rows)** | *Not yet formally benchmarked* |

*Results vary by CPU and storage speed. RAM usage is intentionally kept low by using Windows WebView2 instead of a bundled Chromium runtime and returning only compact aggregated results to the UI.*

Reproduce on your own machine:

```powershell
$env:TABRUST_BENCH_CSV="C:\path\to\your_1m.csv"
cargo test -p tabrust-connectors --test perf_1m -- --nocapture
```

---

## Highlights

| Area | Capabilities |
| :--- | :--- |
| **Instant Onboarding** | Minimal Welcome Screen with **Try Sample Data** (500-row offline retail sales dataset + 3 pre-built sheets + Executive Dashboard), **Continue last session**, **Recent Files** (middle-truncated paths with hover tooltip), clickable logo home toggle, and a 5-step **Guided Tour** (`?`). |
| **Data Sources** | CSV/TSV (multi-file import with delimiter, header, encoding options & live preview), JSON, NDJSON, Excel (`.xlsx` / `.xls` / `.xlsm`), Parquet, **SQLite**, **PostgreSQL**, and **MySQL / MariaDB** (all read-only). **Planned**: DuckDB. |
| **Interactive Builder** | Pointer-based drag-and-drop for **Columns**, **Rows**, **Filters**, and **Marks** (`Color`, `Size`, `Label`). Works reliably on Windows WebView2. |
| **Visualizations** | 14 types: Auto, Column, Bar, Stacked Bar, Line, Area, Scatter, Pie, Donut, Heatmap, Pivot Table, Map (offline schematic geo), Data Table (server-side pagination), and KPI Card with inline editable labels. |
| **Advanced Analytics** | **Dual-Axis Chart**, **Average & Target Reference Lines**, linear regression **Trendline**, **KPI Delta (%)**, **Interactive Drill-Down** with breadcrumbs, `SUM`/`AVG`/`COUNT`/`COUNTD`/`MIN`/`MAX`/`MEDIAN`, **Quick Table Calculations**, **Date Drill-down**, **Calculated Fields** (`fx`, no `eval`), and **Joins**. |
| **Styling & Themes** | 6 one-click color palettes (`Default`, `Ocean`, `Warm`, `Forest`, `Mono`, `Vibrant`), Legend show/hide/position & label editor, Gridlines/Axis toggles, right-click quick controls, custom Canvas & Card backgrounds/borders, and custom Title Text Style popover. |
| **Dashboards** | Multi-sheet tabs with custom **Rename Sheet** modal; **Tiled** and **Floating** freeform drag/resize layouts; **Text**, **Divider**, and **Blank** objects; sidebar **Global Filter**; click-outside cross-filter reset; synced **Sort & Top-N**; and edge-to-edge **Full Screen** presentation mode (`F11` / `Esc`). |
| **Export & Updates** | Export charts, **Table**, **Pivot**, and **KPI** views to `PNG` / `SVG` / `CSV`, **Copy as Image**, plus `Parquet`, `PDF` (print), and single-chart templates (`.pwviz`). Save full `.plotway` workspaces (including **join definitions**) with **auto-save & session restore** (skipping redacted remote DB credentials). Built-in **one-click in-app update installer** from GitHub Releases. |

---

## Built With

- **Desktop Shell:** [Tauri v2](https://v2.tauri.app/) (Windows x64, WebView2)
- **Data Engine:** [Rust](https://www.rust-lang.org/) + [Polars](https://pola.rs/) (`LazyFrame`, minimal features)
- **Database Connectors:** [calamine](https://github.com/tafia/calamine) (Excel), [rusqlite](https://github.com/rusqlite/rusqlite) (bundled SQLite), [postgres](https://github.com/sfackler/rust-postgres) (PostgreSQL, read-only), [mysql](https://github.com/blackbeam/rust-mysql-simple) (MySQL / MariaDB, read-only)
- **Frontend:** [Svelte 5](https://svelte.dev/) + TypeScript + [Vite](https://vite.dev/)
- **Charting:** [Apache ECharts](https://echarts.apache.org/) (Canvas renderer)

---

## Build from Source (Developers)

Only needed if you want to modify or compile Plotway yourself.

### Prerequisites

- **Node.js** (LTS)
- **Rust** stable toolchain (`x86_64-pc-windows-msvc`)
- **Visual Studio Build Tools** with **Desktop development with C++** (MSVC + Windows SDK)

### Commands

```powershell
npm install
npm run tauri dev     # Development with hot-reload
npm run tauri build   # Build Windows NSIS installer
npm run check         # TypeScript & Svelte checks
cargo check --workspace --tests
```

---

## MCP Server (AI Access)

Plotway includes a lightweight, local-only `stdio` MCP server (`plotway-mcp`) so AI assistants (Claude Desktop, Cursor, Antigravity, etc.) can inspect schemas, run read-only aggregations/SQL, and export `.plotway` projects you can open directly in the desktop app.

Build:

```powershell
cargo build --release -p tabrust-mcp --bin plotway-mcp
```

Configure in your MCP client (restricting access with `--allow-dir`):

```json
{
  "mcpServers": {
    "plotway": {
      "command": "C:\\path\\to\\target\\release\\plotway-mcp.exe",
      "args": ["--allow-dir", "C:\\path\\to\\your\\data"]
    }
  }
}
```

Available tools: **6 read-only tools + 1 project writer (`create_project`)**: `list_datasets`, `load_dataset`, `inspect_schema`, `get_table_page`, `run_viz_query`, `query_db_readonly`, and `create_project`.

Notes:
- **Remote databases:** `query_db_readonly` supports local SQLite files inside `--allow-dir` by default. Connecting to remote PostgreSQL or MySQL servers via MCP requires the opt-in `--allow-remote-db` flag.
- **Data flow:** The Plotway desktop app itself does not upload datasets. When using the optional MCP server, tool outputs are sent to your configured AI client (which may be a cloud service).

---

## Project Structure

```text
.
├── crates/
│   ├── tabrust-core/        # VizSpec, schema inference, expr parser, join, Polars compiler, executor
│   ├── tabrust-connectors/  # CSV, JSON/NDJSON, Excel, Parquet, SQLite, PostgreSQL, MySQL, DB guard
│   └── tabrust-mcp/         # Local stdio MCP server (plotway-mcp) with --allow-dir sandboxing
├── src-tauri/               # Tauri v2 shell, IPC commands, sample dataset, .plotway project I/O
├── src/                     # Svelte 5 UI, pointer DnD, ECharts adapter, Dashboard builder, onboarding
└── website/                 # Static marketing & download site (deployed on Vercel)
```

---

## Privacy & Security

- **Local-first processing:** The desktop app has no telemetry, no external analytics calls, and does not upload datasets. The only network request checks GitHub Releases once on startup to notify you of new versions. If you enable the optional MCP server, tool outputs are returned to your configured AI client (which may be a cloud service).
- **No `eval`:** Calculated fields use a strict recursive-descent expression parser compiled directly to Polars expressions.
- **Read-only SQL guard & password redaction:** Database queries are restricted to `SELECT` and `WITH` statements inside read-only transactions (`ROLLBACK` after reading). Remote DB credentials are redacted and skipped by `.plotway` project saves and autosave/session restore.
- **Allowlisted updater & links:** External links and direct installer downloads are strictly limited to `https://github.com/nicolausprima/plotway/`.
- **Content Security Policy:** Configured in `src-tauri/tauri.conf.json`.

---

## License

Licensed under the **MIT License**. See [LICENSE](./LICENSE) for details.
