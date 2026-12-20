import * as echarts from "echarts";
import type { EChartsOption, SeriesOption } from "echarts";
import type { VizResult, VizSpec } from "../types";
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

const GRID_COLOR = "#F1F2F4";
const AXIS_COLOR = "#D1D5DB";
const LABEL_COLOR = "#52525B";

function colIndex(result: VizResult, name?: string): number {
  if (!name) return -1;
  return result.columns.findIndex((c) => c.name === name);
}

function toNumber(v: unknown): number {
  if (typeof v === "number" && Number.isFinite(v)) return v;
  const n = Number(v);
  return Number.isFinite(n) ? n : 0;
}

export function buildEChartsOption(result: VizResult, spec: VizSpec): EChartsOption {
  const chart = result.effective_chart;
  const numFmtKind = spec.options?.number_format ?? "default";
  const numDecimals = spec.options?.decimals;
  const fmtAxis = (v: number) =>
    formatValueWithOptions(v, numFmtKind === "default" ? "compact" : numFmtKind, numDecimals);
  const labelFor = (colName: string) =>
    spec.options?.metric_labels?.[colName]?.trim() || colName;
  const dimCols = result.columns
    .map((c, i) => ({ c, i }))
    .filter((x) => x.c.role === "dimension");
  const measCols = result.columns
    .map((c, i) => ({ c, i }))
    .filter((x) => x.c.role === "measure");

  const base: EChartsOption = {
    backgroundColor: "transparent",
    color: CHART_PALETTE,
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
    },
    grid: { top: 34, right: 20, bottom: 38, left: 56, containLabel: true },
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
    const data = result.rows.map((r) => ({
      name: String(r[dimIdx] ?? "-"),
      value: toNumber(r[measIdx]),
    }));
    return {
      ...base,
      tooltip: {
        trigger: "item",
        backgroundColor: "#FFFFFF",
        borderColor: "#E5E7EB",
        borderWidth: 1,
        textStyle: { color: "#18181B", fontSize: 12 },
      },
      legend: { bottom: 4, textStyle: { color: LABEL_COLOR, fontSize: 11 } },
      series: [
        {
          name: result.columns[measIdx]?.name ?? "Value",
          type: "pie",
          radius: chart === "donut" ? ["44%", "70%"] : "68%",
          center: ["50%", "46%"],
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
      },
      grid: { top: 20, right: 24, bottom: 52, left: 68, containLabel: true },
      xAxis: {
        type: "category",
        data: xCats,
        axisLine: { lineStyle: { color: AXIS_COLOR } },
        axisLabel: { color: LABEL_COLOR, fontSize: 11 },
      },
      yAxis: {
        type: "category",
        data: yCats,
        axisLine: { lineStyle: { color: AXIS_COLOR } },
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
        legend: { top: 4, textStyle: { color: LABEL_COLOR, fontSize: 11 } },
        xAxis: {
          type: "value",
          name: result.columns[xIdx]?.name,
          axisLine: { lineStyle: { color: AXIS_COLOR } },
          splitLine: { lineStyle: { color: GRID_COLOR } },
          axisLabel: { color: LABEL_COLOR, formatter: (v: number) => fmtAxis(v) },
        },
        yAxis: {
          type: "value",
          name: result.columns[yIdx]?.name,
          axisLine: { show: false },
          splitLine: { lineStyle: { color: GRID_COLOR } },
          axisLabel: { color: LABEL_COLOR, formatter: (v: number) => fmtAxis(v) },
        },
        series,
      };
    }

    return {
      ...base,
      xAxis: {
        type: "value",
        name: result.columns[xIdx]?.name,
        axisLine: { lineStyle: { color: AXIS_COLOR } },
        splitLine: { lineStyle: { color: GRID_COLOR } },
        axisLabel: { color: LABEL_COLOR, formatter: (v: number) => fmtAxis(v) },
      },
      yAxis: {
        type: "value",
        name: result.columns[yIdx]?.name,
        axisLine: { show: false },
        splitLine: { lineStyle: { color: GRID_COLOR } },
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
  if (splitDimIdx < 0 && chart === "bar_stacked" && dimCols.length >= 2) {
    splitDimIdx = dimCols[1].i;
  }

  const categories = xDim
    ? [...new Set(result.rows.map((r) => String(r[xDim.i] ?? "-")))]
    : result.rows.map((_, i) => String(i + 1));

  const isHorizontal = chart === "bar";
  const seriesType = chart === "line" || chart === "area" ? "line" : "bar";
  const shouldStack = chart === "bar_stacked";
  const series: SeriesOption[] = [];

  if (splitDimIdx >= 0 && measCols.length >= 1) {
    const mCol = measCols[0];
    const groups = [...new Set(result.rows.map((r) => String(r[splitDimIdx] ?? "-")))];
    const lookup = new Map<string, number>();
    for (const r of result.rows) {
      const cat = xDim ? String(r[xDim.i] ?? "-") : "";
      const grp = String(r[splitDimIdx] ?? "-");
      lookup.set(`${grp}::${cat}`, (lookup.get(`${grp}::${cat}`) ?? 0) + toNumber(r[mCol.i]));
    }
    for (const grp of groups) {
      series.push({
        name: grp,
        type: seriesType,
        stack: shouldStack ? "total" : undefined,
        smooth: seriesType === "line" ? 0.2 : undefined,
        areaStyle: chart === "area" ? { opacity: 0.14 } : undefined,
        barMaxWidth: 42,
        data: categories.map((c) => lookup.get(`${grp}::${c}`) ?? 0),
      });
    }
  } else {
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
          return row ? toNumber(row[mCol.i]) : 0;
        }),
      });
    }
  }

  const categoryAxis = {
    type: "category" as const,
    data: categories,
    axisLine: { lineStyle: { color: AXIS_COLOR } },
    axisTick: { show: false },
    axisLabel: { color: LABEL_COLOR, fontSize: 11 },
  };
  const valueAxis = {
    type: "value" as const,
    axisLine: { show: false },
    splitLine: { lineStyle: { color: GRID_COLOR } },
    axisLabel: { color: LABEL_COLOR, fontSize: 11, formatter: (v: number) => fmtAxis(v) },
  };

  return {
    ...base,
    legend:
      series.length > 1
        ? { top: 2, textStyle: { color: LABEL_COLOR, fontSize: 11 } }
        : undefined,
    xAxis: isHorizontal ? valueAxis : categoryAxis,
    yAxis: isHorizontal ? categoryAxis : valueAxis,
    series,
  };
}
