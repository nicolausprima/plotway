import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppInfo,
  CalcFieldSpec,
  CsvImportOptions,
  CsvPreview,
  DatasetMeta,
  ErrorCode,
  IpcError,
  JoinKind,
  ProjectFile,
  TablePage,
  VizResult,
  VizSpec,
} from "./types";

function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function formatIpcError(err: unknown): {
  code?: ErrorCode;
  message: string;
  detail?: string;
} {
  if (typeof err === "object" && err !== null && "message" in err) {
    const e = err as IpcError;
    return { code: e.code, message: String(e.message), detail: e.detail };
  }
  return { message: err instanceof Error ? err.message : String(err) };
}

export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauri()) {
    return {
      name: "Plotway",
      version: "0.5.1",
      polars_version: "0.46",
      os: "browser-preview",
      supported_formats: ["csv", "tsv", "json", "ndjson", "parquet", "xlsx", "xls", "xlsm"],
    };
  }
  return invoke<AppInfo>("get_app_info");
}

export async function pickDataFile(): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await open({
    multiple: false,
    filters: [
      {
        name: "Data Files",
        extensions: ["csv", "tsv", "json", "ndjson", "jsonl", "xlsx", "xls", "xlsm", "parquet", "pq"],
      },
    ],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickDataFiles(): Promise<string[]> {
  if (!isTauri()) return [];
  const selected = await open({
    multiple: true,
    filters: [
      {
        name: "Data Files",
        extensions: ["csv", "tsv", "json", "ndjson", "jsonl", "xlsx", "xls", "xlsm", "parquet", "pq"],
      },
    ],
  });
  if (Array.isArray(selected)) return selected;
  if (typeof selected === "string") return [selected];
  return [];
}

export async function previewCsvImport(
  path: string,
  options?: CsvImportOptions
): Promise<CsvPreview> {
  return invoke<CsvPreview>("preview_csv_import", { path, options });
}

export async function loadCsvWithOptions(
  path: string,
  options: CsvImportOptions
): Promise<DatasetMeta> {
  return invoke<DatasetMeta>("load_csv_with_options", { path, options });
}

export async function pickProjectOpenFile(): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await open({
    multiple: false,
    filters: [{ name: "Plotway Project", extensions: ["plotway", "tabrust", "json"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickProjectSaveFile(defaultName = "workspace.plotway"): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await save({
    defaultPath: defaultName,
    filters: [{ name: "Plotway Project", extensions: ["plotway"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function loadDataset(path: string, format?: string): Promise<DatasetMeta> {
  return invoke<DatasetMeta>("load_dataset", { path, format });
}

export async function listDatasets(): Promise<DatasetMeta[]> {
  if (!isTauri()) return [];
  return invoke<DatasetMeta[]>("list_datasets");
}

export async function removeDataset(datasetId: string): Promise<boolean> {
  return invoke<boolean>("remove_dataset", { datasetId });
}

export async function previewDataset(
  datasetId: string,
  offset = 0,
  limit = 100
): Promise<TablePage> {
  return invoke<TablePage>("preview_dataset", { datasetId, offset, limit });
}

export async function cacheDatasetParquet(datasetId: string): Promise<DatasetMeta> {
  return invoke<DatasetMeta>("cache_dataset_parquet", { datasetId });
}

export async function executeViz(requestId: string, spec: VizSpec): Promise<VizResult> {
  return invoke<VizResult>("execute_viz", { requestId, spec });
}

export async function queryTablePage(
  requestId: string,
  spec: VizSpec,
  offset: number,
  limit: number
): Promise<TablePage> {
  return invoke<TablePage>("query_table_page", { requestId, spec, offset, limit });
}

export async function getFieldValues(
  datasetId: string,
  field: string,
  search?: string,
  limit = 200
): Promise<string[]> {
  return invoke<string[]>("get_field_values", { datasetId, field, search, limit });
}

export async function cancelQuery(requestId: string): Promise<boolean> {
  return invoke<boolean>("cancel_query", { requestId });
}

export async function saveProject(path: string, project: ProjectFile): Promise<void> {
  return invoke<void>("save_project", { path, project });
}

export async function loadProject(path: string): Promise<ProjectFile> {
  return invoke<ProjectFile>("load_project", { path });
}

export async function saveAutosave(project: ProjectFile): Promise<void> {
  if (!isTauri()) return;
  return invoke<void>("save_autosave", { project });
}

export async function loadAutosave(): Promise<ProjectFile | null> {
  if (!isTauri()) return null;
  return invoke<ProjectFile | null>("load_autosave");
}

export async function clearAutosave(): Promise<void> {
  if (!isTauri()) return;
  return invoke<void>("clear_autosave");
}

export async function pickExportFile(
  defaultName: string,
  extension: "csv" | "parquet" | "png" | "svg" | "pwviz"
): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await save({
    defaultPath: defaultName,
    filters: [{ name: extension === "pwviz" ? "Plotway Viz Template" : extension.toUpperCase(), extensions: [extension] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickVizTemplateOpenFile(): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await open({
    multiple: false,
    filters: [{ name: "Plotway Viz Template", extensions: ["pwviz", "json"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function readTextFile(path: string): Promise<string> {
  return invoke<string>("read_text_file", { path });
}

export async function exportData(
  path: string,
  format: "csv" | "parquet",
  spec: VizSpec
): Promise<void> {
  return invoke<void>("export_data", { path, format, spec });
}

export async function saveTextFile(path: string, content: string): Promise<void> {
  return invoke<void>("save_text_file", { path, content });
}

export async function saveBinaryBase64(path: string, dataUrl: string): Promise<void> {
  return invoke<void>("save_binary_base64", { path, dataUrl });
}

export async function validateCalcField(
  datasetId: string,
  name: string,
  expression: string,
  existingCalcs?: CalcFieldSpec[]
): Promise<void> {
  return invoke<void>("validate_calc_field", {
    datasetId,
    name,
    expression,
    existingCalcs,
  });
}

export async function createJoinDataset(
  leftId: string,
  rightId: string,
  leftKey: string,
  rightKey: string,
  kind: JoinKind,
  name: string
): Promise<DatasetMeta> {
  return invoke<DatasetMeta>("create_join_dataset", {
    leftId,
    rightId,
    leftKey,
    rightKey,
    kind,
    name,
  });
}

export async function getEnabledDbDrivers(): Promise<string[]> {
  if (!isTauri()) return [];
  return invoke<string[]>("get_enabled_db_drivers");
}

export async function testDbConnection(
  driver: string,
  connection: string,
  sql: string
): Promise<string> {
  return invoke<string>("test_db_connection", { driver, connection, sql });
}

export async function loadDbQuery(
  driver: string,
  connection: string,
  sql: string
): Promise<DatasetMeta> {
  return invoke<DatasetMeta>("load_db_query", { driver, connection, sql });
}

export interface McpSetupInfo {
  found: boolean;
  command_path: string;
  default_allow_dir: string;
}

export async function getMcpSetupInfo(): Promise<McpSetupInfo> {
  if (!isTauri()) {
    return {
      found: false,
      command_path: "plotway-mcp.exe",
      default_allow_dir: "",
    };
  }
  return invoke<McpSetupInfo>("get_mcp_setup_info");
}

export interface AgentLiveEvent {
  status: string;
  activity: string;
  detail?: string | null;
  timestamp_ms: number;
}

export interface AgentLiveState {
  session_id?: string | null;
  seq: number;
  status: string;
  activity: string;
  updated_at_ms: number;
  active_project_path?: string | null;
  recent_events: AgentLiveEvent[];
}

export async function pollAgentLiveState(): Promise<AgentLiveState | null> {
  if (!isTauri()) return null;
  return invoke<AgentLiveState | null>("poll_agent_live_state");
}

export async function pickDirectory(): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await open({ directory: true, multiple: false });
  return typeof selected === "string" ? selected : null;
}

export async function openExternalUrl(url: string): Promise<void> {
  if (!isTauri()) {
    const lower = url.toLowerCase();
    const safe =
      url.startsWith("https://github.com/nicolausprima/plotway/") &&
      !lower.includes("..") &&
      !lower.includes("%2e") &&
      !lower.includes("%2f") &&
      !url.includes("\\");
    if (!safe) return;
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  return invoke<void>("open_external_url", { url });
}

export async function downloadAndInstallUpdate(
  url: string,
  expectedSha256?: string
): Promise<void> {
  return invoke<void>("download_and_install_update", {
    url,
    ...(expectedSha256 ? { expectedSha256 } : {}),
  });
}

export async function loadSampleDataset(): Promise<DatasetMeta> {
  return invoke<DatasetMeta>("load_sample_dataset");
}
