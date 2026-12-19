import type {
  Aggregation,
  CellValue,
  DateGranularity,
  LogicalType,
  NumberFormatKind,
  ShelfItem,
} from "../types";

const numFmt = new Intl.NumberFormat("en-US", { maximumFractionDigits: 2 });
const intFmt = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 });
const compactFmt = new Intl.NumberFormat("en-US", {
  notation: "compact",
  maximumFractionDigits: 1,
});

export function formatValueWithOptions(
  value: number,
  kind: NumberFormatKind = "default",
  decimals?: number
): string {
  if (!Number.isFinite(value)) return "-";
  const d =
    decimals !== undefined ? Math.max(0, Math.min(4, Math.floor(decimals))) : undefined;
  switch (kind) {
    case "currency_idr":
      return new Intl.NumberFormat("id-ID", {
        style: "currency",
        currency: "IDR",
        minimumFractionDigits: d ?? 0,
        maximumFractionDigits: d ?? 0,
      }).format(value);
    case "percent":
      return new Intl.NumberFormat("en-US", {
        style: "percent",
        minimumFractionDigits: d ?? 1,
        maximumFractionDigits: d ?? 1,
      }).format(value);
    case "compact":
      return new Intl.NumberFormat("en-US", {
        notation: "compact",
        maximumFractionDigits: d ?? 1,
      }).format(value);
    case "number":
      return new Intl.NumberFormat("en-US", {
        minimumFractionDigits: d ?? 0,
        maximumFractionDigits: d ?? 2,
      }).format(value);
    default:
      if (d !== undefined) {
        return new Intl.NumberFormat("en-US", {
          minimumFractionDigits: d,
          maximumFractionDigits: d,
        }).format(value);
      }
      return Number.isInteger(value) ? intFmt.format(value) : numFmt.format(value);
  }
}

export function formatNumber(value: number): string {
  if (!Number.isFinite(value)) return "-";
  return Number.isInteger(value) ? intFmt.format(value) : numFmt.format(value);
}

export function formatCompact(value: number): string {
  if (!Number.isFinite(value)) return "-";
  return compactFmt.format(value);
}

export function formatCell(
  value: CellValue,
  kind: NumberFormatKind = "default",
  decimals?: number
): string {
  if (value === null || value === undefined) return "-";
  if (typeof value === "number") return formatValueWithOptions(value, kind, decimals);
  if (typeof value === "boolean") return value ? "true" : "false";
  return value;
}

export function formatRowCount(n: number): string {
  return intFmt.format(n);
}

export function typeIcon(logicalType: LogicalType): string {
  switch (logicalType) {
    case "integer":
    case "float":
      return "#";
    case "date":
    case "date_time":
      return "📅";
    case "boolean":
      return "✓";
    default:
      return "Abc";
  }
}

export function aggLabel(agg?: Aggregation): string {
  switch (agg) {
    case "sum":
      return "SUM";
    case "avg":
      return "AVG";
    case "count":
      return "COUNT";
    case "count_distinct":
      return "COUNTD";
    case "min":
      return "MIN";
    case "max":
      return "MAX";
    case "median":
      return "MEDIAN";
    default:
      return "";
  }
}

export function datePartLabel(dp?: DateGranularity): string {
  switch (dp) {
    case "year":
      return "YEAR";
    case "quarter":
      return "QTR";
    case "month":
      return "MONTH";
    case "week":
      return "WEEK";
    case "day":
      return "DAY";
    case "hour":
      return "HOUR";
    default:
      return "";
  }
}

export function shelfItemLabel(item: ShelfItem): string {
  if (item.alias) return item.alias;
  if (item.role === "measure" && item.agg && item.agg !== "none") {
    return `${aggLabel(item.agg)}(${item.field})`;
  }
  if (item.date_part) {
    return `${datePartLabel(item.date_part)}(${item.field})`;
  }
  return item.field;
}

export function shelfOutputName(item: ShelfItem, aggregated = true): string {
  if (item.alias) return item.alias;
  if (aggregated && item.role === "measure") {
    const agg = item.agg ?? "sum";
    if (agg !== "none") {
      const map: Record<string, string> = {
        sum: "SUM",
        avg: "AVG",
        count: "COUNT",
        count_distinct: "COUNTD",
        min: "MIN",
        max: "MAX",
        median: "MEDIAN",
      };
      return `${map[agg]}(${item.field})`;
    }
  }
  if (item.date_part) {
    const map: Record<string, string> = {
      year: "YEAR",
      quarter: "QUARTER",
      month: "MONTH",
      week: "WEEK",
      day: "DAY",
      hour: "HOUR",
    };
    return `${map[item.date_part]}(${item.field})`;
  }
  return item.field;
}

export function makeRequestId(): string {
  return `q_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`;
}
