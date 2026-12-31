export type ErrorCode =
  | "FILE_NOT_FOUND"
  | "UNSUPPORTED_FORMAT"
  | "SCHEMA_ERROR"
  | "QUERY_ERROR"
  | "QUERY_CANCELLED"
  | "CONNECTOR_ERROR"
  | "IO_ERROR"
  | "VALIDATION_ERROR";

export interface IpcError {
  code: ErrorCode;
  message: string;
  detail?: string;
}

export interface AppInfo {
  name: string;
  version: string;
  polars_version: string;
  os: string;
  supported_formats: string[];
}

export type LogicalType =
  | "string"
  | "integer"
  | "float"
  | "boolean"
  | "date"
  | "date_time";

export type FieldRole = "dimension" | "measure";

export interface FieldSchema {
  name: string;
  logical_type: LogicalType;
  role: FieldRole;
  nullable: boolean;
}

export interface DatasetMeta {
  id: string;
  name: string;
  path: string;
  source_format: string;
  row_count: number;
  fields: FieldSchema[];
}

export interface ColumnMeta {
  name: string;
  logical_type: LogicalType;
  role: FieldRole;
}

export type CellValue = string | number | boolean | null;

export type ChartType =
  | "auto"
  | "bar"
  | "column"
  | "bar_stacked"
  | "line"
  | "area"
  | "scatter"
  | "pie"
  | "donut"
  | "heatmap"
  | "pivot"
  | "table"
  | "kpi"
  | "map"
  | "vega_lite";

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

export type TableCalc =
  | "none"
  | "percent_of_total"
  | "running_total"
  | "diff_prev";

export interface ShelfItem {
  field: string;
  role: FieldRole;
  agg?: Aggregation;
  date_part?: DateGranularity;
  table_calc?: TableCalc;
  alias?: string;
}

export interface MarksSpec {
  color?: ShelfItem;
  size?: ShelfItem;
  label?: ShelfItem;
  tooltip?: ShelfItem[];
}

export type FilterSpec =
  | { kind: "in"; field: string; values: string[]; exclude?: boolean; date_part?: DateGranularity }
  | { kind: "range"; field: string; min?: number; max?: number }
  | { kind: "date_range"; field: string; start?: string; end?: string }
  | { kind: "not_null"; field: string };

export interface SortSpec {
  field: string;
  direction: "asc" | "desc";
}

export type NumberFormatKind =
  | "default"
  | "number"
  | "currency_idr"
  | "percent"
  | "compact";

export interface TextStyle {
  font_family?: "sans" | "serif" | "mono";
  font_size?: number;
  color?: string;
  align?: "left" | "center" | "right";
  bold?: boolean;
  italic?: boolean;
}

export interface VizOptions {
  normalize_stack?: boolean;
  orientation?: string;
  vega_spec_json?: string;
  number_format?: NumberFormatKind;
  decimals?: number;
  title_style?: TextStyle;
  metric_labels?: Record<string, string>;
  background_color?: string;
  show_legend?: boolean;
  legend_position?: "top" | "bottom" | "left" | "right";
  show_gridlines?: boolean;
  show_axis_lines?: boolean;
  color_palette?: string;
  dual_axis?: boolean;
  show_avg_line?: boolean;
  show_trendline?: boolean;
  target_value?: number;
  show_kpi_delta?: boolean;
  drill_levels?: string[];
}

export interface CalcFieldSpec {
  name: string;
  expression: string;
  role: FieldRole;
}

export type JoinKind = "inner" | "left" | "right" | "full";

export interface VizSpec {
  version: number;
  dataset_id: string;
  chart_type: ChartType;
  columns: ShelfItem[];
  rows: ShelfItem[];
  marks: MarksSpec;
  filters: FilterSpec[];
  sort: SortSpec[];
  limit?: number;
  calculated_fields?: CalcFieldSpec[];
  options?: VizOptions;
}

export interface VizResult {
  columns: ColumnMeta[];
  rows: CellValue[][];
  elapsed_ms: number;
  source_rows: number;
  returned_rows: number;
  truncated: boolean;
  effective_chart: ChartType;
}

export interface TablePage {
  columns: ColumnMeta[];
  rows: CellValue[][];
  offset: number;
  limit: number;
  total_rows: number;
  elapsed_ms: number;
}

export interface ProjectDatasetRef {
  id: string;
  path: string;
  format: string;
  driver?: string;
  query?: string;
  csv_options?: CsvImportOptions;
}

export interface ProjectSheet {
  id: string;
  name: string;
  spec: VizSpec;
}

export interface ProjectDashWidget {
  id: string;
  kind: "sheet" | "text" | "divider" | "blank";
  sheet_id?: string;
  text?: string;
  text_style?: TextStyle;
  bg_color?: string;
  border_color?: string;
  show_border?: boolean;
  col_span: number;
  height_px: number;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface ProjectDashboard {
  layout_mode: "tiled" | "floating";
  size_mode: "auto" | "1280x720" | "1600x900" | "1120x790";
  show_title: boolean;
  title: string;
  title_style?: TextStyle;
  bg_color?: string;
  widgets: ProjectDashWidget[];
}

export interface PlotwayVizTemplate {
  format: "plotway_viz";
  version: 1;
  name: string;
  spec: VizSpec;
}

export interface CsvImportOptions {
  delimiter?: string;
  has_header?: boolean;
  encoding?: string;
}

export interface CsvPreview {
  columns: string[];
  rows: string[][];
  detected_delimiter: string;
}

export interface ProjectJoinDef {
  id: string;
  name: string;
  left_id: string;
  right_id: string;
  left_key: string;
  right_key: string;
  kind: JoinKind;
}

export interface ProjectFile {
  version?: number;
  name: string;
  datasets: ProjectDatasetRef[];
  joins?: ProjectJoinDef[];
  sheets: ProjectSheet[];
  active_sheet_id: string;
  dashboard?: ProjectDashboard;
}

export function createEmptySpec(datasetId = ""): VizSpec {
  return {
    version: 1,
    dataset_id: datasetId,
    chart_type: "auto",
    columns: [],
    rows: [],
    marks: {},
    filters: [],
    sort: [],
    calculated_fields: [],
  };
}
