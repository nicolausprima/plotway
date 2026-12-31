# Anti-Slop Audit 001 Follow-Up Verification (Desktop App `src/`)

- **Date:** 2026-12-31
- **Baseline:** [audit-001-2026-12-30.md](./audit-001-2026-12-30.md)
- **Result:** PASS (all 15 items resolved and verified; 0 errors in `npm run check` and `npm run build`)

---

## Item-by-Item Status (1–15)

| # | Severity | Rule | File(s) | Status | Fix Summary |
|---|----------|------|---------|--------|-------------|
| 1 | HIGH | R-25 | `src/styles/tokens.css` | FIXED | Darkened `--text-muted` from `#71717a` to `#63636c`. Passes WCAG AA >= 4.5:1 on `#ffffff` (**5.95:1**), `#f7f7f8` (**5.55:1**), and `#f1f2f4` (**5.31:1**). |
| 2 | HIGH | R-25 | `src/styles/tokens.css` | FIXED | Darkened `--border-strong` from `#9ca3af` to `#8b929d`. Passes WCAG 1.4.11 non-text >= 3.0:1 on `#ffffff` (**3.14:1**). |
| 3 | HIGH | R-32 | `src/components/ChartCanvas.svelte`, `src/components/DashboardGrid.svelte` | FIXED | Replaced `outline: none` with `:focus-visible` (`outline: 2px solid var(--focus-ring)`) on `.viz-title-input`, `.kpi-label-input`, `.dash-title-input`, and `.text-obj`. Zero `outline: none` matches remain in `src/`. |
| 4 | HIGH | R-39 | `src/styles/base.css`, `src/components/ChartCanvas.svelte`, `src/App.svelte` | FIXED | Added `@media (prefers-reduced-motion: reduce)` reset in `base.css:168`, and wrapped infinite animations in `@media (prefers-reduced-motion: no-preference)` in `ChartCanvas.svelte:476` (`.progress-bar`) and `App.svelte:3870` (`.agent-dot.working`). |
| 5 | HIGH | R-37 | `DESIGN_SYSTEM.md`, `src/styles/tokens.css` | FIXED | Marked UI Language as English, synced `--toolbar-h` (`36px`), `--text-muted` (`#63636c`), and `--border-strong` (`#8b929d`), and updated UI copy examples in `DESIGN_SYSTEM.md` to English. |
| 6 | HIGH | R-26 / C-4 | `src/App.svelte` | FIXED | Replaced both `window.confirm(...)` calls (sample data load and AI project load) with reusable Promise-based `confirmModal` (`requestConfirm` / `settleConfirm`, `role="dialog" aria-modal="true"`, Escape to cancel, auto-focused Cancel button, `Cancel` / `Replace Workspace`). Zero `window.confirm` calls remain in `src/`. |
| 7 | HIGH | R-24 / R-38 | `src/components/GuidedTour.svelte` | FIXED | Updated copy to `"Click Data"` (line 22), `"13 chart types plus Auto"`, and `"Chart Picker (Inspector)"` (line 34). No `"+ Data"` or `"14 chart types"` remain. |
| 8 | HIGH | R-32 | `FilterModal.svelte`, `CalcFieldModal.svelte`, `DbConnectModal.svelte`, `JoinModal.svelte`, `src/App.svelte` | FIXED | Standardized modal keyboard handling: added `bind:this={dialogEl}`, `dialogEl?.focus()` on mount, and `window` Escape listener with cleanup; verified `aria-label="Close"` on all `×` buttons. Added `aria-modal="true"` to Rename Sheet and Edit Legend Labels dialogs, auto-focus on open and `aria-label="Close"` on Edit Legend Labels `×` button (`App.svelte:2733`). |
| 9 | MEDIUM | R-09 | `src/components/WelcomeScreen.svelte` | FIXED | Removed redundant capsule badges (`Instant`, `Local file`, `Workspace`) and `.action-badge` CSS. |
| 10 | MEDIUM | R-08 | `src/components/WelcomeScreen.svelte` | FIXED | Removed decorative `→` from `"Continue last session"` (`WelcomeScreen.svelte:128`). |
| 11 | MEDIUM | R-01 / R-29 | `WelcomeScreen.svelte`, `GuidedTour.svelte`, `McpSetupModal.svelte`, `ChartCanvas.svelte`, `App.svelte` | FIXED | Replaced hardcoded UI hex colors in CSS rules with `tokens.css` variables (and `color-mix()` for subtle status borders/backgrounds); aligned WelcomeScreen/GuidedTour primary actions with graphite tokens. Data chart palettes, swatch arrays, canvas background presets, and inline SVG fills preserved. |
| 12 | MEDIUM | R-19 | `src/App.svelte` | FIXED | Wrapped `.agent-dot.working` pulsing animation in `@media (prefers-reduced-motion: no-preference)` (`App.svelte:3870`). |
| 13 | LOW | R-16 / Copy | `src/components/WelcomeScreen.svelte` | FIXED | Tightened subtitle to `"Local visual analytics. Open a data file or try the sample retail workbook."` (line 75) and cleaned up Open Data File description. |
| 14 | LOW | Copy / UX | `DataPane.svelte`, `WelcomeScreen.svelte`, `App.svelte` | FIXED | Renamed dataset close button to `Remove` with `title="Remove dataset from workspace"` (`DataPane.svelte:78-81`); renamed recent-file badges `"PW"` / `"DATA"` to `"Project"` / `"Data"` (`WelcomeScreen.svelte:106`); clarified toolbar tooltips `"Create calculated field (fx)"` (`App.svelte:1867`) and `"AI assistant MCP server setup"` (`App.svelte:2010`). |
| 15 | LOW | Copy | `McpSetupModal.svelte`, `App.svelte` | FIXED | Changed `"Copied!"` to `"Copied"` (`McpSetupModal.svelte:134`), updated `"Dev build note:"` to `"Source build note:"` (`McpSetupModal.svelte:111`), and kept button/menu ellipses consistent with ASCII `...`. |

---

## Verification Output

### 1. Type-check & Production Build
- `npm run check` (`svelte-check --tsconfig ./tsconfig.json`): **exit 0** (`0 errors, 4 warnings in 4 files`)
  - Note: The 4 warnings are `a11y_click_events_have_key_events` on the inner `<div role="dialog" onclick={(e) => e.stopPropagation()}>` in `FilterModal.svelte:133`, `CalcFieldModal.svelte:51`, `DbConnectModal.svelte:79`, and `JoinModal.svelte:107` (same pattern used by other modals; Escape is handled via `window` keydown listener).
- `npm run build` (`vite build`): **exit 0** (`built in 28.78s`)
  - `dist/index.html` 0.39 kB (gzip 0.26 kB)
  - `dist/assets/index-COVFoaoK.css` 64.44 kB (gzip 9.87 kB)
  - `dist/assets/index-BLuJloz4.js` 1,376.32 kB (gzip 458.53 kB)

### 2. Contrast Checks (`contrast-check.py`)
```text
tokens.css: --text-muted=#63636c  --border-strong=#8b929d  --toolbar-h=36px
--text-muted (#63636c) on #ffffff: ratio 5.95:1  -> normal text (4.5:1): PASS
--text-muted (#63636c) on #f7f7f8: ratio 5.55:1  -> normal text (4.5:1): PASS
--text-muted (#63636c) on #f1f2f4: ratio 5.31:1  -> normal text (4.5:1): PASS
--border-strong (#8b929d) on #ffffff: ratio 3.14:1 -> non-text (3.0:1): PASS
```

### 3. Source Assertions (`src/`)
- `window.confirm` in `src/`: **0 matches**
- `outline: none` in `src/`: **0 matches**
- `prefers-reduced-motion`:
  - `src/styles/base.css:168`: `@media (prefers-reduced-motion: reduce)`
  - `src/components/ChartCanvas.svelte:476`: `@media (prefers-reduced-motion: no-preference)`
  - `src/App.svelte:3870`: `@media (prefers-reduced-motion: no-preference)`
- `GuidedTour.svelte`: `"Click Data"` (line 22), `"13 chart types plus Auto"` / `"Chart Picker (Inspector)"` (line 34); **0** matches for `"+ Data"` or `"14 chart types"`
- `WelcomeScreen.svelte`: `"Continue last session"` (no `→`); **0** matches for `"Instant"`, `"Local file"`, `"Workspace"` badges; recent badges use `"Project"` / `"Data"`
- `McpSetupModal.svelte`: `"Copied"` (no `"!"`) at line 134; `"Source build note:"` at line 111
- `DataPane.svelte`: `"Remove"` button with `title="Remove dataset from workspace"` (lines 78–81)
- `App.svelte`: Edit Legend Labels close button has `aria-label="Close"` (line 2733)
- `FilterModal.svelte`, `CalcFieldModal.svelte`, `DbConnectModal.svelte`, `JoinModal.svelte`: all have `bind:this={dialogEl}`, `dialogEl?.focus()` in `onMount`, `window` `Escape` handler, and `aria-label="Close"` on `×` buttons.

---

## Round 2 Follow-Up Fixes & Verification

- **Result:** PASS (**0 errors, 0 warnings** in `npm run check`; `npm run build` exit 0)

| Item | File(s) | Status | Fix Summary |
|------|---------|--------|-------------|
| TextStylePopover keyboard & focus | `src/components/TextStylePopover.svelte:17-22,72-75` | FIXED | Added `bind:this={dialogEl}`, `dialogEl?.focus()` in `onMount`, and `window` `keydown` `Escape` listener with cleanup. |
| TextStylePopover toggle a11y | `src/components/TextStylePopover.svelte:165,176` | FIXED | Added `aria-pressed` and `aria-label` (`"Bold"`, `"Italic"`) to formatting toggle buttons. |
| TextStylePopover tokens | `src/components/TextStylePopover.svelte:368-375` | FIXED | Replaced `#eff6ff`, `#1d4ed8`, and `#2563eb` with `--status-info-bg`, `--status-info`, and `--pill-dim-icon`. Swatch palette left intact. |
| TextStylePopover viewport clamp | `src/components/TextStylePopover.svelte:52` | FIXED | Updated `safeY` clamp to reserve space for open `.dd-menu` near the bottom edge. |
| TextStylePopover label sync | `src/components/TextStylePopover.svelte:75` | FIXED | Aligned dialog `aria-label` to `"Text Style"` to match visible title. |
| CsvImportModal `.err-box` border | `src/components/modals/CsvImportModal.svelte:490` | FIXED | Replaced `#fecaca` border with `color-mix(in srgb, var(--status-danger) 30%, transparent)`. |
| CsvImportModal tab keyboard nav | `src/components/modals/CsvImportModal.svelte:98-99` | FIXED | Added `ArrowLeft` / `ArrowRight` / `Home` / `End` keyboard navigation for `.file-strip` `role="tab"` buttons. |
| CsvImportModal preview header | `src/components/modals/CsvImportModal.svelte:208` | FIXED | Shows `"Preview (first 8 rows)"` when `preview && preview.rows.length > 8`. |
| 4 modal Svelte a11y warnings | `FilterModal.svelte:132`, `CalcFieldModal.svelte:50`, `DbConnectModal.svelte:78`, `JoinModal.svelte:106` | FIXED | Moved backdrop close guard to `e.target === e.currentTarget && onClose()` on `.modal-backdrop` and removed `onclick={(e) => e.stopPropagation()}` on `<div role="dialog">`. All 4 warnings cleared. |
| DataTable empty state & truncation | `src/components/DataTable.svelte:37,48` | FIXED | Added explicit `"No rows to display."` row when `page.rows.length === 0` and `title={cellText}` on truncated cells. |
| DataTable & PivotTable en-dashes | `src/components/DataTable.svelte:62`, `src/components/PivotTable.svelte:145-146,243,250,263,270` | FIXED | Replaced ASCII hyphen `"-"` with en-dash `"–"` for row range (`0–0`) and null/non-additive cells. |

### Round 2 Verification Output
- `npm run check` (`svelte-check --tsconfig ./tsconfig.json`): **exit 0** (`svelte-check found 0 errors and 0 warnings`)
- `npm run build` (`vite build`): **exit 0** (`built in 26.09s`)
  - `dist/index.html` 0.39 kB (gzip 0.26 kB)
  - `dist/assets/index-DGTyHeem.css` 64.78 kB (gzip 9.90 kB)
  - `dist/assets/index-5b8I6jJU.js` 1,377.43 kB (gzip 458.97 kB)
