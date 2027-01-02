import type {
  Aggregation,
  CellValue,
  NumberFormatKind,
  TablePage,
  VizResult,
  VizSpec,
} from "../types";
import {
  formatCell,
  formatRowCount,
  formatValueWithOptions,
  shelfOutputName,
} from "../utils/format";

const MAX_EXPORT_ROWS = 50;
const MAX_EXPORT_COLS = 20;
const DPR = 2;
const FONT_FAMILY =
  '-apple-system, BlinkMacSystemFont, "Segoe UI", Inter, Roboto, sans-serif';

const COLOR_BG = "#ffffff";
const COLOR_HEADER_BG = "#f4f4f5";
const COLOR_ZEBRA_BG = "#fafafa";
const COLOR_TOTAL_BG = "#f4f4f5";
const COLOR_GRAND_BG = "#eff6ff";
const COLOR_BORDER = "#e4e4e7";
const COLOR_BORDER_STRONG = "#d4d4d8";
const COLOR_TEXT = "#18181b";
const COLOR_TEXT_SECONDARY = "#52525b";
const COLOR_TEXT_MUTED = "#71717a";
const COLOR_POS_TEXT = "#15803d";
const COLOR_POS_BG = "#dcfce7";
const COLOR_NEG_TEXT = "#b91c1c";
const COLOR_NEG_BG = "#fee2e2";

const PAD = 16;
const TITLE_H = 30;
const HEADER_H = 32;
const ROW_H = 28;
const FOOTER_NOTE_H = 24;
const CELL_PAD_X = 10;

interface GridCell {
  text: string;
  align: "left" | "right";
  bold?: boolean;
  fill?: string;
  color?: string;
}

interface GridModel {
  title?: string;
  headers: GridCell[];
  rows: GridCell[][];
  footerRow?: GridCell[];
  note?: string;
  emptyMessage?: string;
  colWidths: number[];
}

interface KpiCardModel {
  label?: string;
  value: string;
  delta?: { text: string; positive: boolean };
}

interface KpiModel {
  title?: string;
  cards: KpiCardModel[];
  note?: string;
}

function xmlEscape(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&apos;");
}

function svgToDataUrl(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

function clamp(n: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, n));
}

function truncateToChars(text: string, maxChars: number): string {
  if (text.length <= maxChars) return text;
  if (maxChars <= 3) return text.slice(0, maxChars);
  return `${text.slice(0, maxChars - 3)}...`;
}

function estimateTextWidth(text: string, fontSize = 12, bold = false): number {
  const avg = fontSize * (bold ? 0.62 : 0.56);
  return Math.ceil(text.length * avg);
}

function computeColWidths(
  headers: GridCell[],
  rows: GridCell[][],
  footerRow?: GridCell[],
  measure?: (text: string, bold: boolean) => number
): number[] {
  const colCount = headers.length;
  const widths: number[] = [];
  for (let c = 0; c < colCount; c++) {
    const hdr = headers[c];
    let w = measure
      ? measure(hdr.text, true)
      : estimateTextWidth(hdr.text, 12, true);
    for (const r of rows) {
      const cell = r[c];
      if (!cell) continue;
      const cw = measure
        ? measure(cell.text, !!cell.bold)
        : estimateTextWidth(cell.text, 12, !!cell.bold);
      if (cw > w) w = cw;
    }
    if (footerRow?.[c]) {
      const fw = measure
        ? measure(footerRow[c].text, true)
        : estimateTextWidth(footerRow[c].text, 12, true);
      if (fw > w) w = fw;
    }
    widths.push(clamp(Math.ceil(w + CELL_PAD_X * 2 + 4), 76, 240));
  }
  return widths;
}

function buildTruncationNote(
  shownRows: number,
  totalRows: number,
  shownCols: number,
  totalCols: number,
  rowOffset = 0,
  extraNote?: string
): string | undefined {
  const parts: string[] = [];
  if (totalRows > shownRows || rowOffset > 0) {
    if (rowOffset > 0) {
      const start = rowOffset + 1;
      const end = rowOffset + shownRows;
      parts.push(
        `rows ${formatRowCount(start)}-${formatRowCount(end)} of ${formatRowCount(totalRows)}`
      );
    } else {
      parts.push(
        `first ${formatRowCount(shownRows)} of ${formatRowCount(totalRows)} rows`
      );
    }
  }
  if (totalCols > shownCols) {
    parts.push(`${formatRowCount(shownCols)} of ${formatRowCount(totalCols)} columns`);
  }
  const base = parts.length > 0 ? `Showing ${parts.join(", ")}` : undefined;
  if (base && extraNote) return `${base} | ${extraNote}`;
  return base ?? extraNote;
}

function getSpecCandidates(spec: VizSpec) {
  return [
    ...spec.columns,
    ...spec.rows,
    ...(spec.marks.color ? [spec.marks.color] : []),
    ...(spec.marks.size ? [spec.marks.size] : []),
    ...(spec.marks.label ? [spec.marks.label] : []),
    ...(spec.marks.tooltip ?? []),
  ];
}

function resolvePivotNumberFormat(spec: VizSpec): NumberFormatKind {
  const numberFormat = spec.options?.number_format ?? "default";
  const hasPercentOfTotal = getSpecCandidates(spec).some(
    (item) => item.role === "measure" && item.table_calc === "percent_of_total"
  );
  if (
    hasPercentOfTotal &&
    (!numberFormat || numberFormat === "default" || (numberFormat as string) === "auto")
  ) {
    return "percent";
  }
  return numberFormat;
}

function resolveAggMode(colName: string | undefined, spec: VizSpec): Aggregation {
  const candidates = getSpecCandidates(spec).filter((item) => item.role === "measure");
  if (colName) {
    const matched =
      candidates.find((item) => shelfOutputName(item, true) === colName) ??
      candidates.find((item) => shelfOutputName(item, false) === colName) ??
      candidates.find((item) => item.field === colName);
    if (matched) return matched.agg ?? "sum";
  }
  return candidates[0]?.agg ?? "sum";
}

function combineCellValues(values: number[], mode: Aggregation): number | null {
  if (values.length === 0) {
    return mode === "sum" || mode === "count" ? 0 : null;
  }
  if (values.length === 1) return values[0];
  switch (mode) {
    case "sum":
    case "count":
      return values.reduce((a, b) => a + b, 0);
    case "avg":
      return values.reduce((a, b) => a + b, 0) / values.length;
    case "min":
      return Math.min(...values);
    case "max":
      return Math.max(...values);
    case "median": {
      const sorted = [...values].sort((a, b) => a - b);
      const mid = Math.floor(sorted.length / 2);
      return sorted.length % 2 === 0
        ? (sorted[mid - 1] + sorted[mid]) / 2
        : sorted[mid];
    }
    case "count_distinct":
    case "none":
    default:
      return null;
  }
}

function computePivotTotal(values: (number | null)[], mode: Aggregation): number | null {
  const nums = values.filter((v): v is number => v !== null && Number.isFinite(v));
  if (nums.length === 0) return null;
  switch (mode) {
    case "sum":
    case "count":
      return nums.reduce((a, b) => a + b, 0);
    case "min":
      return Math.min(...nums);
    case "max":
      return Math.max(...nums);
    case "avg":
    case "median":
    case "count_distinct":
    case "none":
    default:
      return null;
  }
}

function buildTableGrid(page: TablePage, title?: string): GridModel {
  const shownCols = Math.min(page.columns.length, MAX_EXPORT_COLS);
  const shownRows = Math.min(page.rows.length, MAX_EXPORT_ROWS);
  const cols = page.columns.slice(0, shownCols);

  const headers: GridCell[] = cols.map((col) => ({
    text: col.name,
    align: col.logical_type === "integer" || col.logical_type === "float" ? "right" : "left",
    bold: true,
    fill: COLOR_HEADER_BG,
    color: COLOR_TEXT,
  }));

  const rows: GridCell[][] = page.rows.slice(0, shownRows).map((row, rIdx) => {
    const fill = rIdx % 2 === 1 ? COLOR_ZEBRA_BG : COLOR_BG;
    return cols.map((col, cIdx) => {
      const isNum = col.logical_type === "integer" || col.logical_type === "float";
      return {
        text: formatCell(row[cIdx]),
        align: isNum ? "right" : "left",
        fill,
        color: COLOR_TEXT,
      };
    });
  });

  const totalRows = Math.max(page.total_rows, page.offset + page.rows.length);
  const note = buildTruncationNote(
    shownRows,
    totalRows,
    shownCols,
    page.columns.length,
    page.offset
  );

  return {
    title: title?.trim() || undefined,
    headers,
    rows,
    note,
    emptyMessage: cols.length === 0 ? "No columns to display." : rows.length === 0 ? "No rows to display." : undefined,
    colWidths: computeColWidths(headers, rows),
  };
}

function buildPivotGrid(result: VizResult, spec: VizSpec, title?: string): GridModel {
  const numFormat = resolvePivotNumberFormat(spec);
  const decimals = spec.options?.decimals;
  const fmt = (n: number) => formatValueWithOptions(n, numFormat, decimals);

  const dims = result.columns
    .map((c, i) => ({ c, i }))
    .filter((x) => x.c.role === "dimension");
  const meas = result.columns
    .map((c, i) => ({ c, i }))
    .filter((x) => x.c.role === "measure");

  const rowIdx = dims[0]?.i ?? -1;
  const colIdx = dims[1]?.i ?? -1;
  const valIdx = meas[0]?.i ?? -1;
  const rowLabel = rowIdx >= 0 ? result.columns[rowIdx].name : "Rows";

  if (valIdx < 0) {
    return {
      title: title?.trim() || undefined,
      headers: [{ text: rowLabel, align: "left", bold: true, fill: COLOR_HEADER_BG }],
      rows: [],
      emptyMessage: "Add a measure to calculate values.",
      colWidths: [280],
    };
  }

  const aggMode = resolveAggMode(meas[0]?.c.name, spec);
  const totalLabel = aggMode === "min" ? "Min" : aggMode === "max" ? "Max" : "Total";

  const rowKeys: string[] = [];
  const colKeys: string[] = [];
  const rowSet = new Set<string>();
  const colSet = new Set<string>();
  const cellBuckets = new Map<string, number[]>();

  for (const r of result.rows) {
    const rk = rowIdx >= 0 ? String(r[rowIdx] ?? "-") : "Total";
    const ck = colIdx >= 0 ? String(r[colIdx] ?? "-") : result.columns[valIdx]?.name ?? "Value";
    const raw = r[valIdx];

    if (!rowSet.has(rk)) {
      rowSet.add(rk);
      rowKeys.push(rk);
    }
    if (!colSet.has(ck)) {
      colSet.add(ck);
      colKeys.push(ck);
    }

    if (raw !== null && raw !== undefined && raw !== "") {
      const v = typeof raw === "number" ? raw : Number(raw);
      if (Number.isFinite(v)) {
        const key = `${rk}\u0000${ck}`;
        const bucket = cellBuckets.get(key);
        if (bucket) bucket.push(v);
        else cellBuckets.set(key, [v]);
      }
    }
  }

  const matrix = new Map<string, number | null>();
  for (const rk of rowKeys) {
    for (const ck of colKeys) {
      const key = `${rk}\u0000${ck}`;
      matrix.set(key, combineCellValues(cellBuckets.get(key) ?? [], aggMode));
    }
  }

  const rowTotals = rowKeys.map((rk) =>
    computePivotTotal(
      colKeys.map((ck) => matrix.get(`${rk}\u0000${ck}`) ?? null),
      aggMode
    )
  );
  const colTotals = colKeys.map((ck) =>
    computePivotTotal(
      rowKeys.map((rk) => matrix.get(`${rk}\u0000${ck}`) ?? null),
      aggMode
    )
  );
  const allCells: (number | null)[] = [];
  for (const rk of rowKeys) {
    for (const ck of colKeys) {
      allCells.push(matrix.get(`${rk}\u0000${ck}`) ?? null);
    }
  }
  const grandTotal = computePivotTotal(allCells, aggMode);

  // Reserve 1 slot for row label column and 1 slot for Total column when capped
  const maxDataCols = Math.max(1, MAX_EXPORT_COLS - 2);
  const shownDataCols = Math.min(colKeys.length, maxDataCols);
  const shownRows = Math.min(rowKeys.length, MAX_EXPORT_ROWS);
  const visibleColKeys = colKeys.slice(0, shownDataCols);

  const headers: GridCell[] = [
    { text: rowLabel, align: "left", bold: true, fill: COLOR_HEADER_BG, color: COLOR_TEXT },
    ...visibleColKeys.map((ck) => ({
      text: ck,
      align: "right" as const,
      bold: true,
      fill: COLOR_HEADER_BG,
      color: COLOR_TEXT,
    })),
    { text: totalLabel, align: "right", bold: true, fill: COLOR_HEADER_BG, color: COLOR_TEXT },
  ];

  const rows: GridCell[][] = rowKeys.slice(0, shownRows).map((rk, rIdx) => {
    const fill = rIdx % 2 === 1 ? COLOR_ZEBRA_BG : COLOR_BG;
    const rt = rowTotals[rIdx];
    return [
      { text: rk, align: "left", bold: true, fill, color: COLOR_TEXT },
      ...visibleColKeys.map((ck) => {
        const val = matrix.get(`${rk}\u0000${ck}`) ?? null;
        return {
          text: val === null ? "-" : fmt(val),
          align: "right" as const,
          fill,
          color: COLOR_TEXT,
        };
      }),
      {
        text: rt === null ? "-" : fmt(rt),
        align: "right",
        bold: true,
        fill: COLOR_TOTAL_BG,
        color: COLOR_TEXT,
      },
    ];
  });

  const footerRow: GridCell[] = [
    { text: totalLabel, align: "left", bold: true, fill: COLOR_TOTAL_BG, color: COLOR_TEXT },
    ...colTotals.slice(0, shownDataCols).map((ct) => ({
      text: ct === null ? "-" : fmt(ct),
      align: "right" as const,
      bold: true,
      fill: COLOR_TOTAL_BG,
      color: COLOR_TEXT,
    })),
    {
      text: grandTotal === null ? "-" : fmt(grandTotal),
      align: "right",
      bold: true,
      fill: COLOR_GRAND_BG,
      color: COLOR_TEXT,
    },
  ];

  const extraPivotNote =
    meas.length > 1
      ? `Showing first measure (${meas[0].c.name}) of ${meas.length}`
      : undefined;
  const note = buildTruncationNote(
    shownRows,
    rowKeys.length,
    shownDataCols + 2,
    colKeys.length + 2,
    0,
    extraPivotNote
  );

  return {
    title: title?.trim() || undefined,
    headers,
    rows,
    footerRow,
    note,
    colWidths: computeColWidths(headers, rows, footerRow),
  };
}

function computeKpiDelta(
  result: VizResult,
  spec: VizSpec,
  colIdx: number
): { text: string; positive: boolean } | undefined {
  if (!spec.options?.show_kpi_delta) return undefined;
  const rawCurrent = result.rows[0]?.[colIdx];
  const current = typeof rawCurrent === "number" ? rawCurrent : Number(rawCurrent);
  if (!Number.isFinite(current)) return undefined;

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
      };
    }
  }
  return undefined;
}

function buildKpiModel(result: VizResult, spec: VizSpec, title?: string): KpiModel {
  const singleKpi = result.columns.length === 1;
  const cards: KpiCardModel[] = result.columns.slice(0, MAX_EXPORT_COLS).map((col, i) => {
    const displayName = spec.options?.metric_labels?.[col.name]?.trim() || col.name;
    const value = result.rows[0]
      ? formatCell(result.rows[0][i], spec.options?.number_format, spec.options?.decimals)
      : "-";
    return {
      label: singleKpi ? undefined : displayName,
      value,
      delta: computeKpiDelta(result, spec, i),
    };
  });

  const note =
    result.rows.length > 1
      ? `Showing first row (${formatRowCount(result.rows.length)} rows)`
      : undefined;

  return {
    title: title?.trim() || undefined,
    cards,
    note,
  };
}

function gridDimensions(model: GridModel) {
  const tableWidth = Math.max(
    280,
    model.colWidths.reduce((a, b) => a + b, 0)
  );
  const titleOffset = model.title ? TITLE_H : 0;
  const bodyRowsH =
    model.rows.length > 0 ? model.rows.length * ROW_H : model.emptyMessage ? ROW_H * 2 : 0;
  const footerH = model.footerRow ? ROW_H : 0;
  const tableHeight = HEADER_H + bodyRowsH + footerH;
  const noteOffset = model.note ? FOOTER_NOTE_H : 0;
  const width = tableWidth + PAD * 2;
  const height = PAD * 2 + titleOffset + tableHeight + noteOffset;
  return { width, height, tableWidth, tableHeight, titleOffset, bodyRowsH, footerH, noteOffset };
}

function renderGridToPng(model: GridModel): string | null {
  if (typeof document === "undefined") return null;
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;

  const measure = (text: string, bold: boolean) => {
    ctx.font = `${bold ? 600 : 400} 12px ${FONT_FAMILY}`;
    return ctx.measureText(text).width;
  };
  const sizedModel: GridModel = {
    ...model,
    colWidths:
      model.emptyMessage && model.headers.length === 1 && model.rows.length === 0
        ? [Math.max(280, measure(model.emptyMessage, false) + CELL_PAD_X * 4)]
        : computeColWidths(model.headers, model.rows, model.footerRow, measure),
  };

  const dims = gridDimensions(sizedModel);
  canvas.width = Math.ceil(dims.width * DPR);
  canvas.height = Math.ceil(dims.height * DPR);
  ctx.scale(DPR, DPR);

  // Background
  ctx.fillStyle = COLOR_BG;
  ctx.fillRect(0, 0, dims.width, dims.height);

  let y = PAD;
  if (sizedModel.title) {
    ctx.fillStyle = COLOR_TEXT;
    ctx.font = `600 14px ${FONT_FAMILY}`;
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    ctx.fillText(sizedModel.title, PAD, y + TITLE_H / 2 - 2, dims.tableWidth);
    y += TITLE_H;
  }

  const tableTop = y;
  const drawRow = (cells: GridCell[], rowY: number, rowH: number, isHeader = false) => {
    let x = PAD;
    for (let c = 0; c < sizedModel.colWidths.length; c++) {
      const w = sizedModel.colWidths[c];
      const cell = cells[c];
      ctx.fillStyle = cell?.fill ?? (isHeader ? COLOR_HEADER_BG : COLOR_BG);
      ctx.fillRect(x, rowY, w, rowH);

      ctx.strokeStyle = isHeader ? COLOR_BORDER_STRONG : COLOR_BORDER;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(x + w - 0.5, rowY);
      ctx.lineTo(x + w - 0.5, rowY + rowH);
      ctx.moveTo(x, rowY + rowH - 0.5);
      ctx.lineTo(x + w, rowY + rowH - 0.5);
      ctx.stroke();

      if (cell) {
        ctx.fillStyle = cell.color ?? COLOR_TEXT;
        ctx.font = `${cell.bold || isHeader ? 600 : 400} 12px ${FONT_FAMILY}`;
        ctx.textAlign = cell.align;
        ctx.textBaseline = "middle";
        const maxTextW = Math.max(12, w - CELL_PAD_X * 2);
        const textX = cell.align === "right" ? x + w - CELL_PAD_X : x + CELL_PAD_X;
        const maxChars = Math.max(4, Math.floor(maxTextW / 6.5));
        ctx.fillText(truncateToChars(cell.text, maxChars), textX, rowY + rowH / 2, maxTextW);
      }
      x += w;
    }
  };

  // Outer border
  ctx.strokeStyle = COLOR_BORDER_STRONG;
  ctx.lineWidth = 1;
  ctx.strokeRect(PAD - 0.5, tableTop - 0.5, dims.tableWidth + 1, dims.tableHeight + 1);

  drawRow(sizedModel.headers, y, HEADER_H, true);
  y += HEADER_H;

  if (sizedModel.rows.length > 0) {
    for (const r of sizedModel.rows) {
      drawRow(r, y, ROW_H, false);
      y += ROW_H;
    }
  } else if (sizedModel.emptyMessage) {
    ctx.fillStyle = COLOR_TEXT_MUTED;
    ctx.font = `400 12px ${FONT_FAMILY}`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(sizedModel.emptyMessage, PAD + dims.tableWidth / 2, y + ROW_H);
    y += ROW_H * 2;
  }

  if (sizedModel.footerRow) {
    drawRow(sizedModel.footerRow, y, ROW_H, false);
    y += ROW_H;
  }

  if (sizedModel.note) {
    ctx.fillStyle = COLOR_TEXT_MUTED;
    ctx.font = `400 11px ${FONT_FAMILY}`;
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    ctx.fillText(sizedModel.note, PAD, y + FOOTER_NOTE_H / 2 + 2);
  }

  return canvas.toDataURL("image/png");
}

function renderGridToSvg(model: GridModel): string {
  const dims = gridDimensions(model);
  const parts: string[] = [];
  parts.push(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${dims.width}" height="${dims.height}" viewBox="0 0 ${dims.width} ${dims.height}" font-family="${xmlEscape(FONT_FAMILY)}">`
  );
  parts.push(`<rect x="0" y="0" width="${dims.width}" height="${dims.height}" fill="${COLOR_BG}"/>`);

  let y = PAD;
  if (model.title) {
    parts.push(
      `<text x="${PAD}" y="${y + TITLE_H / 2 + 3}" font-size="14" font-weight="600" fill="${COLOR_TEXT}">${xmlEscape(model.title)}</text>`
    );
    y += TITLE_H;
  }

  const tableTop = y;
  const pushRow = (cells: GridCell[], rowY: number, rowH: number, isHeader = false) => {
    let x = PAD;
    for (let c = 0; c < model.colWidths.length; c++) {
      const w = model.colWidths[c];
      const cell = cells[c];
      const fill = cell?.fill ?? (isHeader ? COLOR_HEADER_BG : COLOR_BG);
      const border = isHeader ? COLOR_BORDER_STRONG : COLOR_BORDER;
      parts.push(`<rect x="${x}" y="${rowY}" width="${w}" height="${rowH}" fill="${fill}"/>`);
      parts.push(
        `<line x1="${x + w}" y1="${rowY}" x2="${x + w}" y2="${rowY + rowH}" stroke="${border}" stroke-width="1"/>`
      );
      parts.push(
        `<line x1="${x}" y1="${rowY + rowH}" x2="${x + w}" y2="${rowY + rowH}" stroke="${border}" stroke-width="1"/>`
      );
      if (cell) {
        const anchor = cell.align === "right" ? "end" : "start";
        const textX = cell.align === "right" ? x + w - CELL_PAD_X : x + CELL_PAD_X;
        const maxChars = Math.max(4, Math.floor((w - CELL_PAD_X * 2) / 6.8));
        const clipped = truncateToChars(cell.text, maxChars);
        const weight = cell.bold || isHeader ? 600 : 400;
        const color = cell.color ?? COLOR_TEXT;
        parts.push(
          `<text x="${textX}" y="${rowY + rowH / 2 + 4}" font-size="12" font-weight="${weight}" text-anchor="${anchor}" fill="${color}">${xmlEscape(clipped)}</text>`
        );
      }
      x += w;
    }
  };

  pushRow(model.headers, y, HEADER_H, true);
  y += HEADER_H;

  if (model.rows.length > 0) {
    for (const r of model.rows) {
      pushRow(r, y, ROW_H, false);
      y += ROW_H;
    }
  } else if (model.emptyMessage) {
    parts.push(
      `<text x="${PAD + dims.tableWidth / 2}" y="${y + ROW_H + 4}" font-size="12" text-anchor="middle" fill="${COLOR_TEXT_MUTED}">${xmlEscape(model.emptyMessage)}</text>`
    );
    y += ROW_H * 2;
  }

  if (model.footerRow) {
    pushRow(model.footerRow, y, ROW_H, false);
    y += ROW_H;
  }

  parts.push(
    `<rect x="${PAD}" y="${tableTop}" width="${dims.tableWidth}" height="${dims.tableHeight}" fill="none" stroke="${COLOR_BORDER_STRONG}" stroke-width="1"/>`
  );

  if (model.note) {
    parts.push(
      `<text x="${PAD}" y="${y + FOOTER_NOTE_H / 2 + 5}" font-size="11" fill="${COLOR_TEXT_MUTED}">${xmlEscape(model.note)}</text>`
    );
  }

  parts.push("</svg>");
  return svgToDataUrl(parts.join(""));
}

function kpiDimensions(model: KpiModel) {
  const count = Math.max(1, model.cards.length);
  const cols = Math.min(count, 4);
  const rows = Math.ceil(count / cols);
  const gap = 14;
  const cardW = count === 1 ? 320 : 210;
  const cardH = count === 1 ? 116 : 108;
  const gridW = cols * cardW + (cols - 1) * gap;
  const gridH = rows * cardH + (rows - 1) * gap;
  const titleOffset = model.title ? TITLE_H : 0;
  const noteOffset = model.note ? FOOTER_NOTE_H : 0;
  const width = Math.max(gridW + PAD * 2, 320);
  const height = PAD * 2 + titleOffset + gridH + noteOffset;
  return { width, height, cols, rows, gap, cardW, cardH, gridW, gridH, titleOffset, noteOffset };
}

function drawRoundedRect(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number
) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.lineTo(x + w - r, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + r);
  ctx.lineTo(x + w, y + h - r);
  ctx.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
  ctx.lineTo(x + r, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - r);
  ctx.lineTo(x, y + r);
  ctx.quadraticCurveTo(x, y, x + r, y);
  ctx.closePath();
}

function renderKpiToPng(model: KpiModel): string | null {
  if (typeof document === "undefined") return null;
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;

  const dims = kpiDimensions(model);
  canvas.width = Math.ceil(dims.width * DPR);
  canvas.height = Math.ceil(dims.height * DPR);
  ctx.scale(DPR, DPR);

  ctx.fillStyle = COLOR_BG;
  ctx.fillRect(0, 0, dims.width, dims.height);

  let y = PAD;
  if (model.title) {
    ctx.fillStyle = COLOR_TEXT;
    ctx.font = `600 14px ${FONT_FAMILY}`;
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    ctx.fillText(model.title, PAD, y + TITLE_H / 2 - 2, dims.gridW);
    y += TITLE_H;
  }

  model.cards.forEach((card, idx) => {
    const col = idx % dims.cols;
    const row = Math.floor(idx / dims.cols);
    const x = PAD + col * (dims.cardW + dims.gap);
    const cy = y + row * (dims.cardH + dims.gap);

    drawRoundedRect(ctx, x, cy, dims.cardW, dims.cardH, 10);
    ctx.fillStyle = COLOR_ZEBRA_BG;
    ctx.fill();
    ctx.strokeStyle = COLOR_BORDER;
    ctx.lineWidth = 1;
    ctx.stroke();

    const centerX = x + dims.cardW / 2;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";

    if (card.label) {
      ctx.fillStyle = COLOR_TEXT_SECONDARY;
      ctx.font = `600 11.5px ${FONT_FAMILY}`;
      ctx.fillText(truncateToChars(card.label, 26), centerX, cy + 26, dims.cardW - 24);
    }

    const valY = card.label ? (card.delta ? cy + 56 : cy + 62) : card.delta ? cy + 46 : cy + dims.cardH / 2;
    const valSize = model.cards.length === 1 ? 34 : 26;
    ctx.fillStyle = COLOR_TEXT;
    ctx.font = `700 ${valSize}px ${FONT_FAMILY}`;
    ctx.fillText(truncateToChars(card.value, 18), centerX, valY, dims.cardW - 24);

    if (card.delta) {
      ctx.font = `600 11px ${FONT_FAMILY}`;
      const badgeW = Math.min(dims.cardW - 24, ctx.measureText(card.delta.text).width + 16);
      const badgeH = 20;
      const badgeX = centerX - badgeW / 2;
      const badgeY = cy + dims.cardH - 30;
      drawRoundedRect(ctx, badgeX, badgeY, badgeW, badgeH, 10);
      ctx.fillStyle = card.delta.positive ? COLOR_POS_BG : COLOR_NEG_BG;
      ctx.fill();
      ctx.fillStyle = card.delta.positive ? COLOR_POS_TEXT : COLOR_NEG_TEXT;
      ctx.fillText(card.delta.text, centerX, badgeY + badgeH / 2 + 0.5, badgeW - 10);
    }
  });

  if (model.note) {
    ctx.fillStyle = COLOR_TEXT_MUTED;
    ctx.font = `400 11px ${FONT_FAMILY}`;
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    ctx.fillText(model.note, PAD, y + dims.gridH + FOOTER_NOTE_H / 2 + 2);
  }

  return canvas.toDataURL("image/png");
}

function renderKpiToSvg(model: KpiModel): string {
  const dims = kpiDimensions(model);
  const parts: string[] = [];
  parts.push(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${dims.width}" height="${dims.height}" viewBox="0 0 ${dims.width} ${dims.height}" font-family="${xmlEscape(FONT_FAMILY)}">`
  );
  parts.push(`<rect x="0" y="0" width="${dims.width}" height="${dims.height}" fill="${COLOR_BG}"/>`);

  let y = PAD;
  if (model.title) {
    parts.push(
      `<text x="${PAD}" y="${y + TITLE_H / 2 + 3}" font-size="14" font-weight="600" fill="${COLOR_TEXT}">${xmlEscape(model.title)}</text>`
    );
    y += TITLE_H;
  }

  model.cards.forEach((card, idx) => {
    const col = idx % dims.cols;
    const row = Math.floor(idx / dims.cols);
    const x = PAD + col * (dims.cardW + dims.gap);
    const cy = y + row * (dims.cardH + dims.gap);
    const centerX = x + dims.cardW / 2;

    parts.push(
      `<rect x="${x}" y="${cy}" width="${dims.cardW}" height="${dims.cardH}" rx="10" ry="10" fill="${COLOR_ZEBRA_BG}" stroke="${COLOR_BORDER}" stroke-width="1"/>`
    );

    if (card.label) {
      parts.push(
        `<text x="${centerX}" y="${cy + 30}" font-size="11.5" font-weight="600" text-anchor="middle" fill="${COLOR_TEXT_SECONDARY}">${xmlEscape(truncateToChars(card.label, 26))}</text>`
      );
    }

    const valY = card.label ? (card.delta ? cy + 64 : cy + 70) : card.delta ? cy + 54 : cy + dims.cardH / 2 + 10;
    const valSize = model.cards.length === 1 ? 34 : 26;
    parts.push(
      `<text x="${centerX}" y="${valY}" font-size="${valSize}" font-weight="700" text-anchor="middle" fill="${COLOR_TEXT}">${xmlEscape(truncateToChars(card.value, 18))}</text>`
    );

    if (card.delta) {
      const badgeW = clamp(estimateTextWidth(card.delta.text, 11, true) + 18, 60, dims.cardW - 24);
      const badgeH = 20;
      const badgeX = centerX - badgeW / 2;
      const badgeY = cy + dims.cardH - 30;
      const bg = card.delta.positive ? COLOR_POS_BG : COLOR_NEG_BG;
      const fg = card.delta.positive ? COLOR_POS_TEXT : COLOR_NEG_TEXT;
      parts.push(
        `<rect x="${badgeX}" y="${badgeY}" width="${badgeW}" height="${badgeH}" rx="10" ry="10" fill="${bg}"/>`
      );
      parts.push(
        `<text x="${centerX}" y="${badgeY + 14}" font-size="11" font-weight="600" text-anchor="middle" fill="${fg}">${xmlEscape(card.delta.text)}</text>`
      );
    }
  });

  if (model.note) {
    parts.push(
      `<text x="${PAD}" y="${y + dims.gridH + FOOTER_NOTE_H / 2 + 5}" font-size="11" fill="${COLOR_TEXT_MUTED}">${xmlEscape(model.note)}</text>`
    );
  }

  parts.push("</svg>");
  return svgToDataUrl(parts.join(""));
}

function csvEscape(value: CellValue): string {
  if (value === null || value === undefined) return "";
  if (typeof value === "boolean") return value ? "true" : "false";
  if (typeof value === "number") return Number.isFinite(value) ? String(value) : "";
  const safe = /^[\s\x00-\x1f]*[=+\-@|]/.test(value) ? `'${value}` : value;
  if (/[",\r\n]/.test(safe)) {
    return `"${safe.replace(/"/g, '""')}"`;
  }
  return safe;
}

export function renderTableToPngDataUrl(page: TablePage, title?: string): string | null {
  return renderGridToPng(buildTableGrid(page, title));
}

export function renderPivotToPngDataUrl(
  result: VizResult,
  spec: VizSpec,
  title?: string
): string | null {
  return renderGridToPng(buildPivotGrid(result, spec, title));
}

export function renderKpiToPngDataUrl(
  result: VizResult,
  spec: VizSpec,
  title?: string
): string | null {
  return renderKpiToPng(buildKpiModel(result, spec, title));
}

export function renderTableToSvgDataUrl(page: TablePage, title?: string): string | null {
  return renderGridToSvg(buildTableGrid(page, title));
}

export function renderPivotToSvgDataUrl(
  result: VizResult,
  spec: VizSpec,
  title?: string
): string | null {
  return renderGridToSvg(buildPivotGrid(result, spec, title));
}

export function renderKpiToSvgDataUrl(
  result: VizResult,
  spec: VizSpec,
  title?: string
): string | null {
  return renderKpiToSvg(buildKpiModel(result, spec, title));
}

export function viewDataToCsv(
  args: { mode: "table"; page: TablePage } | { mode: "result"; result: VizResult }
): string {
  const columns = args.mode === "table" ? args.page.columns : args.result.columns;
  const rows = args.mode === "table" ? args.page.rows : args.result.rows;
  const lines: string[] = [];
  lines.push(columns.map((c) => csvEscape(c.name)).join(","));
  for (const row of rows) {
    lines.push(columns.map((_, idx) => csvEscape(row[idx] ?? null)).join(","));
  }
  return lines.join("\r\n");
}
