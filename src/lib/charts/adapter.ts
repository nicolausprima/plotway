import * as echarts from "echarts";
import type { EChartsOption, SeriesOption } from "echarts";
import type { DateGranularity, VizResult, VizSpec } from "../types";
import { formatValueWithOptions, shelfOutputName } from "../utils/format";
import { ID_GEO_JSON, ID_REGION_COORDS } from "./geo-id";

let idMapRegistered = false;
function ensureIdMap() {
  if (!idMapRegistered) {
    echarts.registerMap("indonesia_schematic", ID_GEO_JSON as never);
    idMapRegistered = true;
  }
}

/** Exact categorical palette from DESIGN_SYSTEM.md §2.3 */
export const CHART_PALETTE = [
  "#2563EB",
  "#0F766E",
  "#D97706",
  "#DC2626",
  "#7C3AED",
  "#0891B2",
  "#65A30D",
  "#DB2777",
  "#EA580C",
  "#52525B",
];

export interface ColorPalettePreset {
  id: string;
  label: string;
  colors: string[];
}

export const COLOR_PALETTES: ColorPalettePreset[] = [
  {
    id: "default",
    label: "Default",
    colors: CHART_PALETTE,
  },
  {
    id: "ocean",
    label: "Ocean",
    colors: ["#0369A1", "#0284C7", "#0891B2", "#0D9488", "#14B8A6", "#38BDF8", "#1E40AF", "#6366F1"],
  },
  {
    id: "warm",
    label: "Warm",
    colors: ["#C2410C", "#EA580C", "#D97706", "#CA8A04", "#DC2626", "#E11D48", "#B45309", "#F59E0B"],
  },
  {
    id: "forest",
    label: "Forest",
    colors: ["#166534", "#15803D", "#0F766E", "#4D7C0F", "#65A30D", "#059669", "#10B981", "#3F6212"],
  },
  {
    id: "mono",
    label: "Mono",
    colors: ["#18181B", "#3F3F46", "#52525B", "#71717A", "#A1A1AA", "#27272A", "#D4D4D8", "#09090B"],
  },
  {
    id: "vibrant",
    label: "Vibrant",
    colors: ["#2563EB", "#DB2777", "#16A34A", "#EA580C", "#7C3AED", "#0891B2", "#CA8A04", "#DC2626"],
  },
];

export function resolvePalette(id?: string): string[] {
  const found = COLOR_PALETTES.find((p) => p.id === id);
  return found ? found.colors : CHART_PALETTE;
}

const GRID_COLOR = "#F1F2F4";
const AXIS_COLOR = "#D1D5DB";
const LABEL_COLOR = "#52525B";

function buildLegendConfig(show: boolean, position: string) {
  if (!show) return { show: false };
  const baseText = { color: LABEL_COLOR, fontSize: 11 };
  if (position === "bottom") {
    return { show: true, bottom: 4, left: "center", orient: "horizontal" as const, textStyle: baseText };
  }
  if (position === "left") {
    return { show: true, left: 4, top: "middle", orient: "vertical" as const, textStyle: baseText };
  }
  if (position === "right") {
    return { show: true, right: 4, top: "middle", orient: "vertical" as const, textStyle: baseText };
  }
  return { show: true, top: 2, left: "center", orient: "horizontal" as const, textStyle: baseText };
}

function buildGridConfig(showLegend: boolean, legendPos: string, isHeatmap = false) {
  const top = isHeatmap ? 20 : showLegend && legendPos === "top" ? 36 : 22;
  const bottom = isHeatmap ? 52 : showLegend && legendPos === "bottom" ? 44 : 28;
  const left = isHeatmap ? 68 : showLegend && legendPos === "left" ? 110 : 48;
  const right = showLegend && legendPos === "right" ? 110 : isHeatmap ? 24 : 20;
  return { top, right, bottom, left, containLabel: true };
}

function colIndex(result: VizResult, name?: string): number {
  if (!name) return -1;
  return result.columns.findIndex((c) => c.name === name);
}

function toNumber(v: unknown): number {
  if (typeof v === "number" && Number.isFinite(v)) return v;
  const n = Number(v);
  return Number.isFinite(n) ? n : 0;
}

function crossFilterMatchesCol(
  cf: { field: string; value: string; date_part?: DateGranularity } | null | undefined,
  colName: string | undefined,
  spec: VizSpec
): boolean {
  if (!cf || !colName) return false;
  if (colName === cf.field && !cf.date_part) return true;
  const cfOutName = cf.date_part
    ? shelfOutputName({ field: cf.field, role: "dimension", date_part: cf.date_part }, true)
    : cf.field;
  if (colName === cfOutName) return true;
  const candidates = [
    ...spec.columns,
    ...spec.rows,
    ...(spec.marks.color ? [spec.marks.color] : []),
  ];
  const matched =
    candidates.find((item) => shelfOutputName(item, true) === colName) ??
    candidates.find((item) => shelfOutputName(item, false) === colName);
  return (
    !!matched &&
    matched.field === cf.field &&
    (matched.date_part ?? undefined) === (cf.date_part ?? undefined)
  );
}

export function buildEChartsOption(
  result: VizResult,
  spec: VizSpec,
  crossFilter?: { field: string; value: string; date_part?: DateGranularity } | null
): EChartsOption {
  const chart = result.effective_chart;
  const hasPercentOfTotal = [
    ...spec.columns,
    ...spec.rows,
    ...(spec.marks.color ? [spec.marks.color] : []),
    ...(spec.marks.size ? [spec.marks.size] : []),
    ...(spec.marks.label ? [spec.marks.label] : []),
    ...(spec.marks.tooltip ?? []),
  ].some((item) => item.role === "measure" && item.table_calc === "percent_of_total");
  const rawFmtKind = spec.options?.number_format;
  const numFmtKind =
    hasPercentOfTotal &&
    (!rawFmtKind || rawFmtKind === "default" || (rawFmtKind as string) === "auto")
      ? "percent"
      : (rawFmtKind ?? "default");
  const numDecimals = spec.options?.decimals;
  const showLegendOpt = spec.options?.show_legend;
  const legendPos = spec.options?.legend_position ?? "top";
  const showGridlines = spec.options?.show_gridlines ?? true;
  const showAxisLines = spec.options?.show_axis_lines ?? true;
  const palette = resolvePalette(spec.options?.color_palette);

  const fmtAxis = (v: number) =>
    formatValueWithOptions(v, numFmtKind === "default" ? "compact" : numFmtKind, numDecimals);
  const fmtTooltipValue = (v: unknown) => {
    if (typeof v === "number") return formatValueWithOptions(v, numFmtKind, numDecimals);
    const n = Number(v);
    return Number.isFinite(n) ? formatValueWithOptions(n, numFmtKind, numDecimals) : String(v ?? "-");
  };
  const labelFor = (colName: string) =>
    spec.options?.metric_labels?.[colName]?.trim() || colName;
  const dimCols = result.columns
    .map((c, i) => ({ c, i }))
    .filter((x) => x.c.role === "dimension");
  const measCols = result.columns
    .map((c, i) => ({ c, i }))
    .filter((x) => x.c.role === "measure");
  const cfMatchesDim = crossFilterMatchesCol(crossFilter, dimCols[0]?.c.name, spec);

  const base: EChartsOption = {
    backgroundColor: "transparent",
    color: palette,
    animationDuration: 220,
    textStyle: {
      fontFamily: '"Inter", "Segoe UI", system-ui, sans-serif',
      color: LABEL_COLOR,
      fontSize: 12,
    },
    tooltip: {
      trigger: chart === "scatter" ? "item" : "axis",
      backgroundColor: "#FFFFFF",
      borderColor: "#E5E7EB",
      borderWidth: 1,
      textStyle: { color: "#18181B", fontSize: 12 },
      extraCssText: "box-shadow: 0 4px 16px rgba(24,24,27,0.10); border-radius: 6px;",
      valueFormatter: fmtTooltipValue,
    },
    grid: buildGridConfig(showLegendOpt ?? false, legendPos),
  };

  if (chart === "map") {
    ensureIdMap();
    const dimIdx = dimCols[0]?.i ?? 0;
    const measIdx = measCols[0]?.i ?? 1;
    let maxV = 1;
    const points = result.rows
      .map((r) => {
        const label = String(r[dimIdx] ?? "");
        const coord = ID_REGION_COORDS[label.trim().toLowerCase()];
        const val = toNumber(r[measIdx]);
        if (val > maxV) maxV = val;
        if (!coord) return null;
        return { name: label, value: [coord[0], coord[1], val] };
      })
      .filter((x): x is { name: string; value: number[] } => x !== null);

    return {
      ...base,
      tooltip: {
        trigger: "item",
        backgroundColor: "#FFFFFF",
        borderColor: "#E5E7EB",
        borderWidth: 1,
        textStyle: { color: "#18181B", fontSize: 12 },
        formatter: (p: unknown) => {
          const item = p as { name?: string; value?: number[] };
          const v = Array.isArray(item.value) ? item.value[2] ?? 0 : 0;
          return `${item.name ?? ""}: <b>${fmtAxis(v)}</b>`;
        },
      },
      geo: {
        map: "indonesia_schematic",
        roam: true,
        itemStyle: {
          areaColor: "#F1F2F4",
          borderColor: "#D1D5DB",
          borderWidth: 1,
        },
        emphasis: {
          itemStyle: { areaColor: "#DBEAFE" },
          label: { show: false },
        },
      },
      series: [
        {
          name: result.columns[measIdx]?.name ?? "Value",
          type: "scatter",
          coordinateSystem: "geo",
          symbolSize: (val: number[]) => 10 + Math.round(((val[2] ?? 0) / maxV) * 24),
          itemStyle: { color: "#2563EB", opacity: 0.86 },
          label: { show: true, position: "right", formatter: "{b}", fontSize: 10, color: "#18181B" },
          data: points,
        },
      ],
    };
  }

  if (chart === "pie" || chart === "donut") {
    const dimIdx = dimCols[0]?.i ?? 0;
    const measIdx = measCols[0]?.i ?? 1;
    const pieLegendShow = showLegendOpt ?? true;
    const pieLegendPos = spec.options?.legend_position ?? "bottom";
    const data = result.rows.map((r) => {
      const name = String(r[dimIdx] ?? "-");
      const dimmed = cfMatchesDim && name !== crossFilter!.value;
      return {
        name,
        value: toNumber(r[measIdx]),
        ...(dimmed ? { itemStyle: { opacity: 0.3 } } : {}),
      };
    });
    return {
      ...base,
      tooltip: {
        trigger: "item",
        backgroundColor: "#FFFFFF",
        borderColor: "#E5E7EB",
        borderWidth: 1,
        textStyle: { color: "#18181B", fontSize: 12 },
        valueFormatter: fmtTooltipValue,
      },
      legend: buildLegendConfig(pieLegendShow, pieLegendPos),
      series: [
        {
          name: labelFor(result.columns[measIdx]?.name ?? "Value"),
          type: "pie",
          radius: chart === "donut" ? ["44%", "70%"] : "68%",
          center: ["50%", pieLegendShow && pieLegendPos === "bottom" ? "44%" : "50%"],
          itemStyle: { borderColor: "#FFFFFF", borderWidth: 1.5 },
          label: { color: LABEL_COLOR, fontSize: 11 },
          data,
        },
      ],
    };
  }

  if (chart === "heatmap") {
    const xIdx = dimCols[0]?.i ?? 0;
    const yIdx = dimCols[1]?.i ?? dimCols[0]?.i ?? 0;
    const mIdx = measCols[0]?.i ?? result.columns.length - 1;
    const xCats = [...new Set(result.rows.map((r) => String(r[xIdx] ?? "-")))];
    const yCats = [...new Set(result.rows.map((r) => String(r[yIdx] ?? "-")))];
    let minV = Infinity;
    let maxV = -Infinity;
    const heatData: [number, number, number][] = result.rows.map((r) => {
      const xi = xCats.indexOf(String(r[xIdx] ?? "-"));
      const yi = yCats.indexOf(String(r[yIdx] ?? "-"));
      const val = toNumber(r[mIdx]);
      if (val < minV) minV = val;
      if (val > maxV) maxV = val;
      return [xi, yi, val];
    });
    if (!Number.isFinite(minV)) minV = 0;
    if (!Number.isFinite(maxV) || maxV === minV) maxV = minV + 1;

    return {
      ...base,
      tooltip: {
        position: "top",
        backgroundColor: "#FFFFFF",
        borderColor: "#E5E7EB",
        borderWidth: 1,
        textStyle: { color: "#18181B", fontSize: 12 },
        valueFormatter: fmtTooltipValue,
      },
      grid: buildGridConfig(false, legendPos, true),
      xAxis: {
        type: "category",
        data: xCats,
        axisLine: { show: showAxisLines, lineStyle: { color: AXIS_COLOR } },
        axisLabel: { color: LABEL_COLOR, fontSize: 11 },
      },
      yAxis: {
        type: "category",
        data: yCats,
        axisLine: { show: showAxisLines, lineStyle: { color: AXIS_COLOR } },
        axisLabel: { color: LABEL_COLOR, fontSize: 11 },
      },
      visualMap: {
        min: minV,
        max: maxV,
        orient: "horizontal",
        left: "center",
        bottom: 4,
        inRange: { color: ["#EFF6FF", "#93C5FD", "#3B82F6", "#1E3A8A"] },
        textStyle: { color: LABEL_COLOR, fontSize: 11 },
      },
      series: [
        {
          name: result.columns[mIdx]?.name ?? "Value",
          type: "heatmap",
          data: heatData,
          label: { show: heatData.length <= 80, color: "#18181B", fontSize: 10 },
        },
      ],
    };
  }

  if (chart === "scatter") {
    const xIdx = measCols[0]?.i ?? 0;
    const yIdx = measCols[1]?.i ?? measCols[0]?.i ?? 0;
    const colorName = spec.marks.color ? shelfOutputName(spec.marks.color, true) : undefined;
    const cIdx = colIndex(result, colorName);
    const labelIdx = dimCols[0]?.i ?? -1;

    if (cIdx >= 0) {
      const groups = new Map<string, number[][]>();
      for (const row of result.rows) {
        const key = String(row[cIdx] ?? "-");
        const arr = groups.get(key) ?? [];
        arr.push([toNumber(row[xIdx]), toNumber(row[yIdx])]);
        groups.set(key, arr);
      }
      const series: SeriesOption[] = [...groups.entries()].map(([name, data]) => ({
        name,
        type: "scatter",
        symbolSize: 8,
        data,
      }));
      return {
        ...base,
        legend: buildLegendConfig(showLegendOpt ?? true, legendPos),
        grid: buildGridConfig(showLegendOpt ?? true, legendPos),
        xAxis: {
          type: "value",
          name: labelFor(result.columns[xIdx]?.name ?? ""),
          axisLine: { show: showAxisLines, lineStyle: { color: AXIS_COLOR } },
          splitLine: { show: showGridlines, lineStyle: { color: GRID_COLOR } },
          axisLabel: { color: LABEL_COLOR, formatter: (v: number) => fmtAxis(v) },
        },
        yAxis: {
          type: "value",
          name: labelFor(result.columns[yIdx]?.name ?? ""),
          axisLine: { show: false },
          splitLine: { show: showGridlines, lineStyle: { color: GRID_COLOR } },
          axisLabel: { color: LABEL_COLOR, formatter: (v: number) => fmtAxis(v) },
        },
        series,
      };
    }

    return {
      ...base,
      xAxis: {
        type: "value",
        name: labelFor(result.columns[xIdx]?.name ?? ""),
        axisLine: { show: showAxisLines, lineStyle: { color: AXIS_COLOR } },
        splitLine: { show: showGridlines, lineStyle: { color: GRID_COLOR } },
        axisLabel: { color: LABEL_COLOR, formatter: (v: number) => fmtAxis(v) },
      },
      yAxis: {
        type: "value",
        name: labelFor(result.columns[yIdx]?.name ?? ""),
        axisLine: { show: false },
        splitLine: { show: showGridlines, lineStyle: { color: GRID_COLOR } },
        axisLabel: { color: LABEL_COLOR, formatter: (v: number) => fmtAxis(v) },
      },
      series: [
        {
          type: "scatter",
          symbolSize: 9,
          data: result.rows.map((r) => ({
            value: [toNumber(r[xIdx]), toNumber(r[yIdx])],
            name: labelIdx >= 0 ? String(r[labelIdx] ?? "") : "",
          })),
        },
      ],
    };
  }

  // Category-based charts: column, bar, bar_stacked, line, area
  const xDim = dimCols[0];
  const colorName = spec.marks.color ? shelfOutputName(spec.marks.color, true) : undefined;
  let splitDimIdx = colIndex(result, colorName);
  if (splitDimIdx < 0 && dimCols.length >= 2) {
    splitDimIdx = dimCols[1].i;
  }

  const categories = xDim
    ? [...new Set(result.rows.map((r) => String(r[xDim.i] ?? "-")))]
    : result.rows.map((_, i) => String(i + 1));

  const isHorizontal = chart === "bar";
  const seriesType = chart === "line" || chart === "area" ? "line" : "bar";
  const shouldStack = chart === "bar_stacked";
  const normalizeStack = shouldStack && !!(spec.options?.normalize_stack);
  const series: SeriesOption[] = [];
  const cfMatchesSplitDim =
    splitDimIdx >= 0 &&
    crossFilterMatchesCol(crossFilter, result.columns[splitDimIdx]?.name, spec);

  if (splitDimIdx >= 0 && measCols.length >= 1) {
    const mCol = measCols[0];
    const groups = [...new Set(result.rows.map((r) => String(r[splitDimIdx] ?? "-")))];
    const lookup = new Map<string, number>();
    for (const r of result.rows) {
      const cat = xDim ? String(r[xDim.i] ?? "-") : "";
      const grp = String(r[splitDimIdx] ?? "-");
      lookup.set(`${grp}::${cat}`, (lookup.get(`${grp}::${cat}`) ?? 0) + toNumber(r[mCol.i]));
    }
    const catTotals = new Map<string, number>();
    if (normalizeStack) {
      for (const c of categories) {
        let sum = 0;
        for (const grp of groups) {
          sum += lookup.get(`${grp}::${c}`) ?? 0;
        }
        catTotals.set(c, sum);
      }
    }
    for (const grp of groups) {
      const dimGroup = cfMatchesSplitDim && grp !== crossFilter!.value;
      series.push({
        name: grp,
        type: seriesType,
        stack: shouldStack ? "total" : undefined,
        smooth: seriesType === "line" ? 0.2 : undefined,
        areaStyle: chart === "area" ? { opacity: dimGroup ? 0.05 : 0.14 } : undefined,
        ...(dimGroup ? { itemStyle: { opacity: 0.3 }, lineStyle: { opacity: 0.3 } } : {}),
        barMaxWidth: 42,
        data: categories.map((c) => {
          const raw = lookup.get(`${grp}::${c}`) ?? 0;
          const total = normalizeStack ? (catTotals.get(c) ?? 0) : 0;
          const val = normalizeStack
            ? total !== 0
              ? Number(((raw / total) * 100).toFixed(4))
              : 0
            : raw;
          if ((cfMatchesDim && c !== crossFilter!.value) || dimGroup) {
            return { value: val, itemStyle: { opacity: 0.3 } };
          }
          return val;
        }),
      });
    }
  } else {
    const catTotals = new Map<string, number>();
    if (normalizeStack && measCols.length >= 1) {
      for (const cat of categories) {
        const row = xDim
          ? result.rows.find((r) => String(r[xDim.i] ?? "-") === cat)
          : undefined;
        let sum = 0;
        for (const mCol of measCols) {
          sum += row ? toNumber(row[mCol.i]) : 0;
        }
        catTotals.set(cat, sum);
      }
    }
    for (const mCol of measCols) {
      series.push({
        name: labelFor(mCol.c.name),
        type: seriesType,
        stack: shouldStack ? "total" : undefined,
        smooth: seriesType === "line" ? 0.2 : undefined,
        areaStyle: chart === "area" ? { opacity: 0.14 } : undefined,
        barMaxWidth: 42,
        data: categories.map((cat) => {
          const row = xDim
            ? result.rows.find((r) => String(r[xDim.i] ?? "-") === cat)
            : undefined;
          const raw = row ? toNumber(row[mCol.i]) : 0;
          const total = normalizeStack ? (catTotals.get(cat) ?? 0) : 0;
          const val = normalizeStack
            ? total !== 0
              ? Number(((raw / total) * 100).toFixed(4))
              : 0
            : raw;
          if (cfMatchesDim && cat !== crossFilter!.value) {
            return { value: val, itemStyle: { opacity: 0.3 } };
          }
          return val;
        }),
      });
    }
  }

  const showAvgLine = spec.options?.show_avg_line ?? false;
  const showTrendline = spec.options?.show_trendline ?? false;
  const targetVal = spec.options?.target_value;
  const useDualAxis =
    (spec.options?.dual_axis ?? false) &&
    !isHorizontal &&
    !shouldStack &&
    series.length >= 2;

  if (useDualAxis) {
    series.forEach((s, idx) => {
      if (idx === 0) {
        (s as Record<string, unknown>).yAxisIndex = 0;
      } else {
        (s as Record<string, unknown>).yAxisIndex = 1;
        (s as Record<string, unknown>).type = "line";
        (s as Record<string, unknown>).smooth = 0.25;
      }
    });
  }

  // Reference lines (Average & Target) on first series
  const markLineItems: Array<Record<string, unknown>> = [];
  if (showAvgLine) {
    markLineItems.push({
      type: "average",
      name: "Avg",
      lineStyle: { color: "#64748B", type: "dashed", width: 1.5 },
      label: {
        show: true,
        position: "insideEndTop",
        color: "#475569",
        fontSize: 10.5,
        formatter: (p: { value: number }) => `Avg: ${fmtAxis(p.value)}`,
      },
    });
  }
  if (typeof targetVal === "number" && Number.isFinite(targetVal)) {
    markLineItems.push({
      ...(isHorizontal ? { xAxis: targetVal } : { yAxis: targetVal }),
      name: "Target",
      lineStyle: { color: "#16A34A", type: "dashed", width: 1.5 },
      label: {
        show: true,
        position: "insideEndTop",
        color: "#15803D",
        fontSize: 10.5,
        formatter: () => `Target: ${fmtAxis(targetVal)}`,
      },
    });
  }
  if (markLineItems.length > 0 && series.length > 0) {
    (series[0] as Record<string, unknown>).markLine = {
      symbol: ["none", "none"],
      silent: true,
      data: markLineItems,
    };
  }

  // Linear regression trendline computed on first series values
  if (showTrendline && series.length > 0 && !shouldStack) {
    const rawData = ((series[0] as { data?: unknown[] }).data ?? []).map((d) =>
      typeof d === "number" ? d : toNumber((d as { value?: unknown })?.value)
    );
    const n = rawData.length;
    if (n >= 2) {
      let sumX = 0;
      let sumY = 0;
      let sumXY = 0;
      let sumXX = 0;
      for (let i = 0; i < n; i++) {
        sumX += i;
        sumY += rawData[i];
        sumXY += i * rawData[i];
        sumXX += i * i;
      }
      const denom = n * sumXX - sumX * sumX;
      if (denom !== 0) {
        const slope = (n * sumXY - sumX * sumY) / denom;
        const intercept = (sumY - slope * sumX) / n;
        const trendData = rawData.map((_, i) =>
          Number((intercept + slope * i).toFixed(4))
        );
        series.push({
          name: "Trend",
          type: "line",
          symbol: "none",
          smooth: false,
          lineStyle: { color: "#D97706", width: 2, type: "dashed" },
          itemStyle: { color: "#D97706" },
          data: trendData,
          yAxisIndex: 0,
        } as SeriesOption);
      }
    }
  }

  const effectiveShowLegend = showLegendOpt ?? series.length > 1;
  const categoryAxis = {
    type: "category" as const,
    data: categories,
    axisLine: { show: showAxisLines, lineStyle: { color: AXIS_COLOR } },
    axisTick: { show: false },
    axisLabel: { color: LABEL_COLOR, fontSize: 11 },
  };
  const valueAxis = {
    type: "value" as const,
    ...(normalizeStack ? { min: 0, max: 100 } : {}),
    axisLine: { show: false },
    splitLine: { show: showGridlines, lineStyle: { color: GRID_COLOR } },
    axisLabel: {
      color: LABEL_COLOR,
      fontSize: 11,
      formatter: normalizeStack ? (v: number) => `${v}%` : (v: number) => fmtAxis(v),
    },
  };
  const secondaryValueAxis = {
    type: "value" as const,
    axisLine: { show: false },
    splitLine: { show: false },
    axisLabel: { color: LABEL_COLOR, fontSize: 11, formatter: (v: number) => fmtAxis(v) },
  };
  const tooltipConfig = normalizeStack
    ? {
        ...(base.tooltip as Record<string, unknown>),
        valueFormatter: (v: unknown) => {
          const n = typeof v === "number" ? v : Number(v);
          return Number.isFinite(n) ? `${n.toFixed(numDecimals ?? 1)}%` : String(v ?? "-");
        },
      }
    : base.tooltip;

  return {
    ...base,
    tooltip: tooltipConfig,
    grid: buildGridConfig(effectiveShowLegend, legendPos),
    legend: buildLegendConfig(effectiveShowLegend, legendPos),
    xAxis: isHorizontal ? valueAxis : categoryAxis,
    yAxis: isHorizontal
      ? categoryAxis
      : useDualAxis
        ? [valueAxis, secondaryValueAxis]
        : valueAxis,
    series,
  };
}
