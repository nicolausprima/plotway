<script lang="ts">
  import * as echarts from "echarts";
  import { onDestroy } from "svelte";
  import type { DateGranularity, TablePage, TextStyle, VizResult, VizSpec } from "../lib/types";
  import { buildEChartsOption } from "../lib/charts/adapter";
  import {
    renderKpiToPngDataUrl,
    renderKpiToSvgDataUrl,
    renderPivotToPngDataUrl,
    renderPivotToSvgDataUrl,
    renderTableToPngDataUrl,
    renderTableToSvgDataUrl,
    viewDataToCsv,
  } from "../lib/charts/view-export";
  import { formatCell, shelfOutputName } from "../lib/utils/format";
  import DataTable from "./DataTable.svelte";
  import PivotTable from "./PivotTable.svelte";
  import TextStylePopover from "./TextStylePopover.svelte";

  interface Props {
    title?: string;
    editableTitle?: boolean;
    onTitleChange?: (next: string) => void;
    onTitleStyleChange?: (next: TextStyle) => void;
    onMetricLabelChange?: (colName: string, label: string) => void;
    spec: VizSpec;
    result: VizResult | null;
    tablePage: TablePage | null;
    loading: boolean;
    error: { message: string; detail?: string } | null;
    onCancelQuery: () => void;
    onTablePageChange: (offset: number) => void;
    onPointClick?: (field: string, value: string, datePart?: DateGranularity) => void;
    crossFilter?: { field: string; value: string; date_part?: DateGranularity } | null;
    onClearCrossFilter?: () => void;
    drillTrail?: Array<{ field: string; value: string; date_part?: DateGranularity }>;
    onDrillUp?: (depth: number) => void;
  }

  let {
    title = "",
    editableTitle = false,
    onTitleChange,
    onTitleStyleChange,
    onMetricLabelChange,
    spec,
    result,
    tablePage,
    loading,
    error,
    onCancelQuery,
    onTablePageChange,
    onPointClick,
    crossFilter = null,
    onClearCrossFilter,
    drillTrail = [],
    onDrillUp,
  }: Props = $props();
  let titleStyleMenu = $state<{ x: number; y: number } | null>(null);

  const HEX_COLOR_RE = /^#(?:[0-9a-f]{3}|[0-9a-f]{4}|[0-9a-f]{6}|[0-9a-f]{8})$/i;

  function sanitizeHexColor(raw?: string): string | null {
    if (!raw) return null;
    const trimmed = raw.trim();
    if (trimmed === "transparent") return "transparent";
    return HEX_COLOR_RE.test(trimmed) ? trimmed : null;
  }

  function sanitizeAlign(raw?: string): "left" | "center" | "right" {
    return raw === "center" || raw === "right" ? raw : "left";
  }

  function sanitizeFontSize(raw: number | undefined, fallback: number): number {
    if (typeof raw !== "number" || !Number.isFinite(raw)) return fallback;
    return Math.max(8, Math.min(96, raw));
  }

  const titleCss = $derived.by(() => {
    const s = spec.options?.title_style;
    const family =
      s?.font_family === "serif"
        ? "Georgia, 'Times New Roman', serif"
        : s?.font_family === "mono"
          ? "var(--font-mono)"
          : "var(--font-sans)";
    const size = sanitizeFontSize(s?.font_size, 14);
    const weight = (s?.bold ?? true) ? 600 : 400;
    const italic = s?.italic ? "italic" : "normal";
    const color = sanitizeHexColor(s?.color) ?? "var(--text-primary)";
    const align = sanitizeAlign(s?.align);
    return `font-family:${family};font-size:${size}px;font-weight:${weight};font-style:${italic};color:${color};text-align:${align};`;
  });
  let chartEl = $state<HTMLDivElement | null>(null);
  let chart: echarts.ECharts | null = null;
  let resizeObserver: ResizeObserver | null = null;
  let lastRowsRef: unknown = null;
  let lastChartKind: string | null = null;
  let showDetail = $state(false);

  const isTable = $derived(result?.effective_chart === "table" || (spec.chart_type === "table" && !!tablePage));
  const isPivot = $derived(spec.chart_type === "pivot" || result?.effective_chart === "pivot");
  const isKpi = $derived(result?.effective_chart === "kpi");
  const frameBg = $derived(sanitizeHexColor(spec.options?.background_color) ?? "");

  function metricDisplayName(colName: string): string {
    return spec.options?.metric_labels?.[colName]?.trim() || colName;
  }

  function computeKpiDelta(colIdx: number): { text: string; positive: boolean; title?: string } | null {
    if (!spec.options?.show_kpi_delta || !result) return null;
    const rawCurrent = result.rows[0]?.[colIdx];
    const current = typeof rawCurrent === "number" ? rawCurrent : Number(rawCurrent);
    if (!Number.isFinite(current)) return null;

    if (typeof spec.options.target_value === "number" && spec.options.target_value !== 0) {
      const target = spec.options.target_value;
      const pct = ((current - target) / Math.abs(target)) * 100;
      const sign = pct >= 0 ? "+" : "";
      return { text: `${sign}${pct.toFixed(1)}% vs target`, positive: pct >= 0 };
    }

    if (result.rows.length >= 2) {
      const rawPrev = result.rows[1]?.[colIdx];
      const prev = typeof rawPrev === "number" ? rawPrev : Number(rawPrev);
      if (Number.isFinite(prev) && prev !== 0) {
        const pct = ((current - prev) / Math.abs(prev)) * 100;
        const sign = pct >= 0 ? "+" : "";
        const isSorted = (spec.sort?.length ?? 0) > 0;
        return {
          text: isSorted
            ? `${sign}${pct.toFixed(1)}% vs prev (row 2)`
            : `${sign}${pct.toFixed(1)}% vs row 2 (unsorted)`,
          positive: pct >= 0,
          title: "Compares row 1 vs row 2 in current sort order",
        };
      }
    }
    return null;
  }

  function resolveShelfItem(colName: string, currentSpec: VizSpec) {
    const candidates = [
      ...currentSpec.columns,
      ...currentSpec.rows,
      ...(currentSpec.marks.color ? [currentSpec.marks.color] : []),
    ];
    return (
      candidates.find((item) => shelfOutputName(item, true) === colName) ??
      candidates.find((item) => shelfOutputName(item, false) === colName) ??
      candidates.find((item) => item.field === colName) ??
      null
    );
  }

  function formatDrillLabel(step: { field: string; value: string; date_part?: DateGranularity }): string {
    return step.date_part ? `${step.date_part.toUpperCase()}(${step.field})` : step.field;
  }

  export function exportChartUrl(type: "png" | "svg"): string | null {
    if (isPivot && result) {
      return type === "png"
        ? renderPivotToPngDataUrl(result, spec, title)
        : renderPivotToSvgDataUrl(result, spec, title);
    }
    if (isTable && tablePage) {
      return type === "png"
        ? renderTableToPngDataUrl(tablePage, title)
        : renderTableToSvgDataUrl(tablePage, title);
    }
    if (isKpi && result) {
      return type === "png"
        ? renderKpiToPngDataUrl(result, spec, title)
        : renderKpiToSvgDataUrl(result, spec, title);
    }
    if (!chart) return null;
    if (type === "svg") {
      const width = Math.max(100, chart.getWidth() || chartEl?.clientWidth || 800);
      const height = Math.max(100, chart.getHeight() || chartEl?.clientHeight || 500);
      const tmpEl = document.createElement("div");
      tmpEl.style.position = "fixed";
      tmpEl.style.left = "-9999px";
      tmpEl.style.top = "-9999px";
      tmpEl.style.width = `${width}px`;
      tmpEl.style.height = `${height}px`;
      tmpEl.style.pointerEvents = "none";
      tmpEl.style.visibility = "hidden";
      document.body.appendChild(tmpEl);
      let tmpChart: echarts.ECharts | null = null;
      try {
        tmpChart = echarts.init(tmpEl, undefined, { renderer: "svg", width, height });
        const opt = result
          ? { ...buildEChartsOption(result, spec, crossFilter), animation: false }
          : { ...(chart.getOption() as echarts.EChartsOption), animation: false };
        tmpChart.setOption(opt, { notMerge: true });
        return tmpChart.getDataURL({
          type: "svg",
          backgroundColor: "#ffffff",
        });
      } catch {
        return null;
      } finally {
        tmpChart?.dispose();
        tmpEl.remove();
      }
    }
    return chart.getDataURL({
      type,
      pixelRatio: 2,
      backgroundColor: "#ffffff",
    });
  }

  export function exportViewCsv(): string | null {
    if (isTable && tablePage) {
      return viewDataToCsv({ mode: "table", page: tablePage });
    }
    if (result) {
      return viewDataToCsv({ mode: "result", result });
    }
    return null;
  }

  $effect(() => {
    if (!chartEl || !result || isTable || isKpi || isPivot) {
      if (chart) {
        chart.dispose();
        chart = null;
      }
      if (resizeObserver) {
        resizeObserver.disconnect();
        resizeObserver = null;
      }
      return;
    }

    if (!chart) {
      chart = echarts.init(chartEl, undefined, { renderer: "canvas" });
      resizeObserver = new ResizeObserver(() => chart?.resize());
      resizeObserver.observe(chartEl);
      chart.on("click", (params) => {
        if (!onPointClick || !result) return;
        const dimCol = result.columns.find((c) => c.role === "dimension");
        const val = params.name;
        if (dimCol && val !== undefined && val !== null && val !== "") {
          const item = resolveShelfItem(dimCol.name, spec);
          onPointClick(item ? item.field : dimCol.name, String(val), item?.date_part);
        }
      });
      chart.getZr().on("click", (params) => {
        if (!params.target && onClearCrossFilter) {
          onClearCrossFilter();
        }
      });
    }

    const opt = buildEChartsOption(result, spec, crossFilter);
    const sameDataAndKind =
      lastRowsRef === result.rows && lastChartKind === result.effective_chart;
    chart.setOption(
      sameDataAndKind ? { ...opt, animation: false } : opt,
      { notMerge: true }
    );
    lastRowsRef = result.rows;
    lastChartKind = result.effective_chart;
  });

  onDestroy(() => {
    resizeObserver?.disconnect();
    chart?.dispose();
  });
</script>

<section
  class="canvas-frame"
  aria-label="Visualization Canvas"
  style={frameBg ? `background:${frameBg};` : ""}
>
  {#if title && (result || tablePage || editableTitle)}
    <div class="viz-title-bar">
      {#if editableTitle && onTitleChange}
        <input
          class="viz-title-input"
          type="text"
          spellcheck="false"
          style={titleCss}
          value={title}
          aria-label="Chart title"
          placeholder="Enter chart title..."
          title="Right-click to style title"
          oninput={(e) => onTitleChange((e.currentTarget as HTMLInputElement).value)}
          oncontextmenu={(e) => {
            e.preventDefault();
            e.stopPropagation();
            titleStyleMenu = { x: e.clientX, y: e.clientY };
          }}
        />
      {:else}
        <h3 class="viz-title-text" style={titleCss}>{title}</h3>
      {/if}
    </div>
  {/if}

  <div class="canvas-body">
  {#if drillTrail.length > 0 && onDrillUp}
    <div class="drill-bar" aria-label="Drill-down path">
      <button type="button" class="drill-crumb" onclick={() => onDrillUp(0)}>All</button>
      {#each drillTrail as step, i (`${step.field}-${step.date_part ?? ""}-${step.value}-${i}`)}
        <span class="drill-sep">/</span>
        <button type="button" class="drill-crumb" onclick={() => onDrillUp(i + 1)}>
          {formatDrillLabel(step)}: <strong>{step.value}</strong>
        </button>
      {/each}
    </div>
  {/if}
  {#if loading}
    <div class="progress-bar"></div>
    <div class="loading-badge">
      <span>Computing...</span>
      <button class="cancel-link" type="button" onclick={onCancelQuery}>Cancel</button>
    </div>
  {/if}

  {#if error}
    <div class="error-banner" role="alert">
      <div class="error-title">{error.message}</div>
      {#if error.detail}
        <button class="detail-toggle" type="button" onclick={() => (showDetail = !showDetail)}>
          {showDetail ? "Hide technical details" : "Technical details"}
        </button>
        {#if showDetail}
          <pre class="error-detail mono">{error.detail}</pre>
        {/if}
      {/if}
    </div>
  {/if}

  {#if isPivot && result}
    <PivotTable {result} {spec} numberFormat={spec.options?.number_format} decimals={spec.options?.decimals} />
  {:else if tablePage && (spec.chart_type === "table" || result?.effective_chart === "table")}
    <DataTable page={tablePage} {loading} onPageChange={onTablePageChange} numberFormat={spec.options?.number_format} decimals={spec.options?.decimals} />
  {:else if isKpi && result}
    {@const singleKpi = result.columns.length === 1}
    <div class="kpi-wrap">
      {#each result.columns as col, i (col.name)}
        <div class="kpi-card" class:single={singleKpi}>
          {#if !singleKpi}
            {#if onMetricLabelChange}
              <input
                class="kpi-label-input"
                type="text"
                spellcheck="false"
                value={metricDisplayName(col.name)}
                title="Click to rename KPI label"
                aria-label="KPI label"
                oninput={(e) => onMetricLabelChange(col.name, (e.currentTarget as HTMLInputElement).value)}
              />
            {:else}
              <div class="kpi-label">{metricDisplayName(col.name)}</div>
            {/if}
          {/if}
          <div class="kpi-value tabular-nums" class:single={singleKpi}>
            {result.rows[0] ? formatCell(result.rows[0][i], spec.options?.number_format, spec.options?.decimals) : "-"}
          </div>
          {#if computeKpiDelta(i)}
            {@const delta = computeKpiDelta(i)!}
            <div
              class="kpi-delta"
              class:pos={delta.positive}
              class:neg={!delta.positive}
              title={delta.title}
            >
              {delta.text}
            </div>
          {/if}
        </div>
      {/each}
    </div>
    {#if result.rows.length > 1}
      <div class="kpi-note">Showing first row ({result.rows.length} rows)</div>
    {/if}
  {:else if result && !isTable && !isKpi && !isPivot}
    <div class="chart-wrap">
      <div class="echarts-host" bind:this={chartEl}></div>
    </div>
  {:else if !error && !loading}
    <div class="empty-canvas">
      <div class="empty-icon" aria-hidden="true">
        <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
          <path d="M4 19h16" stroke-linecap="round" />
          <rect x="6" y="11" width="3" height="8" rx="0.5" />
          <rect x="11" y="7" width="3" height="12" rx="0.5" />
          <rect x="16" y="13" width="3" height="6" rx="0.5" />
        </svg>
      </div>
      <p class="empty-title">Drag fields to Columns and Rows to create a chart</p>
      <p class="empty-subtitle">
        Or double-click any field in the Data Pane to add it automatically.
      </p>
    </div>
  {/if}
  </div>
</section>

{#if titleStyleMenu && onTitleStyleChange}
  <TextStylePopover
    x={titleStyleMenu.x}
    y={titleStyleMenu.y}
    style={spec.options?.title_style ?? { font_size: 14, bold: true }}
    onChange={(next) => onTitleStyleChange(next)}
    onClose={() => (titleStyleMenu = null)}
  />
{/if}

<style>
  .canvas-frame {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    justify-content: flex-start;
    flex: 1;
    min-width: 0;
    min-height: 0;
    padding: 12px 16px 14px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    overflow: hidden;
  }

  .canvas-body {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    flex: 1;
    width: 100%;
    min-width: 0;
    min-height: 0;
  }

  .viz-title-bar {
    width: 100%;
    padding-bottom: 6px;
    margin-bottom: 4px;
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .viz-title-input {
    width: 100%;
    padding: 2px 4px;
    border: 1px solid transparent;
    border-radius: var(--radius-xs);
    background: transparent;
    font-family: inherit;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .viz-title-input:hover {
    background: var(--bg-surface-subtle);
  }

  .viz-title-input:focus {
    border-color: var(--border-default);
    background: var(--bg-surface);
  }

  .viz-title-input:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 1px;
  }

  .viz-title-text {
    margin: 0;
    padding: 2px 4px;
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .progress-bar {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 2px;
    background: var(--accent);
  }

  @media (prefers-reduced-motion: no-preference) {
    .progress-bar {
      animation: pulse 1.1s ease-in-out infinite;
    }
  }

  @keyframes pulse {
    0%, 100% { opacity: 0.3; }
    50% { opacity: 1; }
  }

  .loading-badge {
    position: absolute;
    top: 10px;
    right: 12px;
    z-index: 10;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 3px 9px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    font-size: 11px;
    color: var(--text-secondary);
    box-shadow: var(--shadow-floating);
  }

  .cancel-link {
    padding: 0;
    border: none;
    background: transparent;
    font-size: 11px;
    font-weight: 600;
    color: var(--status-danger);
    cursor: pointer;
  }

  .error-banner {
    width: 100%;
    max-width: 560px;
    padding: 10px 12px;
    margin-bottom: 10px;
    border-radius: var(--radius-sm);
    border: 1px solid color-mix(in srgb, var(--status-danger) 30%, var(--bg-surface));
    background: var(--status-danger-bg);
    color: var(--status-danger);
    font-size: 12px;
  }

  .error-title {
    font-weight: 500;
  }

  .detail-toggle {
    margin-top: 4px;
    padding: 0;
    border: none;
    background: transparent;
    font-size: 11px;
    color: var(--status-danger);
    text-decoration: underline;
    cursor: pointer;
  }

  .error-detail {
    margin: 6px 0 0;
    padding: 8px;
    border-radius: var(--radius-xs);
    background: var(--bg-surface);
    border: 1px solid color-mix(in srgb, var(--status-danger) 30%, var(--bg-surface));
    font-size: 11px;
    white-space: pre-wrap;
    color: var(--text-primary);
    max-height: 160px;
    overflow: auto;
  }

  .chart-wrap {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    min-height: 0;
  }

  .echarts-host {
    flex: 1;
    width: 100%;
    min-height: 220px;
  }

  .kpi-wrap {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 16px;
  }

  .kpi-card {
    min-width: 180px;
    padding: 18px 24px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    text-align: center;
  }

  .kpi-card.single {
    border: none;
    background: transparent;
    padding: 8px 16px;
  }

  .kpi-label {
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-secondary);
    margin-bottom: 6px;
  }

  .kpi-label-input {
    width: 100%;
    padding: 1px 4px;
    margin-bottom: 5px;
    border: 1px solid transparent;
    border-radius: var(--radius-xs);
    background: transparent;
    font-family: inherit;
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-secondary);
    text-align: center;
  }

  .kpi-label-input:hover {
    background: var(--bg-surface-subtle);
  }

  .kpi-label-input:focus {
    border-color: var(--border-default);
    background: var(--bg-surface);
  }

  .kpi-label-input:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 1px;
  }

  .kpi-value {
    font-size: 28px;
    font-weight: 600;
    line-height: 1.15;
    color: var(--text-primary);
  }

  .kpi-value.single {
    font-size: clamp(36px, 5vw, 56px);
    font-weight: 700;
    letter-spacing: -0.02em;
  }

  .kpi-delta {
    display: inline-block;
    margin-top: 8px;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
  }

  .kpi-delta.pos {
    background: var(--pill-meas-bg);
    color: var(--status-success);
  }

  .kpi-delta.neg {
    background: var(--status-danger-bg);
    color: var(--status-danger);
  }

  .kpi-note {
    margin-top: 8px;
    font-size: 11px;
    color: var(--text-muted);
    text-align: center;
  }

  .drill-bar {
    display: flex;
    align-items: center;
    gap: 5px;
    width: 100%;
    padding: 4px 6px 6px;
    flex-shrink: 0;
    flex-wrap: wrap;
  }

  .drill-crumb {
    padding: 2px 7px;
    border-radius: 999px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface-subtle);
    font-size: 11px;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .drill-crumb:hover {
    border-color: var(--accent);
    color: var(--text-primary);
  }

  .drill-sep {
    font-size: 11px;
    color: var(--text-muted);
  }

  .empty-canvas {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    max-width: 340px;
  }

  .empty-icon {
    color: var(--text-muted);
    margin-bottom: 10px;
  }

  .empty-title {
    margin: 0 0 4px;
    font-size: 13px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .empty-subtitle {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
  }
</style>
