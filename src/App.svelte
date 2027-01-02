<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import {
    cacheDatasetParquet,
    cancelQuery,
    clearAutosave,
    createJoinDataset,
    downloadAndInstallUpdate,
    executeViz,
    exportData,
    formatIpcError,
    getAppInfo,
    listDatasets,
    loadAutosave,
    loadCsvWithOptions,
    loadDataset,
    loadDbQuery,
    loadProject,
    loadSampleDataset,
    openExternalUrl,
    pickDataFiles,
    pickExportFile,
    pickProjectOpenFile,
    pickProjectSaveFile,
    pickVizTemplateOpenFile,
    pollAgentLiveState,
    previewDataset,
    queryTablePage,
    readTextFile,
    removeDataset,
    saveAutosave,
    saveBinaryBase64,
    saveProject,
    saveTextFile,
    type AgentLiveState,
  } from "./lib/ipc";
  import {
    createEmptySpec,
    type CalcFieldSpec,
    type ChartType,
    type CsvImportOptions,
    type DatasetMeta,
    type DateGranularity,
    type FieldSchema,
    type FilterSpec,
    type NumberFormatKind,
    type PlotwayVizTemplate,
    type ProjectDashboard,
    type ProjectFile,
    type ProjectJoinDef,
    type ShelfItem,
    type TablePage,
    type VizResult,
    type VizSpec,
  } from "./lib/types";
  import { formatRowCount, makeRequestId, shelfOutputName } from "./lib/utils/format";
  import {
    beginPointerDrag,
    registerDropHandler,
    subscribePointerDrag,
    type DragPayload,
    type DropZoneId,
    type PointerDragSnapshot,
  } from "./lib/utils/dnd";
  import { COLOR_PALETTES } from "./lib/charts/adapter";
  import { checkForUpdate, type UpdateInfo } from "./lib/utils/updater";
  import {
    clearRecentFiles,
    loadRecentFiles,
    pushRecentFile,
    type RecentFileEntry,
  } from "./lib/utils/recent";
  import ChartCanvas from "./components/ChartCanvas.svelte";
  import DashboardGrid from "./components/DashboardGrid.svelte";
  import DataPane from "./components/DataPane.svelte";
  import FilterModal from "./components/FilterModal.svelte";
  import GuidedTour from "./components/GuidedTour.svelte";
  import Icon from "./components/Icon.svelte";
  import ShelfBar from "./components/ShelfBar.svelte";
  import WelcomeScreen from "./components/WelcomeScreen.svelte";
  import CalcFieldModal from "./components/modals/CalcFieldModal.svelte";
  import CsvImportModal from "./components/modals/CsvImportModal.svelte";
  import DbConnectModal from "./components/modals/DbConnectModal.svelte";
  import McpSetupModal from "./components/modals/McpSetupModal.svelte";
  import JoinModal from "./components/modals/JoinModal.svelte";

  interface SheetState {
    id: string;
    name: string;
    spec: VizSpec;
  }

  const DB_FORMATS = new Set(["sqlite", "postgres", "mysql"]);

  let datasets = $state<DatasetMeta[]>([]);
  let datasetQueries = $state<Record<string, string>>({});
  let datasetJoins = $state<Record<string, ProjectJoinDef>>({});
  let datasetCsvOptions = $state<Record<string, CsvImportOptions>>({});
  let activeDatasetId = $state("");

  // Multi-sheet + Dashboard state
  let sheets = $state<SheetState[]>([
    { id: "sheet_1", name: "Sheet 1", spec: createEmptySpec("") },
  ]);
  let activeTab = $state<string>("sheet_1"); // sheet id or "__dashboard__"
  let crossFilter = $state<{ field: string; value: string; date_part?: DateGranularity } | null>(null);
  let savedDashboard = $state<ProjectDashboard | undefined>(undefined);
  let dashboardEpoch = $state(0);

  const isDashboard = $derived(activeTab === "__dashboard__");
  const activeSheet = $derived(
    sheets.find((s) => s.id === activeTab) ?? sheets[0]
  );

  let spec = $state<VizSpec>(createEmptySpec(""));

  // Undo/redo stacks
  let undoStack = $state<VizSpec[]>([]);
  let redoStack = $state<VizSpec[]>([]);

  // Query state
  let vizResult = $state<VizResult | null>(null);
  let tablePage = $state<TablePage | null>(null);
  let loading = $state(false);
  let queryError = $state<{ message: string; detail?: string } | null>(null);
  let activeRequestId = $state<string | null>(null);
  let queryTimer: ReturnType<typeof setTimeout> | null = null;
  let canvasRef = $state<{
    exportChartUrl: (t: "png" | "svg") => string | null;
    exportViewCsv: () => string | null;
  } | null>(null);

  // UI & Modal state
  let inspectorOpen = $state(true);
  let isFullscreen = $state(false);
  let exportMenuOpen = $state(false);
  let tabMenu = $state<{ sheetId: string; x: number; y: number } | null>(null);
  let appMenu = $state<{ x: number; y: number } | null>(null);
  let filterModalField = $state<FieldSchema | null>(null);
  let showCalcModal = $state(false);
  let showJoinModal = $state(false);
  let showDbModal = $state(false);
  let showMcpModal = $state(false);
  let agentLive = $state<AgentLiveState | null>(null);
  let showAgentLog = $state(false);
  let lastAgentSeq = -1;
  let lastAgentSessionId = "";
  let lastAgentProjectPath = "";
  let pendingAiProjectPath = $state<string | null>(null);
  let agentPollTimer: ReturnType<typeof setInterval> | null = null;
  let showLegendModal = $state(false);
  let legendModalEl = $state<HTMLDivElement | null>(null);
  let confirmModal = $state<{
    title: string;
    message: string;
    confirmLabel: string;
    resolve: (ok: boolean) => void;
  } | null>(null);
  let confirmCancelBtnEl = $state<HTMLButtonElement | null>(null);
  let renameTargetId = $state<string | null>(null);
  let renameDraft = $state("");
  let renameInputEl = $state<HTMLInputElement | null>(null);

  function requestConfirm(
    title: string,
    message: string,
    confirmLabel = "Replace Workspace"
  ): Promise<boolean> {
    return new Promise((resolve) => {
      if (confirmModal) confirmModal.resolve(false);
      confirmModal = { title, message, confirmLabel, resolve };
      queueMicrotask(() => {
        confirmCancelBtnEl?.focus();
      });
    });
  }

  function settleConfirm(ok: boolean) {
    if (!confirmModal) return;
    const res = confirmModal.resolve;
    confirmModal = null;
    res(ok);
  }

  function openLegendModal() {
    showLegendModal = true;
    queueMicrotask(() => {
      const firstInput = legendModalEl?.querySelector<HTMLInputElement>("input");
      if (firstInput) firstInput.focus();
      else legendModalEl?.focus();
    });
  }
  let toast = $state<string | null>(null);
  let updateInfo = $state<UpdateInfo | null>(null);
  let updatingApp = $state(false);
  let updatePercent = $state<number | null>(null);
  let showWelcome = $state(true);
  let loadingSample = $state(false);
  let showTour = $state(false);
  let pendingAutosave = $state<ProjectFile | null>(null);
  let csvImportPaths = $state<string[] | null>(null);
  let autosaveTimer: ReturnType<typeof setTimeout> | null = null;
  let startupComplete = false;
  let recentFiles = $state<RecentFileEntry[]>(loadRecentFiles());
  let drillTrail = $state<Array<{ field: string; value: string; date_part?: DateGranularity }>>([]);
  let dragSnap = $state<PointerDragSnapshot>({
    active: false,
    payload: null,
    x: 0,
    y: 0,
    hoverZone: null,
  });
  let sortField = $state("");
  let sortDir = $state<"asc" | "desc">("desc");
  let topN = $state<string | number>("");

  const activeDataset = $derived(
    datasets.find((d) => d.id === activeDatasetId) ?? null
  );

  // Expose calculated fields inside DataPane view
  const datasetsWithCalcs = $derived.by(() => {
    const calcs = spec.calculated_fields ?? [];
    if (calcs.length === 0) return datasets;
    return datasets.map((ds) => {
      if (ds.id !== activeDatasetId) return ds;
      const existing = new Set(ds.fields.map((f) => f.name));
      const extras: FieldSchema[] = calcs
        .filter((c) => !existing.has(c.name))
        .map((c) => ({
          name: c.name,
          logical_type: c.role === "measure" ? "float" : "string",
          role: c.role,
          nullable: true,
        }));
      return { ...ds, fields: [...ds.fields, ...extras] };
    });
  });

  function computeSortFields(targetSpec: VizSpec): string[] {
    const items = [...targetSpec.columns, ...targetSpec.rows];
    if (targetSpec.marks.color) items.push(targetSpec.marks.color);
    if (targetSpec.marks.size) items.push(targetSpec.marks.size);
    const agg =
      targetSpec.chart_type !== "table" ||
      items.some((i) => i.role === "measure" && i.agg && i.agg !== "none");
    return [...new Set(items.map((i) => shelfOutputName(i, agg)))];
  }

  const availableSortFields = $derived(computeSortFields(spec));

  function pruneStaleSortField(targetSpec?: VizSpec) {
    const fields = targetSpec ? computeSortFields(targetSpec) : availableSortFields;
    if (sortField && !fields.includes(sortField)) {
      sortField = "";
    }
    if (targetSpec?.sort?.length) {
      targetSpec.sort = targetSpec.sort.filter((s) => fields.includes(s.field));
    }
  }

  const chartOptions: { id: ChartType; label: string }[] = [
    { id: "auto", label: "Auto" },
    { id: "column", label: "Column" },
    { id: "bar", label: "Bar" },
    { id: "bar_stacked", label: "Stacked" },
    { id: "line", label: "Line" },
    { id: "area", label: "Area" },
    { id: "scatter", label: "Scatter" },
    { id: "pie", label: "Pie" },
    { id: "donut", label: "Donut" },
    { id: "heatmap", label: "Heatmap" },
    { id: "pivot", label: "Pivot" },
    { id: "map", label: "Map" },
    { id: "table", label: "Table" },
    { id: "kpi", label: "KPI" },
  ];

  function cloneSpec(s: VizSpec): VizSpec {
    return JSON.parse(JSON.stringify(s)) as VizSpec;
  }

  function showToast(msg: string, durationMs = 3000) {
    toast = msg;
    setTimeout(() => {
      if (toast === msg) toast = null;
    }, durationMs);
  }

  function scheduleAutosave() {
    if (!startupComplete || showWelcome || datasets.length === 0) return;
    if (autosaveTimer) clearTimeout(autosaveTimer);
    autosaveTimer = setTimeout(() => {
      autosaveTimer = null;
      if (datasets.length === 0) return;
      saveAutosave(buildProjectFile()).catch(() => {});
    }, 2500);
  }

  function syncActiveSheet(nextSpec: VizSpec) {
    if (isDashboard) return;
    sheets = sheets.map((s) =>
      s.id === activeTab ? { ...s, spec: cloneSpec(nextSpec) } : s
    );
    scheduleAutosave();
  }

  function commitSpec(next: VizSpec, recordHistory = true) {
    if (recordHistory) {
      undoStack = [...undoStack.slice(-39), cloneSpec(spec)];
      redoStack = [];
    }
    spec = next;
    syncActiveSheet(next);
    scheduleQuery();
  }

  function commitStyleSpec(next: VizSpec, recordHistory = true) {
    if (recordHistory) {
      undoStack = [...undoStack.slice(-39), cloneSpec(spec)];
      redoStack = [];
    }
    spec = next;
    syncActiveSheet(next);
  }

  function switchChartType(chartType: ChartType) {
    const next = { ...cloneSpec(spec), chart_type: chartType };
    const backendCharts = new Set<ChartType>(["table", "pivot", "heatmap"]);
    const needsRequery =
      !vizResult ||
      backendCharts.has(spec.chart_type) ||
      backendCharts.has(chartType) ||
      (vizResult.effective_chart === "table" && chartType !== "table");

    const current = vizResult;
    if (needsRequery || chartType === "auto" || !current) {
      commitSpec(next);
      return;
    }

    commitStyleSpec(next);
    vizResult = { ...current, effective_chart: chartType };
  }

  function currentSortLimit() {
    const topNStr = String(topN ?? "").trim();
    const topNNum = topNStr !== "" ? Number(topNStr) : NaN;
    const limitVal =
      Number.isFinite(topNNum) && topNNum > 0 ? Math.floor(topNNum) : undefined;
    return {
      sort: sortField ? [{ field: sortField, direction: sortDir }] : [],
      limit: limitVal,
    };
  }

  function applySortLimit(delay = 0) {
    const next = cloneSpec(spec);
    const { sort, limit } = currentSortLimit();
    next.sort = sort;
    next.limit = limit;
    spec = next;
    syncActiveSheet(next);
    scheduleQuery(delay);
  }

  function switchToSheet(id: string) {
    if (id === "__dashboard__") {
      activeTab = "__dashboard__";
      drillTrail = [];
      scheduleAutosave();
      return;
    }
    const target = sheets.find((s) => s.id === id);
    if (!target) return;
    activeTab = target.id;
    drillTrail = [];
    spec = cloneSpec(target.spec);
    sortField = target.spec.sort?.[0]?.field ?? "";
    sortDir = target.spec.sort?.[0]?.direction ?? "desc";
    topN = target.spec.limit !== undefined ? String(target.spec.limit) : "";
    pruneStaleSortField(spec);
    if (target.spec.dataset_id) {
      activeDatasetId = target.spec.dataset_id;
    }
    undoStack = [];
    redoStack = [];
    scheduleAutosave();
    scheduleQuery(0);
  }

  function addSheet() {
    const idx = sheets.length + 1;
    const id = `sheet_${Date.now()}`;
    const newSheet: SheetState = {
      id,
      name: `Sheet ${idx}`,
      spec: createEmptySpec(activeDatasetId),
    };
    sheets = [...sheets, newSheet];
    switchToSheet(id);
    scheduleAutosave();
  }

  function removeSheet(id: string) {
    tabMenu = null;
    if (sheets.length <= 1) return;
    sheets = sheets.filter((s) => s.id !== id);
    if (activeTab === id) {
      switchToSheet(sheets[0].id);
    }
    scheduleAutosave();
  }

  function duplicateSheet(id: string) {
    tabMenu = null;
    const src = sheets.find((s) => s.id === id);
    if (!src) return;
    const newId = `sheet_${Date.now()}`;
    const copy: SheetState = {
      id: newId,
      name: `${src.name} (copy)`,
      spec: cloneSpec(src.spec),
    };
    const idx = sheets.findIndex((s) => s.id === id);
    const next = [...sheets];
    next.splice(idx + 1, 0, copy);
    sheets = next;
    switchToSheet(newId);
    scheduleAutosave();
    showToast(`Duplicate created: ${copy.name}`);
  }

  function renameSheetPrompt(id: string) {
    tabMenu = null;
    const target = sheets.find((s) => s.id === id);
    if (!target) return;
    renameTargetId = id;
    renameDraft = target.name;
    queueMicrotask(() => {
      renameInputEl?.focus();
      renameInputEl?.select();
    });
  }

  function submitRenameSheet() {
    if (!renameTargetId) return;
    const trimmed = renameDraft.trim();
    if (!trimmed) return;
    sheets = sheets.map((s) =>
      s.id === renameTargetId ? { ...s, name: trimmed } : s
    );
    renameTargetId = null;
    scheduleAutosave();
  }

  function cancelRenameSheet() {
    renameTargetId = null;
  }

  function openTabMenu(e: MouseEvent, sheetId: string) {
    e.preventDefault();
    e.stopPropagation();
    appMenu = null;
    tabMenu = {
      sheetId,
      x: Math.min(e.clientX, window.innerWidth - 170),
      y: Math.max(8, e.clientY - 110),
    };
  }

  function openAppMenu(e: MouseEvent) {
    const target = e.target as HTMLElement | null;
    if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) {
      return;
    }
    e.preventDefault();
    tabMenu = null;
    appMenu = {
      x: Math.min(e.clientX, window.innerWidth - 210),
      y: Math.min(e.clientY, window.innerHeight - 310),
    };
  }

  function updateVizOption(patch: Partial<NonNullable<VizSpec["options"]>>) {
    const next = cloneSpec(spec);
    next.options = { ...(next.options ?? {}), ...patch };
    commitStyleSpec(next);
  }

  function undo() {
    if (undoStack.length === 0) return;
    const prev = undoStack[undoStack.length - 1];
    undoStack = undoStack.slice(0, -1);
    redoStack = [...redoStack, cloneSpec(spec)];
    spec = prev;
    syncActiveSheet(prev);
    scheduleQuery();
  }

  function redo() {
    if (redoStack.length === 0) return;
    const next = redoStack[redoStack.length - 1];
    redoStack = redoStack.slice(0, -1);
    undoStack = [...undoStack, cloneSpec(spec)];
    spec = next;
    syncActiveSheet(next);
    scheduleQuery();
  }

  function scheduleQuery(delay = 110) {
    if (isDashboard) return;
    if (queryTimer) clearTimeout(queryTimer);
    queryTimer = setTimeout(() => {
      runQuery(0);
    }, delay);
  }

  async function runQuery(tableOffset = 0) {
    if (!activeDatasetId || isDashboard) {
      vizResult = null;
      tablePage = null;
      return;
    }

    const hasShelfItems =
      spec.columns.length > 0 ||
      spec.rows.length > 0 ||
      !!spec.marks.color ||
      !!spec.marks.size ||
      !!spec.marks.label;

    if (!hasShelfItems) {
      vizResult = null;
      queryError = null;
      if (spec.chart_type === "table") {
        loading = true;
        try {
          tablePage = await previewDataset(activeDatasetId, tableOffset, 100);
        } catch (err) {
          queryError = formatIpcError(err);
        } finally {
          loading = false;
        }
      } else {
        tablePage = null;
      }
      return;
    }

    if (activeRequestId) {
      cancelQuery(activeRequestId).catch(() => {});
    }

    const reqId = makeRequestId();
    activeRequestId = reqId;
    loading = true;
    queryError = null;

    try {
      const { sort, limit: limitVal } = currentSortLimit();

      const effectiveSpec: VizSpec = {
        ...cloneSpec(spec),
        dataset_id: activeDatasetId,
        sort,
        limit: limitVal,
      };
      spec = { ...spec, sort, limit: limitVal };
      syncActiveSheet(spec);

      if (effectiveSpec.chart_type === "table") {
        const page = await queryTablePage(reqId, effectiveSpec, tableOffset, 100);
        if (activeRequestId !== reqId) return;
        tablePage = page;
        vizResult = null;
      } else {
        const res = await executeViz(reqId, effectiveSpec);
        if (activeRequestId !== reqId) return;
        vizResult = res;
        if (res.effective_chart === "table") {
          tablePage = await queryTablePage(
            reqId,
            { ...effectiveSpec, chart_type: "table" },
            tableOffset,
            100
          );
        } else {
          tablePage = null;
        }
      }
    } catch (err) {
      if (activeRequestId !== reqId) return;
      const formatted = formatIpcError(err);
      if (
        formatted.code === "QUERY_CANCELLED" ||
        formatted.message.toLowerCase().includes("cancelled")
      ) {
        return;
      }
      queryError = formatted;
    } finally {
      if (activeRequestId === reqId) {
        loading = false;
        activeRequestId = null;
      }
    }
  }

  async function handleCancel() {
    if (!activeRequestId) return;
    await cancelQuery(activeRequestId);
    loading = false;
    activeRequestId = null;
    showToast("Query cancelled");
  }

  function isCsvOrTsv(path: string): boolean {
    const low = path.toLowerCase();
    return low.endsWith(".csv") || low.endsWith(".tsv");
  }

  function applyImportedDatasets(metas: DatasetMeta[], resetWorkspace: boolean) {
    if (metas.length === 0) return;
    pendingAutosave = null;
    const last = metas[metas.length - 1];
    const next = createEmptySpec(last.id);
    if (resetWorkspace) {
      datasets = metas;
      datasetQueries = {};
      datasetJoins = {};
      datasetCsvOptions = {};
      activeDatasetId = last.id;
      sheets = [{ id: "sheet_1", name: "Sheet 1", spec: next }];
      activeTab = "sheet_1";
      savedDashboard = undefined;
      crossFilter = null;
      drillTrail = [];
      sortField = "";
      topN = "";
      vizResult = null;
      tablePage = null;
      undoStack = [];
      redoStack = [];
    } else {
      const incomingIds = new Set(metas.map((m) => m.id));
      datasets = [...datasets.filter((d) => !incomingIds.has(d.id)), ...metas];
      activeDatasetId = last.id;
    }
    showWelcome = false;
    commitSpec(next, false);
    scheduleAutosave();
    if (metas.length === 1) {
      if (last.source_format !== "parquet" && last.row_count >= 250_000) {
        showToast(
          `Loaded ${formatRowCount(last.row_count)} rows. Tip: open Export and select Cache to Parquet for instant reopen.`
        );
      } else {
        showToast(`Loaded: ${last.name} (${formatRowCount(last.row_count)} rows)`);
      }
    } else {
      showToast(`Loaded ${metas.length} datasets (active: ${last.name})`);
    }
  }

  function handleCsvImported(metas: DatasetMeta[]) {
    const fromWelcome = showWelcome;
    const isSampleWorkspace = sheets.some((s) => s.id.startsWith("sample_"));
    for (const m of metas) {
      if (m.path) recentFiles = pushRecentFile(m.path, "data");
    }
    applyImportedDatasets(metas, fromWelcome || isSampleWorkspace);
  }

  async function handleOpenDataFile(explicitPath?: string) {
    try {
      const hasExplicit = typeof explicitPath === "string" && explicitPath.length > 0;
      if (!hasExplicit) {
        const picked = await pickDataFiles();
        if (picked.length === 0) return;
        const csvPaths = picked.filter(isCsvOrTsv);
        const otherPaths = picked.filter((p) => !isCsvOrTsv(p));
        if (otherPaths.length > 0) {
          loading = true;
          queryError = null;
          const fromWelcome = showWelcome;
          const isSampleWorkspace = sheets.some((s) => s.id.startsWith("sample_"));
          const loadedMetas: DatasetMeta[] = [];
          const warnings: string[] = [];
          for (const p of otherPaths) {
            try {
              const meta = await loadDataset(p);
              loadedMetas.push(meta);
              recentFiles = pushRecentFile(p, "data");
            } catch (err) {
              warnings.push(`${p}: ${formatIpcError(err).message}`);
            }
          }
          if (loadedMetas.length > 0) {
            applyImportedDatasets(loadedMetas, fromWelcome || isSampleWorkspace);
          }
          if (warnings.length > 0) {
            queryError = {
              message: "Some files failed to load",
              detail: warnings.join(" | "),
            };
          }
          loading = false;
        }
        if (csvPaths.length > 0) {
          csvImportPaths = csvPaths;
        }
        return;
      }

      loading = true;
      queryError = null;
      const fromWelcome = showWelcome;
      const isSampleWorkspace = sheets.some((s) => s.id.startsWith("sample_"));
      const meta = await loadDataset(explicitPath);
      recentFiles = pushRecentFile(explicitPath, "data");
      applyImportedDatasets([meta], fromWelcome || isSampleWorkspace);
    } catch (err) {
      queryError = formatIpcError(err);
    } finally {
      loading = false;
    }
  }

  async function handleTrySampleData() {
    if (datasets.length > 0) {
      const confirmed = await requestConfirm(
        "Replace Workspace",
        "Loading sample data will replace the current workspace. Continue?"
      );
      if (!confirmed) return;
    }
    try {
      loadingSample = true;
      if (queryTimer) {
        clearTimeout(queryTimer);
        queryTimer = null;
      }
      if (activeRequestId) {
        cancelQuery(activeRequestId).catch(() => {});
        activeRequestId = null;
      }
      undoStack = [];
      redoStack = [];
      crossFilter = null;
      drillTrail = [];
      sortField = "";
      sortDir = "desc";
      topN = "";
      vizResult = null;
      tablePage = null;
      queryError = null;
      datasetQueries = {};
      datasetJoins = {};
      datasetCsvOptions = {};
      savedDashboard = undefined;
      const meta = await loadSampleDataset();
      const isSampleDs = (d: DatasetMeta) =>
        d.id === meta.id ||
        d.path.toLowerCase().includes("sample_retail_sales.csv") ||
        d.name.toLowerCase().includes("sample_retail_sales.csv");
      datasets = [...datasets.filter((d) => !isSampleDs(d)), meta];
      activeDatasetId = meta.id;

      const s1Spec: VizSpec = {
        ...createEmptySpec(meta.id),
        chart_type: "column",
        columns: [{ field: "Region", role: "dimension" }],
        rows: [{ field: "Sales", role: "measure", agg: "sum" }],
        sort: [{ field: "SUM(Sales)", direction: "desc" }],
        options: {
          color_palette: "default",
          show_avg_line: true,
          drill_levels: ["Region", "Category", "Product"],
          number_format: "compact",
          decimals: 1,
        },
      };

      const s2Spec: VizSpec = {
        ...createEmptySpec(meta.id),
        chart_type: "column",
        columns: [{ field: "Category", role: "dimension" }],
        rows: [
          { field: "Sales", role: "measure", agg: "sum" },
          { field: "Profit", role: "measure", agg: "sum" },
        ],
        sort: [{ field: "SUM(Sales)", direction: "desc" }],
        options: {
          color_palette: "ocean",
          dual_axis: true,
          show_legend: true,
          legend_position: "top",
          number_format: "compact",
          decimals: 1,
        },
      };

      const s3Spec: VizSpec = {
        ...createEmptySpec(meta.id),
        chart_type: "line",
        columns: [{ field: "Order Date", role: "dimension", date_part: "month" }],
        rows: [{ field: "Sales", role: "measure", agg: "sum" }],
        sort: [{ field: "MONTH(Order Date)", direction: "asc" }],
        options: {
          color_palette: "forest",
          show_trendline: true,
          show_gridlines: true,
          number_format: "compact",
          decimals: 1,
        },
      };

      sheets = [
        { id: "sample_region", name: "Sales by Region", spec: s1Spec },
        { id: "sample_category", name: "Sales & Profit (Dual Axis)", spec: s2Spec },
        { id: "sample_trend", name: "Monthly Sales Trend", spec: s3Spec },
      ];

      savedDashboard = {
        layout_mode: "tiled",
        size_mode: "auto",
        show_title: true,
        title: "Executive Retail Overview",
        bg_color: "#F7F7F8",
        widgets: [
          {
            id: "w_sample_1",
            kind: "sheet",
            sheet_id: "sample_region",
            col_span: 6,
            height_px: 290,
            x: 16,
            y: 16,
            w: 520,
            h: 290,
          },
          {
            id: "w_sample_2",
            kind: "sheet",
            sheet_id: "sample_category",
            col_span: 6,
            height_px: 290,
            x: 552,
            y: 16,
            w: 520,
            h: 290,
          },
          {
            id: "w_sample_3",
            kind: "sheet",
            sheet_id: "sample_trend",
            col_span: 12,
            height_px: 300,
            x: 16,
            y: 322,
            w: 1056,
            h: 300,
          },
        ],
      };

      showWelcome = false;
      pendingAutosave = null;
      dashboardEpoch += 1;
      activeTab = "__dashboard__";
      spec = cloneSpec(s1Spec);
      scheduleAutosave();
      showToast("Sample retail dashboard ready (500 rows, 3 sheets)");
    } catch (err) {
      queryError = formatIpcError(err);
    } finally {
      loadingSample = false;
    }
  }

  function handleOpenRecent(entry: RecentFileEntry) {
    if (entry.kind === "project") {
      handleLoadProject(entry.path);
    } else {
      handleOpenDataFile(entry.path);
    }
  }

  function handleDrillPointClick(field: string, value: string, datePart?: DateGranularity) {
    const levels = spec.options?.drill_levels;
    if (!levels || levels.length < 2) return;
    const currentIdx = levels.indexOf(field);
    if (currentIdx < 0 || currentIdx >= levels.length - 1) return;
    const nextField = levels[currentIdx + 1];
    const next = cloneSpec(spec);
    const filterItem: FilterSpec = datePart
      ? { kind: "in", field, values: [value], date_part: datePart }
      : { kind: "in", field, values: [value] };
    next.filters = [
      ...next.filters.filter((f) => f.field !== field),
      filterItem,
    ];
    next.columns = next.columns.map((c) =>
      c.field === field ? { ...c, field: nextField, date_part: undefined } : c
    );
    drillTrail = [
      ...drillTrail,
      datePart ? { field, value, date_part: datePart } : { field, value },
    ];
    commitSpec(next);
  }

  function handleDrillUp(depth: number) {
    const levels = spec.options?.drill_levels;
    if (!levels || levels.length === 0) return;
    const targetTrail = drillTrail.slice(0, depth);
    const removed = drillTrail.slice(depth);
    const removedFields = new Set(removed.map((r) => r.field));
    const restoreEntry = removed[0];
    const restoreField = restoreEntry?.field ?? levels[0];
    const restoreDatePart = restoreEntry?.date_part;
    const prevField = spec.columns.find((c) => c.role === "dimension")?.field;
    const next = cloneSpec(spec);
    next.filters = next.filters.filter((f) => !removedFields.has(f.field));
    if (prevField && restoreField) {
      next.columns = next.columns.map((c) =>
        c.field === prevField
          ? { ...c, field: restoreField, date_part: restoreDatePart }
          : c
      );
    }
    drillTrail = targetTrail;
    commitSpec(next);
  }

  async function handleUpdateClick(e: MouseEvent) {
    e.preventDefault();
    if (!updateInfo || updatingApp) return;
    if (updateInfo.downloadUrl) {
      let unlisten: (() => void) | null = null;
      try {
        updatingApp = true;
        updatePercent = 0;
        unlisten = await listen<{ percent: number }>("update-progress", (ev) => {
          updatePercent = ev.payload.percent;
        });
        showToast(`Downloading Plotway v${updateInfo.version}...`);
        await downloadAndInstallUpdate(updateInfo.downloadUrl, updateInfo.digest);
      } catch {
        showToast("Direct update failed, opening release page...");
        openExternalUrl(updateInfo.url).catch(() => {});
      } finally {
        unlisten?.();
        updatingApp = false;
        updatePercent = null;
      }
      return;
    }
    openExternalUrl(updateInfo.url).catch(() => {});
  }

  async function handleRemoveDataset(id: string) {
    try {
      // Collect target dataset and any dependent join datasets (transitive)
      const toRemove = new Set<string>([id]);
      let added = true;
      while (added) {
        added = false;
        for (const [joinId, j] of Object.entries(datasetJoins)) {
          if (
            !toRemove.has(joinId) &&
            (toRemove.has(j.left_id) || toRemove.has(j.right_id))
          ) {
            toRemove.add(joinId);
            added = true;
          }
        }
      }

      for (const remId of toRemove) {
        await removeDataset(remId);
      }

      datasets = datasets.filter((d) => !toRemove.has(d.id));
      const restQueries = { ...datasetQueries };
      const restJoins = { ...datasetJoins };
      const restCsvOpts = { ...datasetCsvOptions };
      for (const remId of toRemove) {
        delete restQueries[remId];
        delete restJoins[remId];
        delete restCsvOpts[remId];
      }
      datasetQueries = restQueries;
      datasetJoins = restJoins;
      datasetCsvOptions = restCsvOpts;

      const nextId = datasets[0]?.id ?? "";
      const activeSheetAffected =
        toRemove.has(activeDatasetId) ||
        (!isDashboard && toRemove.has(spec.dataset_id));
      sheets = sheets.map((s) =>
        toRemove.has(s.spec.dataset_id) ? { ...s, spec: createEmptySpec(nextId) } : s
      );
      if (activeSheetAffected) {
        activeDatasetId = nextId;
        sortField = "";
        sortDir = "desc";
        topN = "";
        drillTrail = [];
        undoStack = [];
        redoStack = [];
        vizResult = null;
        tablePage = null;
        commitSpec(createEmptySpec(nextId), false);
      }
      if (datasets.length === 0) {
        clearAutosave().catch(() => {});
      } else {
        scheduleAutosave();
      }
    } catch (err) {
      queryError = formatIpcError(err);
    }
  }

  function handleSelectDataset(id: string) {
    activeDatasetId = id;
    drillTrail = [];
    sortField = "";
    topN = "";
    undoStack = [];
    redoStack = [];
    tablePage = null;
    commitSpec(createEmptySpec(id), false);
  }

  function buildProjectFile(): ProjectFile {
    return {
      version: 1,
      name: "Plotway workspace",
      datasets: datasets
        .filter((d) => d.source_format !== "join")
        .map((d) => {
          const fmt = d.source_format.toLowerCase();
          const isDb = DB_FORMATS.has(fmt);
          const q = datasetQueries[d.id];
          const csvOpts = datasetCsvOptions[d.id];
          return {
            id: d.id,
            path: d.path,
            format: d.source_format,
            ...(isDb ? { driver: fmt } : {}),
            ...(isDb && q ? { query: q } : {}),
            ...(!isDb && csvOpts ? { csv_options: csvOpts } : {}),
          };
        }),
      joins: datasets
        .filter((d) => d.source_format === "join")
        .map((d) => datasetJoins[d.id])
        .filter((j): j is ProjectJoinDef => Boolean(j)),
      sheets: sheets.map((s) => ({
        id: s.id,
        name: s.name,
        spec: cloneSpec(s.spec),
      })),
      active_sheet_id: isDashboard ? "__dashboard__" : activeTab,
      dashboard: savedDashboard,
    };
  }

  async function handleSaveProject() {
    try {
      const path = await pickProjectSaveFile();
      if (!path) return;
      await saveProject(path, buildProjectFile());
      recentFiles = pushRecentFile(path, "project");
      showToast("Project .plotway saved");
    } catch (err) {
      queryError = formatIpcError(err);
    }
  }

  async function hydrateProject(proj: ProjectFile, toastPrefix = "Project opened") {
    if (queryTimer) {
      clearTimeout(queryTimer);
      queryTimer = null;
    }
    if (activeRequestId) {
      cancelQuery(activeRequestId).catch(() => {});
      activeRequestId = null;
    }

    // Reset all workspace state before applying loaded project
    savedDashboard = undefined;
    crossFilter = null;
    drillTrail = [];
    sortField = "";
    sortDir = "desc";
    topN = "";
    undoStack = [];
    redoStack = [];
    vizResult = null;
    tablePage = null;
    queryError = null;
    datasetQueries = {};
    datasetJoins = {};
    datasetCsvOptions = {};

    const idMap = new Map<string, string>();
    const loaded: DatasetMeta[] = [];
    const nextQueries: Record<string, string> = {};
    const nextCsvOptions: Record<string, CsvImportOptions> = {};
    const warnings: string[] = [];

    const dbRefsToLoad = proj.datasets.filter((ref) => {
      const fmt = (ref.driver || ref.format || "").toLowerCase();
      if (fmt === "sqlite") return Boolean(ref.query);
      if (fmt === "postgres" || fmt === "mysql") {
        return !ref.path.includes("***") && Boolean(ref.query);
      }
      return false;
    });
    let allowDbConnections = true;
    if (dbRefsToLoad.length > 0) {
      const targets = dbRefsToLoad
        .map((r) => `- ${(r.driver || r.format || "db").toUpperCase()}: ${r.path}`)
        .join("\n");
      allowDbConnections = await requestConfirm(
        "Run Saved Database Queries?",
        `This project wants to connect and run saved queries on:\n${targets}\n\nAllow running these queries?`
      );
      if (!allowDbConnections) {
        warnings.push("Database dataset(s) skipped by user confirmation.");
      }
    }

    for (const ref of proj.datasets) {
      const fmt = (ref.driver || ref.format || "").toLowerCase();
      try {
        if (fmt === "sqlite") {
          if (!ref.query) {
            warnings.push("SQLite dataset skipped (saved query missing): reconnect via Database modal.");
          } else if (allowDbConnections) {
            const meta = await loadDbQuery("sqlite", ref.path, ref.query);
            idMap.set(ref.id, meta.id);
            loaded.push(meta);
            nextQueries[meta.id] = ref.query;
          }
        } else if (fmt === "postgres" || fmt === "mysql") {
          if (ref.path.includes("***") || !ref.query) {
            const reason = !ref.query ? "saved query missing" : "password redacted";
            warnings.push(`DB dataset (${fmt}) skipped (${reason}): reconnect via Database modal.`);
          } else if (allowDbConnections) {
            const meta = await loadDbQuery(fmt, ref.path, ref.query);
            idMap.set(ref.id, meta.id);
            loaded.push(meta);
            nextQueries[meta.id] = ref.query;
          }
        } else if (ref.csv_options) {
          const meta = await loadCsvWithOptions(ref.path, ref.csv_options);
          idMap.set(ref.id, meta.id);
          loaded.push(meta);
          nextCsvOptions[meta.id] = ref.csv_options;
        } else {
          const meta = await loadDataset(ref.path, ref.format);
          idMap.set(ref.id, meta.id);
          loaded.push(meta);
        }
      } catch (dsErr) {
        const formatted = formatIpcError(dsErr);
        warnings.push(`Failed to load ${ref.path}: ${formatted.message}`);
      }
    }

    const nextJoins: Record<string, ProjectJoinDef> = {};
    let pendingJoins = [...(proj.joins ?? [])];
    while (pendingJoins.length > 0) {
      const stillPending: ProjectJoinDef[] = [];
      let progressed = false;
      for (const j of pendingJoins) {
        const newLeftId = idMap.get(j.left_id);
        const newRightId = idMap.get(j.right_id);
        if (newLeftId && newRightId) {
          try {
            const meta = await createJoinDataset(
              newLeftId,
              newRightId,
              j.left_key,
              j.right_key,
              j.kind,
              j.name
            );
            idMap.set(j.id, meta.id);
            loaded.push(meta);
            nextJoins[meta.id] = {
              ...j,
              id: meta.id,
              left_id: newLeftId,
              right_id: newRightId,
            };
            progressed = true;
          } catch (joinErr) {
            const formatted = formatIpcError(joinErr);
            warnings.push(`Failed to rebuild join '${j.name}': ${formatted.message}`);
            progressed = true;
          }
        } else {
          stillPending.push(j);
        }
      }
      if (!progressed) {
        for (const j of stillPending) {
          warnings.push(`Join '${j.name}' skipped (missing source dataset or cyclic dependency).`);
        }
        break;
      }
      pendingJoins = stillPending;
    }

    datasets = loaded;
    datasetQueries = nextQueries;
    datasetJoins = nextJoins;
    datasetCsvOptions = nextCsvOptions;

    let unlinkedCount = 0;
    const restoredSheets: SheetState[] = proj.sheets.map((s) => {
      const mappedId = s.spec.dataset_id ? idMap.get(s.spec.dataset_id) ?? "" : "";
      if (s.spec.dataset_id && !mappedId) {
        unlinkedCount += 1;
      }
      return {
        id: s.id,
        name: s.name,
        spec: {
          ...s.spec,
          dataset_id: mappedId,
        },
      };
    });
    if (unlinkedCount > 0) {
      warnings.push(`${unlinkedCount} sheet(s) unlinked because their dataset could not be restored.`);
    }

    savedDashboard = proj.dashboard;
    dashboardEpoch += 1;
    if (restoredSheets.length > 0) {
      sheets = restoredSheets;
      if (proj.active_sheet_id === "__dashboard__") {
        spec = cloneSpec(restoredSheets[0].spec);
        sortField = restoredSheets[0].spec.sort?.[0]?.field ?? "";
        sortDir = restoredSheets[0].spec.sort?.[0]?.direction ?? "desc";
        topN =
          restoredSheets[0].spec.limit !== undefined
            ? String(restoredSheets[0].spec.limit)
            : "";
        pruneStaleSortField(spec);
        activeDatasetId = restoredSheets[0].spec.dataset_id || loaded[0]?.id || "";
        activeTab = "__dashboard__";
      } else {
        const target =
          restoredSheets.find((s) => s.id === proj.active_sheet_id) ??
          restoredSheets[0];
        activeDatasetId = target.spec.dataset_id;
        switchToSheet(target.id);
      }
    } else {
      const fallbackId = loaded[0]?.id ?? "";
      sheets = [{ id: "sheet_1", name: "Sheet 1", spec: createEmptySpec(fallbackId) }];
      spec = createEmptySpec(fallbackId);
      activeDatasetId = fallbackId;
      activeTab = proj.active_sheet_id === "__dashboard__" ? "__dashboard__" : "sheet_1";
    }

    showWelcome = false;
    if (warnings.length > 0) {
      if (isDashboard || !activeDatasetId) {
        queryError = {
          message: `${toastPrefix} with ${warnings.length} warning(s)`,
          detail: warnings.join(" | "),
        };
      }
      showToast(
        `${toastPrefix} (${restoredSheets.length} sheets, ${warnings.length} warning(s)): ${warnings[0]}`,
        7000
      );
    } else {
      showToast(`${toastPrefix} (${restoredSheets.length} sheets)`);
    }
  }

  async function handleLoadProject(explicitPath?: string) {
    try {
      const path =
        typeof explicitPath === "string" && explicitPath
          ? explicitPath
          : await pickProjectOpenFile();
      if (!path) return;
      loading = true;
      const proj = await loadProject(path);
      pendingAutosave = null;
      await hydrateProject(proj, "Project opened");
      recentFiles = pushRecentFile(path, "project");
      scheduleAutosave();
    } catch (err) {
      queryError = formatIpcError(err);
    } finally {
      loading = false;
    }
  }

  async function handleWelcomeDismiss() {
    if (!activeDataset && pendingAutosave) {
      const proj = pendingAutosave;
      pendingAutosave = null;
      loading = true;
      try {
        await hydrateProject(proj, "Session restored");
      } catch (err) {
        queryError = formatIpcError(err);
      } finally {
        loading = false;
      }
      return;
    }
    showWelcome = false;
  }

  async function handleExport(fmt: "csv" | "parquet" | "png" | "svg" | "pdf" | "pwviz") {
    exportMenuOpen = false;
    if (fmt === "pdf") {
      window.print();
      return;
    }
    if (fmt === "pwviz") {
      try {
        const path = await pickExportFile(`${activeSheet.name}.pwviz`, "pwviz");
        if (!path) return;
        const tpl: PlotwayVizTemplate = {
          format: "plotway_viz",
          version: 1,
          name: activeSheet.name,
          spec: cloneSpec(spec),
        };
        await saveTextFile(path, JSON.stringify(tpl, null, 2));
        showToast("Template .pwviz exported");
      } catch (err) {
        queryError = formatIpcError(err);
      }
      return;
    }
    if (!activeDatasetId) return;
    try {
      const path = await pickExportFile(`${activeSheet.name}.${fmt}`, fmt);
      if (!path) return;
      if (fmt === "csv" || fmt === "parquet") {
        await exportData(path, fmt, {
          ...cloneSpec(spec),
          dataset_id: activeDatasetId,
        });
      } else {
        const url = canvasRef?.exportChartUrl(fmt);
        if (!url) {
          showToast("Image export is not available for the current view.");
          return;
        }
        if (fmt === "svg") {
          if (!url.startsWith("data:image/svg+xml")) {
            showToast("SVG export failed: renderer did not return SVG data.");
            return;
          }
          let decoded: string;
          try {
            const commaIdx = url.indexOf(",");
            if (commaIdx < 0) {
              throw new Error("Malformed SVG data URL");
            }
            const header = url.slice(0, commaIdx);
            const payload = url.slice(commaIdx + 1);
            if (header.includes(";base64")) {
              const binary = atob(payload);
              const bytes = new Uint8Array(binary.length);
              for (let i = 0; i < binary.length; i += 1) {
                bytes[i] = binary.charCodeAt(i);
              }
              decoded = new TextDecoder("utf-8").decode(bytes);
            } else {
              decoded = decodeURIComponent(payload);
            }
          } catch (decodeErr) {
            const formatted = formatIpcError(decodeErr);
            showToast(`SVG export failed: ${formatted.message}`);
            return;
          }
          await saveTextFile(path, decoded);
        } else {
          await saveBinaryBase64(path, url);
        }
      }
      showToast(`Export ${fmt.toUpperCase()} completed`);
    } catch (err) {
      queryError = formatIpcError(err);
    }
  }

  async function handleCopyImage() {
    exportMenuOpen = false;
    if (!activeDatasetId || isDashboard) {
      showToast("Open a sheet view to copy an image.");
      return;
    }
    const url = canvasRef?.exportChartUrl("png");
    if (!url) {
      showToast("Image copy is not available for the current view.");
      return;
    }
    try {
      let blob: Blob;
      const commaIdx = url.indexOf(",");
      if (url.startsWith("data:") && commaIdx >= 0) {
        const header = url.slice(0, commaIdx);
        const payload = url.slice(commaIdx + 1);
        const mimeMatch = header.match(/^data:([^;,]+)/);
        const mime = mimeMatch ? mimeMatch[1] : "image/png";
        if (header.includes(";base64")) {
          const binary = atob(payload);
          const bytes = new Uint8Array(binary.length);
          for (let i = 0; i < binary.length; i += 1) {
            bytes[i] = binary.charCodeAt(i);
          }
          blob = new Blob([bytes], { type: mime });
        } else {
          blob = new Blob([decodeURIComponent(payload)], { type: mime });
        }
      } else {
        blob = await fetch(url).then((r) => r.blob());
      }
      await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
      showToast("Copied image to clipboard");
    } catch (err) {
      const formatted = formatIpcError(err);
      showToast(`Copy image failed: ${formatted.message}`);
    }
  }

  async function handleExportViewCsv() {
    exportMenuOpen = false;
    if (!activeDatasetId || isDashboard) {
      showToast("Open a sheet view to export view CSV.");
      return;
    }
    const csv = canvasRef?.exportViewCsv();
    if (!csv) {
      showToast("No view data available to export.");
      return;
    }
    try {
      const path = await pickExportFile(`${activeSheet.name}-view.csv`, "csv");
      if (!path) return;
      await saveTextFile(path, csv);
      showToast("Export View CSV completed");
    } catch (err) {
      queryError = formatIpcError(err);
    }
  }

  async function handleImportTemplate() {
    exportMenuOpen = false;
    try {
      const path = await pickVizTemplateOpenFile();
      if (!path) return;
      const raw = await readTextFile(path);
      const parsed = JSON.parse(raw) as Partial<PlotwayVizTemplate>;
      if (!parsed.spec || parsed.format !== "plotway_viz") {
        queryError = { message: "Invalid .pwviz template file." };
        return;
      }
      const nextSpec: VizSpec = {
        ...parsed.spec,
        dataset_id: activeDatasetId || parsed.spec.dataset_id,
      };
      const id = `sheet_${Date.now()}`;
      const newSheet: SheetState = {
        id,
        name: parsed.name || "Imported Viz",
        spec: nextSpec,
      };
      sheets = [...sheets, newSheet];
      switchToSheet(id);
      showToast(`Imported template: ${newSheet.name}`);
    } catch (err) {
      queryError = formatIpcError(err);
    }
  }

  async function handleCacheParquet() {
    if (!activeDatasetId) return;
    loading = true;
    try {
      const meta = await cacheDatasetParquet(activeDatasetId);
      datasets = datasets.map((d) => (d.id === meta.id ? meta : d));
      showToast(`Parquet cache enabled: ${meta.name}`);
    } catch (err) {
      queryError = formatIpcError(err);
    } finally {
      loading = false;
    }
  }

  function handleAddCalcField(calc: CalcFieldSpec) {
    const next = cloneSpec(spec);
    next.calculated_fields = [
      ...(next.calculated_fields ?? []).filter((c) => c.name !== calc.name),
      calc,
    ];
    commitSpec(next);
    showToast(`Calculated field '${calc.name}' added`);
  }

  function handleRemoveCalcField(name: string) {
    const next = cloneSpec(spec);
    next.calculated_fields = (next.calculated_fields ?? []).filter(
      (c) => c.name !== name
    );
    next.columns = next.columns.filter((c) => c.field !== name);
    next.rows = next.rows.filter((c) => c.field !== name);
    if (next.marks.color?.field === name) next.marks.color = undefined;
    if (next.marks.size?.field === name) next.marks.size = undefined;
    if (next.marks.label?.field === name) next.marks.label = undefined;
    if (next.marks.tooltip) {
      next.marks.tooltip = next.marks.tooltip.filter((t) => t.field !== name);
    }
    next.filters = next.filters.filter((f) => f.field !== name);
    pruneStaleSortField(next);
    commitSpec(next);
    showToast(`Calculated field '${name}' removed`);
  }

  function handleJoinCreated(meta: DatasetMeta, joinDef?: ProjectJoinDef) {
    pendingAutosave = null;
    if (joinDef) {
      datasetJoins = { ...datasetJoins, [meta.id]: joinDef };
    }
    datasets = [...datasets, meta];
    activeDatasetId = meta.id;
    commitSpec(createEmptySpec(meta.id), false);
    scheduleAutosave();
    showToast(`Join created: ${meta.name} (${formatRowCount(meta.row_count)} rows)`);
  }

  function handleDbLoaded(meta: DatasetMeta, query?: string) {
    pendingAutosave = null;
    if (query) {
      datasetQueries = { ...datasetQueries, [meta.id]: query };
    }
    datasets = [...datasets.filter((d) => d.id !== meta.id), meta];
    activeDatasetId = meta.id;
    commitSpec(createEmptySpec(meta.id), false);
    scheduleAutosave();
    showToast(`Database loaded: ${meta.name} (${formatRowCount(meta.row_count)} rows)`);
  }

  function fieldToShelfItem(field: FieldSchema): ShelfItem {
    return {
      field: field.name,
      role: field.role,
      agg: field.role === "measure" ? "sum" : undefined,
    };
  }

  function handleDragStartField(e: PointerEvent, field: FieldSchema) {
    beginPointerDrag(e, { origin: "datapane", item: fieldToShelfItem(field) });
  }

  function handleStartDragShelfItem(
    e: PointerEvent,
    origin: "columns" | "rows",
    index: number
  ) {
    beginPointerDrag(e, { origin, index, item: spec[origin][index] });
  }

  function removeFromOrigin(next: VizSpec, payload: DragPayload) {
    if (payload.origin === "columns" && payload.index !== undefined) {
      next.columns.splice(payload.index, 1);
    } else if (payload.origin === "rows" && payload.index !== undefined) {
      next.rows.splice(payload.index, 1);
    } else if (payload.origin === "color") {
      next.marks.color = undefined;
    } else if (payload.origin === "size") {
      next.marks.size = undefined;
    } else if (payload.origin === "label") {
      next.marks.label = undefined;
    }
  }

  function handlePointerDrop(zone: DropZoneId, payload: DragPayload) {
    if (zone === "filters") {
      if (!activeDataset) return;
      const ds = datasetsWithCalcs.find((d) => d.id === activeDatasetId);
      const f = ds?.fields.find((x) => x.name === payload.item.field);
      if (f) filterModalField = f;
      return;
    }

    const next = cloneSpec(spec);
    removeFromOrigin(next, payload);
    if (zone === "columns" || zone === "rows") {
      next[zone].push(payload.item);
    } else {
      next.marks[zone] = payload.item;
    }
    commitSpec(next);
  }

  function handleQuickAddField(field: FieldSchema) {
    const next = cloneSpec(spec);
    const item = fieldToShelfItem(field);
    if (field.role === "dimension") next.columns.push(item);
    else next.rows.push(item);
    commitSpec(next);
  }

  function handleUpdateShelfItem(shelf: "columns" | "rows", idx: number, item: ShelfItem) {
    const next = cloneSpec(spec);
    next[shelf][idx] = item;
    commitSpec(next);
  }

  function handleRemoveShelfItem(shelf: "columns" | "rows", idx: number) {
    const next = cloneSpec(spec);
    next[shelf].splice(idx, 1);
    pruneStaleSortField(next);
    commitSpec(next);
  }

  function swapShelves() {
    if (isDashboard) return;
    const next = cloneSpec(spec);
    const tmp = next.columns;
    next.columns = next.rows;
    next.rows = tmp;
    commitSpec(next);
    showToast("Columns ↔ Rows swapped");
  }

  function quickSort(dir: "asc" | "desc") {
    if (isDashboard || availableSortFields.length === 0) return;
    const preferred =
      availableSortFields.find((f) => f.includes("(")) ?? availableSortFields[0];
    sortField = preferred;
    sortDir = dir;
    applySortLimit(0);
    showToast(`Sort ${dir.toUpperCase()}: ${preferred}`);
  }

  function clearActiveSheet() {
    if (isDashboard) return;
    sortField = "";
    topN = "";
    commitSpec(createEmptySpec(activeDatasetId));
    showToast("Sheet cleared");
  }

  function handleApplyFilter(filter: FilterSpec) {
    const next = cloneSpec(spec);
    next.filters = [...next.filters.filter((f) => f.field !== filter.field), filter];
    commitSpec(next);
  }

  function handleRemoveFilter(idx: number) {
    const next = cloneSpec(spec);
    next.filters.splice(idx, 1);
    commitSpec(next);
  }

  function filterSummary(f: FilterSpec): string {
    if (f.kind === "in") return `${f.field} ${f.exclude ? "≠" : "="} ${f.values.length} values`;
    if (f.kind === "range") return `${f.field}: ${f.min ?? "−∞"}..${f.max ?? "+∞"}`;
    if (f.kind === "date_range") return `${f.field}: ${f.start ?? "…"}..${f.end ?? "…"}`;
    return `${f.field} not null`;
  }

  function toggleFullscreen() {
    if (!isFullscreen) {
      activeTab = "__dashboard__";
      isFullscreen = true;
    } else {
      isFullscreen = false;
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Escape" && confirmModal) {
      settleConfirm(false);
      return;
    }
    if (e.key === "Escape" && renameTargetId) {
      cancelRenameSheet();
      return;
    }
    if (e.key === "Escape" && crossFilter) {
      crossFilter = null;
      return;
    }
    if (e.key === "Escape" && showLegendModal) {
      showLegendModal = false;
      return;
    }
    if (e.key === "Escape" && isFullscreen) {
      isFullscreen = false;
      return;
    }
    if (e.key === "F11") {
      e.preventDefault();
      toggleFullscreen();
      return;
    }
    if (!e.ctrlKey && !e.metaKey) return;
    const key = e.key.toLowerCase();
    if (key === "o") {
      e.preventDefault();
      handleOpenDataFile();
    } else if (key === "s") {
      e.preventDefault();
      handleSaveProject();
    } else if (key === "z" && !e.shiftKey) {
      e.preventDefault();
      undo();
    } else if (key === "y" || (key === "z" && e.shiftKey)) {
      e.preventDefault();
      redo();
    } else if (key === "r") {
      e.preventDefault();
      runQuery(0);
    } else if (key === "p" && !showWelcome && activeDataset) {
      e.preventDefault();
      handleExport("pdf");
    }
  }

  onMount(() => {
    registerDropHandler(handlePointerDrop);
    const unsub = subscribePointerDrag((snap) => {
      dragSnap = snap;
    });

    (async () => {
      try {
        datasets = await listDatasets();
        if (datasets.length > 0 && !activeDatasetId) {
          activeDatasetId = datasets[0].id;
          spec = createEmptySpec(activeDatasetId);
          syncActiveSheet(spec);
        } else if (datasets.length === 0) {
          try {
            const auto = await loadAutosave();
            if (
              auto &&
              ((auto.datasets?.length ?? 0) > 0 ||
                (auto.joins?.length ?? 0) > 0 ||
                (auto.sheets?.length ?? 0) > 0)
            ) {
              pendingAutosave = auto;
            }
          } catch {
            // Ignore missing or unreadable autosave during startup.
          }
        }
        const info = await getAppInfo();
        updateInfo = await checkForUpdate(info.version);
      } catch (err) {
        queryError = formatIpcError(err);
      } finally {
        startupComplete = true;
      }
    })();

    const pollLive = async () => {
      if (document.visibilityState !== "visible") return;
      try {
        const next = await pollAgentLiveState();
        if (!next) return;
        const isInitial = lastAgentSeq === -1;
        const nextSessionId = next.session_id ?? "";
        const sessionChanged = !isInitial && nextSessionId !== lastAgentSessionId;
        const seqReset = !isInitial && next.seq < lastAgentSeq;
        if (sessionChanged || seqReset) {
          lastAgentSeq = -1;
        }
        lastAgentSessionId = nextSessionId;
        const seqAdvanced = next.seq > lastAgentSeq;
        const isStaleWorking =
          next.status === "working" &&
          next.updated_at_ms > 0 &&
          Date.now() - next.updated_at_ms > 30_000;
        agentLive = isStaleWorking
          ? {
              ...next,
              status: "idle",
              activity: next.activity.endsWith("(stale)")
                ? next.activity
                : `${next.activity} (stale)`,
            }
          : next;
        lastAgentSeq = next.seq;

        if (isInitial) {
          lastAgentProjectPath = next.active_project_path ?? "";
          return;
        }

        if (
          seqAdvanced &&
          next.status === "done" &&
          next.active_project_path &&
          (next.active_project_path !== lastAgentProjectPath ||
            next.activity.toLowerCase().includes("saved project"))
        ) {
          lastAgentProjectPath = next.active_project_path;
          pendingAiProjectPath = next.active_project_path;
          showToast("AI updated project. Click the live pill to load.", 6000);
        }
      } catch {
        // Ignore transient poll read errors while MCP writes live state.
      }
    };

    void pollLive();
    agentPollTimer = setInterval(() => {
      void pollLive();
    }, 1200);

    return () => {
      unsub();
      if (autosaveTimer) {
        clearTimeout(autosaveTimer);
        autosaveTimer = null;
      }
      if (agentPollTimer) {
        clearInterval(agentPollTimer);
        agentPollTimer = null;
      }
    };
  });
</script>

<svelte:window onkeydown={handleKeydown} oncontextmenu={openAppMenu} />

<div class="shell" class:fullscreen={isFullscreen}>
  <!-- Single Unified Toolbar (36px) -->
  {#if !isFullscreen}
  <header class="toolbar">
    <div class="toolbar-group toolbar-scroll">
      <button
        class="brand"
        class:welcome-brand={showWelcome}
        type="button"
        title={showWelcome ? "Back to workspace" : "Home / Recent Files"}
        aria-label={showWelcome ? "Back to workspace" : "Home and Recent Files"}
        onclick={() => (showWelcome = !showWelcome)}
      >
        <svg class="brand-mark" viewBox="0 0 256 256" aria-hidden="true">
          <rect x="12" y="12" width="232" height="232" rx="48" fill="#F8FAFC" stroke="#CBD5E1" stroke-width="10"/>
          <rect x="46" y="64" width="110" height="36" rx="18" fill="#2563EB"/>
          <rect x="166" y="64" width="44" height="36" rx="18" fill="#DBEAFE" stroke="#93C5FD" stroke-width="5"/>
          <rect x="46" y="112" width="76" height="36" rx="18" fill="#16A34A"/>
          <rect x="132" y="112" width="78" height="36" rx="18" fill="#18181B"/>
          <rect x="46" y="160" width="164" height="36" rx="18" fill="#DCFCE7" stroke="#86EFAC" stroke-width="5"/>
          <circle cx="70" cy="178" r="9" fill="#16A34A"/>
        </svg>
        <span class="brand-name">Plotway</span>
      </button>
      {#if !showWelcome}
      <span class="divider-v" aria-hidden="true"></span>
      <button class="btn btn-primary btn-compact" data-tour="open-data" type="button" onclick={() => handleOpenDataFile()} title="Open data file (Ctrl+O)">
        <Icon name="data" size={12} />
        <span>Data</span>
      </button>
      <button class="btn btn-compact" type="button" onclick={() => (showDbModal = true)} title="Read-only database connection">
        <Icon name="database" size={12} colored />
        <span>DB</span>
      </button>
      <button class="btn btn-compact" type="button" disabled={datasets.length === 0} onclick={() => (showJoinModal = true)} title="Join datasets">
        <Icon name="join" size={12} colored />
        <span>Join</span>
      </button>
      <button class="btn btn-compact" type="button" disabled={!activeDataset} onclick={() => (showCalcModal = true)} title="Create calculated field (fx)">
        <Icon name="fx" size={12} colored />
        <span>fx</span>
      </button>
      <span class="divider-v" aria-hidden="true"></span>
      <button class="btn btn-compact" type="button" onclick={() => handleLoadProject()} title="Open .plotway project">
        <Icon name="open" size={12} colored />
        <span>Open</span>
      </button>
      <button class="btn btn-compact" type="button" onclick={handleSaveProject} disabled={!activeDataset} title="Save .plotway project (Ctrl+S)">
        <Icon name="save" size={12} colored />
        <span>Save</span>
      </button>
      {/if}
    </div>

    <div class="toolbar-group">
      {#if updateInfo}
        <div class="update-pill" title="Click to download and install update directly">
          <a
            href={updateInfo.url}
            target="_blank"
            rel="noopener noreferrer"
            onclick={handleUpdateClick}
          >
            {updatingApp
              ? updatePercent !== null && updatePercent > 0
                ? `Downloading ${updatePercent}%...`
                : "Downloading..."
              : `Install v${updateInfo.version}`}
          </a>
          <button
            class="update-x"
            type="button"
            aria-label="Dismiss update notification"
            onclick={() => (updateInfo = null)}
          >
            ×
          </button>
        </div>
      {/if}
      {#if toast}
        <span class="toast">{toast}</span>
      {/if}
      {#if showWelcome}
      <button class="btn btn-compact" type="button" onclick={() => (showDbModal = true)} title="Read-only database connection">
        <Icon name="database" size={12} colored />
        <span>DB</span>
      </button>
      {/if}
      {#if agentLive && agentLive.seq > 0}
        <div class="agent-live-wrap">
          <button
            class="agent-live-pill"
            class:working={agentLive.status === "working"}
            class:done={agentLive.status === "done"}
            class:error={agentLive.status === "error"}
            class:pending={!!pendingAiProjectPath}
            type="button"
            title={pendingAiProjectPath
              ? "Pending AI project ready. Click to open."
              : "Live AI activity via Plotway MCP"}
            onclick={() => (showAgentLog = !showAgentLog)}
          >
            <span class="agent-dot" aria-hidden="true"></span>
            <span class="agent-live-text">
              {pendingAiProjectPath ? `AI Update Ready: ${agentLive.activity}` : agentLive.activity}
            </span>
          </button>
          {#if showAgentLog}
            <div class="agent-live-popover" role="region" aria-label="AI live activity log">
              <div class="agent-live-head">
                <span>AI Live Activity</span>
                <button
                  class="agent-live-close"
                  type="button"
                  aria-label="Close activity log"
                  onclick={() => (showAgentLog = false)}
                >
                  ×
                </button>
              </div>
              <div class="agent-live-list">
                {#each agentLive.recent_events as ev, i (i)}
                  <div class="agent-live-item">
                    <span
                      class="agent-dot small"
                      class:working={ev.status === "working"}
                      class:done={ev.status === "done"}
                      class:error={ev.status === "error"}
                      aria-hidden="true"
                    ></span>
                    <div class="agent-live-body">
                      <div class="agent-live-title">{ev.activity}</div>
                      {#if ev.detail}
                        <div class="agent-live-detail">{ev.detail}</div>
                      {/if}
                    </div>
                  </div>
                {/each}
              </div>
              {#if agentLive.active_project_path || pendingAiProjectPath}
                <button
                  class="btn btn-compact agent-open-btn"
                  class:pending={!!pendingAiProjectPath}
                  type="button"
                  onclick={async () => {
                    const p = pendingAiProjectPath ?? agentLive?.active_project_path;
                    if (!p) return;
                    if (!p.toLowerCase().endsWith(".plotway")) {
                      queryError = {
                        message: "Blocked invalid AI project path",
                        detail: "Only .plotway project files can be opened from AI live state.",
                      };
                      showAgentLog = false;
                      return;
                    }
                    const hasActiveWorkspace =
                      datasets.length > 0 ||
                      sheets.some(
                        (s) =>
                          s.spec.columns.length > 0 ||
                          s.spec.rows.length > 0 ||
                          !!s.spec.marks.color
                      );
                    const confirmed = await requestConfirm(
                      hasActiveWorkspace ? "Replace Workspace?" : "Open AI Project?",
                      hasActiveWorkspace
                        ? `Load this AI project and replace the current workspace?\n\n${p}`
                        : `Load this AI project?\n\n${p}`
                    );
                    if (!confirmed) return;
                    showAgentLog = false;
                    try {
                      const proj = await loadProject(p);
                      pendingAiProjectPath = null;
                      showWelcome = false;
                      await hydrateProject(proj, "AI project opened");
                      scheduleAutosave();
                    } catch (err) {
                      queryError = formatIpcError(err);
                    }
                  }}
                >
                  {pendingAiProjectPath ? "Load Pending AI Project" : "Open Latest AI Project"}
                </button>
              {/if}
            </div>
          {/if}
        </div>
      {/if}
      <button class="btn btn-compact" type="button" onclick={() => (showMcpModal = true)} title="AI assistant MCP server setup">
        <span>MCP</span>
      </button>
      <button class="btn btn-ghost btn-icon" type="button" title="Welcome & Quick Tour" aria-label="Help and Tour" onclick={() => (showTour = true)}>
        <span style="font-size: 12px; font-weight: 700;">?</span>
      </button>
      {#if !showWelcome}
      <button class="btn btn-ghost btn-icon" type="button" title="Undo (Ctrl+Z)" aria-label="Undo" disabled={undoStack.length === 0} onclick={undo}>
        <Icon name="undo" size={14} />
      </button>
      <button class="btn btn-ghost btn-icon" type="button" title="Redo (Ctrl+Y)" aria-label="Redo" disabled={redoStack.length === 0} onclick={redo}>
        <Icon name="redo" size={14} />
      </button>
      <span class="divider-v" aria-hidden="true"></span>
      <div class="export-wrap">
        <button
          class="btn btn-compact"
          data-tour="export-btn"
          type="button"
          disabled={!activeDataset}
          onclick={() => (exportMenuOpen = !exportMenuOpen)}
        >
          <Icon name="export" size={12} colored />
          <span>Export ▾</span>
        </button>
        {#if exportMenuOpen}
          <div class="export-menu">
            <button type="button" onclick={() => handleExport("csv")}>Export CSV</button>
            <button type="button" onclick={handleExportViewCsv}>Export View CSV</button>
            <button type="button" onclick={() => handleExport("parquet")}>Export Parquet</button>
            <button type="button" onclick={() => handleExport("png")}>Export PNG</button>
            <button type="button" onclick={() => handleExport("svg")}>Export SVG</button>
            <button type="button" onclick={handleCopyImage}>Copy as Image</button>
            <button type="button" onclick={() => handleExport("pdf")}>Export PDF (Print)</button>
            <button type="button" onclick={() => handleExport("pwviz")}>Export Template (.pwviz)</button>
            <button type="button" onclick={handleImportTemplate}>Import Template (.pwviz)</button>
            <button type="button" onclick={handleCacheParquet}>Cache to Parquet</button>
          </div>
        {/if}
      </div>
      <button
        class="btn btn-compact"
        type="button"
        title="Dashboard Full Screen mode (F11)"
        onclick={toggleFullscreen}
      >
        <Icon name="fullscreen" size={12} />
        <span>Full Screen</span>
      </button>
      {/if}
    </div>
  </header>
  {/if}

  <!-- Main Workspace -->
  <div class="workspace">
    {#if showWelcome}
      <WelcomeScreen
        {recentFiles}
        {loadingSample}
        hasActiveWorkspace={!!activeDataset || !!pendingAutosave}
        onOpenFile={() => handleOpenDataFile()}
        onTrySample={handleTrySampleData}
        onOpenProject={() => handleLoadProject()}
        onOpenRecent={handleOpenRecent}
        onClearRecent={() => (recentFiles = clearRecentFiles())}
        onStartTour={() => {
          showWelcome = false;
          showTour = true;
        }}
        onDismiss={handleWelcomeDismiss}
      />
    {:else if isDashboard}
      {#key dashboardEpoch}
        <DashboardGrid
          {sheets}
          {datasets}
          {savedDashboard}
          onDashboardChange={(d) => {
            savedDashboard = d;
            scheduleAutosave();
          }}
          {crossFilter}
          fullscreen={isFullscreen}
          onCrossFilter={(cf) => (crossFilter = cf)}
          onOpenSheet={(id) => switchToSheet(id)}
        />
      {/key}
    {:else}
      {#if !isFullscreen}
      <DataPane
        datasets={datasetsWithCalcs}
        {activeDatasetId}
        onSelectDataset={handleSelectDataset}
        onOpenFile={() => handleOpenDataFile()}
        onRemoveDataset={handleRemoveDataset}
        onQuickAddField={handleQuickAddField}
        onDragStartField={handleDragStartField}
        calcFieldNames={(spec.calculated_fields ?? []).map((c) => c.name)}
        onRemoveCalc={handleRemoveCalcField}
      />
      {/if}

      <!-- Center: Shelves + Canvas -->
      <main class="center">
        {#if !isFullscreen}
        <section class="shelves" data-tour="shelves" aria-label="Shelf Area">
          <ShelfBar
            label="Columns"
            shelfKey="columns"
            items={spec.columns}
            dataset={activeDataset}
            dragOver={dragSnap.active && dragSnap.hoverZone === "columns"}
            onUpdateItem={(idx, next) => handleUpdateShelfItem("columns", idx, next)}
            onRemoveItem={(idx) => handleRemoveShelfItem("columns", idx)}
            onStartDragItem={(e, idx) => handleStartDragShelfItem(e, "columns", idx)}
          />
          <ShelfBar
            label="Rows"
            shelfKey="rows"
            items={spec.rows}
            dataset={activeDataset}
            dragOver={dragSnap.active && dragSnap.hoverZone === "rows"}
            onUpdateItem={(idx, next) => handleUpdateShelfItem("rows", idx, next)}
            onRemoveItem={(idx) => handleRemoveShelfItem("rows", idx)}
            onStartDragItem={(e, idx) => handleStartDragShelfItem(e, "rows", idx)}
          />
        </section>
        {/if}

        <div class="canvas-area">
          <!-- Narrow Marks / Filters Strip -->
          {#if !isFullscreen}
          <div class="marks-strip">
            <div
              class="strip-card"
              class:drop-active={dragSnap.active && dragSnap.hoverZone === "filters"}
              data-drop-zone="filters"
              role="region"
              aria-label="Filters"
            >
              <span class="panel-label">Filters</span>
              {#if spec.filters.length === 0}
                <p class="strip-empty">Drag field here</p>
              {:else}
                <div class="filter-list">
                  {#each spec.filters as f, idx (`${f.field}-${idx}`)}
                    <div class="filter-chip">
                      <span class="filter-text" title={filterSummary(f)}>{filterSummary(f)}</span>
                      <button class="chip-x" type="button" onclick={() => handleRemoveFilter(idx)} aria-label="Remove filter">×</button>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>

            <div class="strip-card">
              <span class="panel-label">Marks</span>
              <div class="marks-grid">
                {#each (["color", "size", "label"] as const) as mk (mk)}
                  <div
                    class="mark-slot"
                    class:filled={!!spec.marks[mk]}
                    class:drop-active={dragSnap.active && dragSnap.hoverZone === mk}
                    data-drop-zone={mk}
                    role="region"
                    aria-label="{mk} mark"
                  >
                    <span class="mark-title">{mk}</span>
                    {#if spec.marks[mk]}
                      <div class="mark-val">
                        <span class="mark-field" title={spec.marks[mk]?.field}>{spec.marks[mk]?.field}</span>
                        <button
                          class="chip-x"
                          type="button"
                          aria-label="Remove {mk}"
                          onclick={() => {
                            const next = cloneSpec(spec);
                            next.marks[mk] = undefined;
                            pruneStaleSortField(next);
                            commitSpec(next);
                          }}
                        >
                          ×
                        </button>
                      </div>
                    {/if}
                  </div>
                {/each}
              </div>
            </div>
          </div>
          {/if}

          <ChartCanvas
            bind:this={canvasRef}
            title={activeSheet.name}
            editableTitle={true}
            onTitleChange={(next) => {
              sheets = sheets.map((s) =>
                s.id === activeTab ? { ...s, name: next } : s
              );
              scheduleAutosave();
            }}
            onTitleStyleChange={(nextStyle) => {
              const next = cloneSpec(spec);
              next.options = { ...(next.options ?? {}), title_style: nextStyle };
              commitStyleSpec(next);
            }}
            onMetricLabelChange={(colName, label) => {
              const next = cloneSpec(spec);
              const labels = { ...(next.options?.metric_labels ?? {}) };
              if (label.trim()) labels[colName] = label;
              else delete labels[colName];
              next.options = { ...(next.options ?? {}), metric_labels: labels };
              commitStyleSpec(next, false);
            }}
            {spec}
            result={vizResult}
            {tablePage}
            {loading}
            error={queryError}
            onCancelQuery={handleCancel}
            onTablePageChange={(offset) => runQuery(offset)}
            onPointClick={spec.options?.drill_levels?.length ? handleDrillPointClick : undefined}
            {drillTrail}
            onDrillUp={handleDrillUp}
          />
        </div>
      </main>

      <!-- Right Inspector / Chart Picker (240px collapsible) -->
      {#if !isFullscreen}
        {#if inspectorOpen}
          <aside class="inspector" data-tour="chart-picker" aria-label="Inspector">
            <div class="pane-header">
              <span class="panel-label">Chart Picker</span>
              <button
                class="btn btn-ghost btn-icon inspector-toggle-btn"
                type="button"
                title="Close Inspector"
                aria-label="Close Inspector"
                onclick={() => (inspectorOpen = false)}
              >
                <Icon name="panel" size={13} />
              </button>
            </div>

          <div class="chart-grid">
            {#each chartOptions as opt (opt.id)}
              <button
                class="chart-btn"
                class:active={spec.chart_type === opt.id}
                type="button"
                onclick={() => switchChartType(opt.id)}
                title={opt.label}
              >
                <Icon name={opt.id} size={15} colored={spec.chart_type !== opt.id} />
                <span>{opt.label}</span>
              </button>
            {/each}
          </div>

          <div class="inspector-section">
            <span class="panel-label">Sorting</span>
            <div class="ctrl-group">
              <select
                class="input"
                bind:value={sortField}
                disabled={availableSortFields.length === 0}
                onchange={() => applySortLimit(0)}
              >
                <option value="">Default (unsorted)</option>
                {#each availableSortFields as sf (sf)}
                  <option value={sf}>{sf}</option>
                {/each}
              </select>
              {#if sortField}
                <select class="input" bind:value={sortDir} onchange={() => applySortLimit(0)}>
                  <option value="desc">Descending (high → low)</option>
                  <option value="asc">Ascending (low → high)</option>
                </select>
              {/if}
            </div>
          </div>

          <div class="inspector-section">
            <span class="panel-label">Top-N / Limit</span>
            <div class="ctrl-group">
              <input
                class="input tabular-nums"
                type="number"
                min="1"
                max="10000"
                placeholder="Default (10,000)"
                bind:value={topN}
                oninput={() => applySortLimit(200)}
              />
            </div>
          </div>

          <div class="inspector-section">
            <span class="panel-label">Number Format</span>
            <div class="ctrl-group">
              <select
                class="input"
                value={spec.options?.number_format ?? "default"}
                onchange={(e) => {
                  const val = (e.currentTarget as HTMLSelectElement).value as NumberFormatKind;
                  const next = cloneSpec(spec);
                  next.options = { ...(next.options ?? {}), number_format: val };
                  commitStyleSpec(next);
                }}
              >
                <option value="default">Automatic</option>
                <option value="number">Number (1,234.56)</option>
                <option value="currency_idr">Rupiah (IDR)</option>
                <option value="percent">Percent (%)</option>
                <option value="compact">Compact (1.2M)</option>
              </select>
              <input
                class="input tabular-nums"
                type="number"
                min="0"
                max="4"
                placeholder="Decimals (0-4)"
                value={spec.options?.decimals ?? ""}
                oninput={(e) => {
                  const raw = (e.currentTarget as HTMLInputElement).value;
                  const next = cloneSpec(spec);
                  next.options = {
                    ...(next.options ?? {}),
                    decimals: raw === "" ? undefined : Math.max(0, Math.min(4, Number(raw))),
                  };
                  commitStyleSpec(next);
                }}
              />
            </div>
          </div>

          <div class="inspector-section">
            <span class="panel-label">Analytics</span>
            <div class="toggle-stack">
              <div class="insp-item" title="Bar for 1st metric + line on right Y-axis for 2nd metric (requires 2+ measures)">
                <label class="insp-check">
                  <input
                    type="checkbox"
                    checked={spec.options?.dual_axis ?? false}
                    onchange={(e) => updateVizOption({ dual_axis: (e.currentTarget as HTMLInputElement).checked })}
                  />
                  <span>Dual-Axis Chart</span>
                </label>
                <span class="insp-hint">2nd metric as line on right axis</span>
              </div>
              <div class="insp-item" title="Adds a dashed horizontal line showing the mean value across the chart">
                <label class="insp-check">
                  <input
                    type="checkbox"
                    checked={spec.options?.show_avg_line ?? false}
                    onchange={(e) => updateVizOption({ show_avg_line: (e.currentTarget as HTMLInputElement).checked })}
                  />
                  <span>Average Line</span>
                </label>
                <span class="insp-hint">Dashed mean line across values</span>
              </div>
              <div class="insp-item" title="Computes and draws a linear regression trendline on the first metric">
                <label class="insp-check">
                  <input
                    type="checkbox"
                    checked={spec.options?.show_trendline ?? false}
                    onchange={(e) => updateVizOption({ show_trendline: (e.currentTarget as HTMLInputElement).checked })}
                  />
                  <span>Trendline</span>
                </label>
                <span class="insp-hint">Linear regression trend overlay</span>
              </div>
              <div class="insp-item" title="Optional numeric target drawn as a green dashed reference line">
                <input
                  class="input tabular-nums"
                  type="number"
                  placeholder="Target line (optional)"
                  value={spec.options?.target_value ?? ""}
                  oninput={(e) => {
                    const raw = (e.currentTarget as HTMLInputElement).value.trim();
                    const num = raw === "" ? undefined : Number(raw);
                    updateVizOption({
                      target_value: num !== undefined && Number.isFinite(num) ? num : undefined,
                    });
                  }}
                />
                <span class="insp-hint">Green dashed goal reference line</span>
              </div>
              <div class="insp-item" title="Displays % change vs target or previous row on KPI Cards">
                <label class="insp-check">
                  <input
                    type="checkbox"
                    checked={spec.options?.show_kpi_delta ?? false}
                    onchange={(e) => updateVizOption({ show_kpi_delta: (e.currentTarget as HTMLInputElement).checked })}
                  />
                  <span>KPI Delta (%)</span>
                </label>
                <span class="insp-hint">% vs target or previous period</span>
              </div>
              <div class="insp-item" title="Click bars to drill down through dimensions (e.g. Region -> Category -> Product)">
                <label class="insp-check">
                  <input
                    type="checkbox"
                    checked={(spec.options?.drill_levels?.length ?? 0) >= 2}
                    onchange={(e) => {
                      const on = (e.currentTarget as HTMLInputElement).checked;
                      const dims = (activeDataset?.fields ?? [])
                        .filter((f) => f.role === "dimension" && f.logical_type !== "date" && f.logical_type !== "date_time")
                        .map((f) => f.name)
                        .slice(0, 3);
                      drillTrail = [];
                      updateVizOption({ drill_levels: on && dims.length >= 2 ? dims : undefined });
                    }}
                  />
                  <span>Drill-Down</span>
                </label>
                <span class="insp-hint">Click bars to step into sub-dimensions</span>
              </div>
            </div>
          </div>

          <div class="inspector-section">
            <span class="panel-label">Color Theme</span>
            <div class="palette-grid">
              {#each COLOR_PALETTES as pal (pal.id)}
                <button
                  class="palette-chip"
                  class:selected={(spec.options?.color_palette ?? "default") === pal.id}
                  type="button"
                  onclick={() => updateVizOption({ color_palette: pal.id })}
                >
                  <span class="palette-dots" aria-hidden="true">
                    {#each pal.colors.slice(0, 4) as dot (dot)}
                      <span class="palette-dot" style="background:{dot};"></span>
                    {/each}
                  </span>
                  <span class="palette-name">{pal.label}</span>
                </button>
              {/each}
            </div>
          </div>

          <div class="inspector-section">
            <span class="panel-label">Legend &amp; Grid</span>
            <div class="toggle-stack">
              <label class="insp-check">
                <input
                  type="checkbox"
                  checked={spec.options?.show_legend ?? ((vizResult?.columns.filter((c) => c.role === "measure").length ?? 0) > 1 || spec.chart_type === "pie" || spec.chart_type === "donut")}
                  onchange={(e) => updateVizOption({ show_legend: (e.currentTarget as HTMLInputElement).checked })}
                />
                <span>Show Legend</span>
              </label>
              <div class="seg-row" role="group" aria-label="Legend position">
                {#each ["top", "bottom", "left", "right"] as pos (pos)}
                  <button
                    class="seg-btn"
                    class:active={(spec.options?.legend_position ?? (spec.chart_type === "pie" || spec.chart_type === "donut" ? "bottom" : "top")) === pos}
                    type="button"
                    onclick={() => updateVizOption({ show_legend: true, legend_position: pos as "top" | "bottom" | "left" | "right" })}
                  >
                    {pos[0].toUpperCase() + pos.slice(1)}
                  </button>
                {/each}
              </div>
              <button
                class="btn btn-sm"
                type="button"
                disabled={!vizResult || vizResult.columns.filter((c) => c.role === "measure").length === 0}
                onclick={openLegendModal}
              >
                Edit Legend Labels...
              </button>
              <label class="insp-check">
                <input
                  type="checkbox"
                  checked={spec.options?.show_gridlines ?? true}
                  onchange={(e) => updateVizOption({ show_gridlines: (e.currentTarget as HTMLInputElement).checked })}
                />
                <span>Show Gridlines</span>
              </label>
              <label class="insp-check">
                <input
                  type="checkbox"
                  checked={spec.options?.show_axis_lines ?? true}
                  onchange={(e) => updateVizOption({ show_axis_lines: (e.currentTarget as HTMLInputElement).checked })}
                />
                <span>Show Axis Lines</span>
              </label>
            </div>
          </div>

          <div class="inspector-section">
            <span class="panel-label">Canvas Background</span>
            <div class="bg-row">
              {#each ["#FFFFFF", "#F7F7F8", "#EFF6FF", "#F0FDF4", "#FEFCE8", "#18181B"] as hex (hex)}
                <button
                  class="bg-swatch"
                  class:selected={(spec.options?.background_color ?? "#FFFFFF").toLowerCase() === hex.toLowerCase()}
                  type="button"
                  style="background:{hex};"
                  title={hex}
                  aria-label="Background {hex}"
                  onclick={() => {
                    const next = cloneSpec(spec);
                    next.options = { ...(next.options ?? {}), background_color: hex };
                    commitStyleSpec(next);
                  }}
                ></button>
              {/each}
              <input
                class="bg-picker"
                type="color"
                aria-label="Custom background"
                value={spec.options?.background_color ?? "#FFFFFF"}
                oninput={(e) => {
                  const next = cloneSpec(spec);
                  next.options = {
                    ...(next.options ?? {}),
                    background_color: (e.currentTarget as HTMLInputElement).value,
                  };
                  commitStyleSpec(next, false);
                }}
              />
            </div>
          </div>
        </aside>
        {:else}
          <div class="inspector-rail">
            <button
              class="btn btn-ghost btn-icon inspector-toggle-btn"
              type="button"
              title="Open Inspector"
              aria-label="Open Inspector"
              onclick={() => (inspectorOpen = true)}
            >
              <Icon name="panel" size={13} />
            </button>
          </div>
        {/if}
      {/if}
    {/if}
  </div>

  <!-- Bottom Multi-Sheet Tabs + Dashboard + Status Bar (30px) -->
  {#if !isFullscreen && !showWelcome}
  <footer class="statusbar">
    <div class="tabs">
      {#each sheets as sh (sh.id)}
        <div
          class="tab-wrap"
          class:active={activeTab === sh.id}
          role="group"
          oncontextmenu={(e) => openTabMenu(e, sh.id)}
        >
          <button
            class="tab"
            type="button"
            onclick={() => switchToSheet(sh.id)}
            ondblclick={() => renameSheetPrompt(sh.id)}
            title="Right-click for Rename / Duplicate / Delete"
          >
            {sh.name}
          </button>
          {#if sheets.length > 1}
            <button
              class="tab-x"
              type="button"
              title="Delete sheet"
              onclick={() => removeSheet(sh.id)}
            >
              ×
            </button>
          {/if}
        </div>
      {/each}
      <button class="tab tab-add" type="button" title="Add Sheet" onclick={addSheet} aria-label="Add Sheet">
        <Icon name="data" size={12} />
      </button>
      <button
        class="tab dash-tab"
        class:active={isDashboard}
        data-tour="dashboard-tab"
        type="button"
        onclick={() => switchToSheet("__dashboard__")}
      >
        Dashboard
      </button>
    </div>

    <div class="status-meta tabular-nums">
      {#if activeDataset}
        <span>{formatRowCount(activeDataset.row_count)} rows</span>
      {/if}
      {#if vizResult && !isDashboard}
        {#if activeDataset}<span class="dot" aria-hidden="true">·</span>{/if}
        <span>{vizResult.effective_chart}</span>
        <span class="dot" aria-hidden="true">·</span>
        <span>{vizResult.elapsed_ms} ms</span>
      {:else if tablePage && !isDashboard}
        {#if activeDataset}<span class="dot" aria-hidden="true">·</span>{/if}
        <span>{tablePage.elapsed_ms} ms</span>
      {/if}
    </div>
  </footer>
  {/if}
</div>

{#if filterModalField && activeDataset}
  <FilterModal
    datasetId={activeDataset.id}
    field={filterModalField}
    onApply={handleApplyFilter}
    onClose={() => (filterModalField = null)}
  />
{/if}

{#if showCalcModal && activeDataset}
  <CalcFieldModal
    datasetId={activeDataset.id}
    existingCalcs={spec.calculated_fields}
    onAdd={handleAddCalcField}
    onRemove={handleRemoveCalcField}
    onClose={() => (showCalcModal = false)}
  />
{/if}

{#if showJoinModal}
  <JoinModal
    {datasets}
    onCreated={handleJoinCreated}
    onClose={() => (showJoinModal = false)}
  />
{/if}

{#if showDbModal}
  <DbConnectModal
    onLoaded={handleDbLoaded}
    onClose={() => (showDbModal = false)}
  />
{/if}

{#if showMcpModal}
  <McpSetupModal onClose={() => (showMcpModal = false)} />
{/if}

{#if csvImportPaths && csvImportPaths.length > 0}
  <CsvImportModal
    paths={csvImportPaths}
    onImported={handleCsvImported}
    onClose={() => (csvImportPaths = null)}
  />
{/if}

{#if renameTargetId}
  <div
    class="modal-backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) cancelRenameSheet();
    }}
  >
    <div class="legend-modal" role="dialog" aria-modal="true" aria-label="Rename Sheet">
      <form
        onsubmit={(e) => {
          e.preventDefault();
          submitRenameSheet();
        }}
      >
        <div class="legend-modal-hdr">
          <h3>Rename Sheet</h3>
          <button class="act-close" type="button" aria-label="Close" onclick={cancelRenameSheet}>×</button>
        </div>
        <div class="legend-modal-body">
          <label class="legend-field">
            <span class="legend-col-name">Sheet name</span>
            <input
              bind:this={renameInputEl}
              class="input"
              type="text"
              maxlength="80"
              placeholder="Enter sheet name"
              bind:value={renameDraft}
            />
          </label>
        </div>
        <div class="legend-modal-ftr" style="gap: 8px;">
          <button class="btn btn-sm" type="button" onclick={cancelRenameSheet}>Cancel</button>
          <button
            class="btn btn-sm btn-primary"
            type="submit"
            disabled={!renameDraft.trim()}
          >
            Save
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}

{#if showLegendModal && vizResult}
  <div
    class="modal-backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) showLegendModal = false;
    }}
  >
    <div
      bind:this={legendModalEl}
      class="legend-modal"
      role="dialog"
      aria-modal="true"
      aria-label="Edit Legend Labels"
      tabindex="-1"
    >
      <div class="legend-modal-hdr">
        <h3>Edit Legend Labels</h3>
        <button class="act-close" type="button" aria-label="Close" onclick={() => (showLegendModal = false)}>×</button>
      </div>
      <div class="legend-modal-body">
        {#each vizResult.columns.filter((c) => c.role === "measure") as col (col.name)}
          <label class="legend-field">
            <span class="legend-col-name mono">{col.name}</span>
            <input
              class="input"
              type="text"
              placeholder={col.name}
              value={spec.options?.metric_labels?.[col.name] ?? ""}
              oninput={(e) => {
                const val = (e.currentTarget as HTMLInputElement).value;
                const next = cloneSpec(spec);
                const labels = { ...(next.options?.metric_labels ?? {}) };
                if (val.trim()) labels[col.name] = val;
                else delete labels[col.name];
                next.options = { ...(next.options ?? {}), metric_labels: labels };
                commitStyleSpec(next, false);
              }}
            />
          </label>
        {/each}
      </div>
      <div class="legend-modal-ftr">
        <button class="btn btn-sm" type="button" onclick={() => (showLegendModal = false)}>Done</button>
      </div>
    </div>
  </div>
{/if}

{#if tabMenu}
  <button
    class="ctx-backdrop"
    type="button"
    aria-label="Close tab menu"
    onclick={() => (tabMenu = null)}
  ></button>
  <div class="tab-ctx-menu" role="menu" style="left:{tabMenu.x}px; top:{tabMenu.y}px;">
    <button type="button" onclick={() => tabMenu && renameSheetPrompt(tabMenu.sheetId)}>
      Rename Sheet
    </button>
    <button type="button" onclick={() => tabMenu && duplicateSheet(tabMenu.sheetId)}>
      Duplicate Sheet
    </button>
    <div class="ctx-sep"></div>
    <button
      type="button"
      class="danger"
      disabled={sheets.length <= 1}
      onclick={() => tabMenu && removeSheet(tabMenu.sheetId)}
    >
      Delete Sheet
    </button>
  </div>
{/if}

{#if appMenu}
  <button
    class="ctx-backdrop"
    type="button"
    aria-label="Close menu"
    onclick={() => (appMenu = null)}
  ></button>
  <div class="tab-ctx-menu" role="menu" style="left:{appMenu.x}px; top:{appMenu.y}px;">
    <button
      type="button"
      disabled={!activeDataset || isDashboard}
      onclick={() => {
        appMenu = null;
        runQuery(0);
      }}
    >
      <span>Refresh</span>
      <span class="ctx-key">Ctrl+R</span>
    </button>
    <button
      type="button"
      disabled={!activeDataset}
      onclick={() => {
        appMenu = null;
        handleSaveProject();
      }}
    >
      <span>Save Project</span>
      <span class="ctx-key">Ctrl+S</span>
    </button>
    <button
      type="button"
      onclick={() => {
        appMenu = null;
        handleExport("pdf");
      }}
    >
      <span>Export PDF</span>
      <span class="ctx-key">Ctrl+P</span>
    </button>
    <button
      type="button"
      disabled={!activeDataset || isDashboard}
      onclick={() => {
        appMenu = null;
        handleCopyImage();
      }}
    >
      <span>Copy as Image</span>
    </button>
    {#if !isDashboard && vizResult}
      {@const legendOn = spec.options?.show_legend ?? ((vizResult.columns.filter((c) => c.role === "measure").length > 1) || spec.chart_type === "pie" || spec.chart_type === "donut")}
      {@const gridOn = spec.options?.show_gridlines ?? true}
      {@const axisOn = spec.options?.show_axis_lines ?? true}
      <div class="ctx-sep"></div>
      <button
        type="button"
        onclick={() => {
          updateVizOption({ show_legend: !legendOn });
          appMenu = null;
        }}
      >
        <span>{legendOn ? "Hide Legend" : "Show Legend"}</span>
        <span class="ctx-check">{legendOn ? "✓" : ""}</span>
      </button>
      <div class="ctx-pos-row" role="group" aria-label="Legend position">
        {#each ["top", "bottom", "left", "right"] as pos (pos)}
          <button
            type="button"
            class="ctx-pos-btn"
            class:active={(spec.options?.legend_position ?? (spec.chart_type === "pie" || spec.chart_type === "donut" ? "bottom" : "top")) === pos}
            onclick={() => {
              updateVizOption({ show_legend: true, legend_position: pos as "top" | "bottom" | "left" | "right" });
              appMenu = null;
            }}
          >
            {pos[0].toUpperCase()}
          </button>
        {/each}
      </div>
      <button
        type="button"
        onclick={() => {
          appMenu = null;
          openLegendModal();
        }}
      >
        <span>Edit Legend Labels...</span>
      </button>
      <button
        type="button"
        onclick={() => {
          updateVizOption({ show_gridlines: !gridOn });
          appMenu = null;
        }}
      >
        <span>{gridOn ? "Hide Gridlines" : "Show Gridlines"}</span>
        <span class="ctx-check">{gridOn ? "✓" : ""}</span>
      </button>
      <button
        type="button"
        onclick={() => {
          updateVizOption({ show_axis_lines: !axisOn });
          appMenu = null;
        }}
      >
        <span>{axisOn ? "Hide Axis Lines" : "Show Axis Lines"}</span>
        <span class="ctx-check">{axisOn ? "✓" : ""}</span>
      </button>
    {/if}
    <div class="ctx-sep"></div>
    <button
      type="button"
      onclick={() => {
        appMenu = null;
        toggleFullscreen();
      }}
    >
      <span>{isFullscreen ? "Exit Full Screen" : "Full Screen"}</span>
      <span class="ctx-key">F11</span>
    </button>
  </div>
{/if}

{#if confirmModal}
  <div
    class="modal-backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) settleConfirm(false);
    }}
  >
    <div
      class="legend-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="confirm-modal-title"
      aria-describedby="confirm-modal-desc"
    >
      <div class="legend-modal-hdr">
        <h3 id="confirm-modal-title">{confirmModal.title}</h3>
        <button class="act-close" type="button" aria-label="Close" onclick={() => settleConfirm(false)}>×</button>
      </div>
      <div class="legend-modal-body">
        <p id="confirm-modal-desc" class="confirm-desc">{confirmModal.message}</p>
      </div>
      <div class="legend-modal-ftr" style="gap: 8px;">
        <button
          bind:this={confirmCancelBtnEl}
          class="btn btn-sm"
          type="button"
          onclick={() => settleConfirm(false)}
        >
          Cancel
        </button>
        <button class="btn btn-sm btn-primary" type="button" onclick={() => settleConfirm(true)}>
          {confirmModal.confirmLabel}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if showTour}
  <GuidedTour
    onClose={() => (showTour = false)}
    onEnsureView={(view) => {
      showWelcome = false;
      if (view === "sheet") {
        inspectorOpen = true;
        if (isDashboard) switchToSheet(sheets[0].id);
      } else if (view === "dashboard" && !isDashboard) {
        switchToSheet("__dashboard__");
      }
    }}
  />
{/if}

{#if dragSnap.active && dragSnap.payload}
  <div
    class="drag-ghost pill"
    class:pill-dim={dragSnap.payload.item.role === "dimension"}
    class:pill-meas={dragSnap.payload.item.role === "measure"}
    style="left:{dragSnap.x + 12}px; top:{dragSnap.y + 10}px;"
  >
    {dragSnap.payload.item.field}
  </div>
{/if}

<style>
  .shell {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    background: var(--bg-app);
  }

  .toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    height: 36px;
    padding: 0 8px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .toolbar-group {
    display: flex;
    align-items: center;
    gap: 3px;
    flex-shrink: 0;
  }

  .toolbar-scroll {
    flex: 1;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .btn-compact {
    height: 24px;
    padding: 0 7px;
    font-size: 11.5px;
    gap: 4px;
  }

  .brand {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 3px 8px 3px 6px;
    border: 1px solid transparent;
    border-radius: var(--radius-xs);
    background: transparent;
    cursor: pointer;
    transition: background 120ms ease, border-color 120ms ease;
  }

  .brand:hover:not(.welcome-brand) {
    background: var(--bg-surface-subtle);
    border-color: var(--border-subtle);
  }

  .brand.welcome-brand {
    background: transparent;
    border-color: transparent;
  }

  .brand-mark {
    width: 20px;
    height: 20px;
    display: block;
    flex-shrink: 0;
  }

  .brand-name {
    font-size: 13px;
    font-weight: 600;
    letter-spacing: -0.01em;
    color: var(--text-primary);
  }

  .divider-v {
    width: 1px;
    height: 18px;
    margin: 0 4px;
    background: var(--border-subtle);
  }

  .toast {
    padding: 3px 8px;
    margin-right: 4px;
    border-radius: var(--radius-xs);
    background: var(--accent-soft);
    color: var(--text-primary);
    font-size: 11px;
  }

  .update-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    padding: 0 7px 0 9px;
    margin-right: 4px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--pill-meas-border);
    background: var(--pill-meas-bg);
    color: var(--pill-meas-text);
    font-size: 11px;
    font-weight: 600;
    white-space: nowrap;
  }

  .update-pill a {
    color: inherit;
    text-decoration: none;
  }

  .update-pill a:hover {
    text-decoration: underline;
  }

  .update-x {
    padding: 0 1px;
    border: none;
    background: transparent;
    color: inherit;
    font-size: 12px;
    line-height: 1;
    cursor: pointer;
    opacity: 0.75;
  }

  .update-x:hover {
    opacity: 1;
  }

  .export-wrap {
    position: relative;
  }

  .export-menu {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    z-index: 60;
    display: flex;
    flex-direction: column;
    min-width: 165px;
    padding: 4px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    box-shadow: var(--shadow-floating);
  }

  .export-menu button {
    padding: 5px 9px;
    border: none;
    border-radius: var(--radius-xs);
    background: transparent;
    font-size: 12px;
    text-align: left;
    color: var(--text-primary);
    cursor: pointer;
  }

  .export-menu button:hover {
    background: var(--bg-surface-subtle);
  }

  .workspace {
    display: flex;
    flex: 1;
    min-height: 0;
    min-width: 0;
  }

  .pane-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 32px;
    padding: 0 12px;
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .center {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  .shelves {
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .canvas-area {
    display: flex;
    flex: 1;
    gap: 12px;
    padding: 12px;
    min-height: 0;
    min-width: 0;
  }

  .marks-strip {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 158px;
    flex-shrink: 0;
  }

  .strip-card {
    padding: 10px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }

  .strip-card.drop-active {
    border-color: var(--accent);
    border-style: dashed;
    background: var(--accent-soft);
  }

  .strip-empty {
    margin: 8px 0 0;
    font-size: 11px;
    color: var(--text-muted);
  }

  .filter-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 8px;
  }

  .filter-chip {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    padding: 3px 6px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--pill-filter-border);
    background: var(--pill-filter-bg);
    font-size: 11px;
    color: var(--pill-filter-text);
  }

  .filter-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .marks-grid {
    display: flex;
    flex-direction: column;
    gap: 5px;
    margin-top: 8px;
  }

  .mark-slot {
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    text-align: center;
    gap: 2px;
    min-height: 30px;
    padding: 4px 8px;
    border-radius: var(--radius-sm);
    border: 1px dashed var(--border-default);
    background: var(--bg-surface-subtle);
    font-size: 11px;
    line-height: 1;
    color: var(--text-secondary);
  }

  .mark-slot.filled {
    align-items: stretch;
    text-align: left;
    border-style: solid;
    background: var(--bg-surface);
  }

  .mark-slot.drop-active {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .mark-title {
    font-size: 10px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.03em;
    color: var(--text-muted);
  }

  .mark-val {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    color: var(--text-primary);
    font-weight: 500;
  }

  .mark-field {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chip-x {
    padding: 0 2px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 12px;
    line-height: 1;
    cursor: pointer;
  }

  .chip-x:hover {
    color: var(--status-danger);
  }

  .inspector {
    display: flex;
    flex-direction: column;
    width: var(--inspector-w);
    height: 100%;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    background: var(--bg-surface);
    border-left: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .inspector-rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 34px;
    padding-top: 4px;
    background: var(--bg-surface);
    border-left: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .inspector-toggle-btn {
    width: 24px;
    height: 24px;
  }

  .chart-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
    padding: 10px 12px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .chart-btn {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 3px;
    height: 46px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    font-size: 10.5px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .chart-btn:hover {
    background: var(--bg-surface-subtle);
    color: var(--text-primary);
  }

  .chart-btn.active {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--text-inverse);
  }

  .inspector-section {
    padding: 12px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .ctrl-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 8px;
  }

  .bg-row {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
    margin-top: 8px;
  }

  .bg-swatch {
    width: 19px;
    height: 19px;
    border-radius: 9999px;
    border: 1px solid rgba(0, 0, 0, 0.16);
    padding: 0;
    cursor: pointer;
  }

  .bg-swatch.selected {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .bg-picker {
    width: 24px;
    height: 21px;
    padding: 0;
    border: 1px solid var(--border-default);
    border-radius: var(--radius-xs);
    background: transparent;
    cursor: pointer;
  }

  .palette-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 5px;
    margin-top: 8px;
  }

  .palette-chip {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    padding: 6px 7px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    cursor: pointer;
  }

  .palette-chip:hover {
    background: var(--bg-surface-subtle);
  }

  .palette-chip.selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }

  .palette-dots {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .palette-dot {
    width: 9px;
    height: 9px;
    border-radius: 9999px;
  }

  .palette-name {
    font-size: 11px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .toggle-stack {
    display: flex;
    flex-direction: column;
    gap: 7px;
    margin-top: 8px;
  }

  .insp-check {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    color: var(--text-primary);
    cursor: pointer;
  }

  .insp-item {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .insp-hint {
    font-size: 10.5px;
    color: var(--text-muted);
    padding-left: 20px;
    opacity: 0;
    max-height: 0;
    overflow: hidden;
    transition: opacity 150ms ease, max-height 150ms ease;
  }

  .insp-item:hover .insp-hint,
  .insp-item:focus-within .insp-hint {
    opacity: 1;
    max-height: 24px;
  }

  .seg-row {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 3px;
  }

  .seg-btn {
    padding: 4px 2px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    font-size: 11px;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .seg-btn.active {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--text-inverse);
    font-weight: 500;
  }

  .ctx-check {
    font-size: 11px;
    font-weight: 700;
    color: var(--accent);
  }

  .ctx-pos-row {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 3px;
    padding: 2px 6px 4px;
  }

  .ctx-pos-btn {
    justify-content: center !important;
    padding: 3px 0 !important;
    gap: 0 !important;
    border: 1px solid var(--border-subtle) !important;
    font-size: 10.5px !important;
    font-weight: 600;
    color: var(--text-secondary) !important;
  }

  .ctx-pos-btn.active {
    background: var(--accent) !important;
    border-color: var(--accent) !important;
    color: var(--text-inverse) !important;
  }

  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 120;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(24, 24, 27, 0.25);
  }

  .legend-modal {
    width: 340px;
    max-width: calc(100vw - 32px);
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    box-shadow: var(--shadow-floating);
    overflow: hidden;
  }

  .legend-modal-hdr {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .legend-modal-hdr h3 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }

  .act-close {
    border: none;
    background: transparent;
    font-size: 16px;
    color: var(--text-muted);
    cursor: pointer;
    line-height: 1;
  }

  .legend-modal-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    max-height: 300px;
    overflow: auto;
  }

  .legend-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .legend-col-name {
    font-size: 11px;
    color: var(--text-secondary);
  }

  .confirm-desc {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--text-secondary);
  }

  .legend-modal-ftr {
    display: flex;
    justify-content: flex-end;
    padding: 8px 14px;
    border-top: 1px solid var(--border-subtle);
    background: var(--bg-surface-subtle);
  }

  .statusbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: var(--statusbar-h);
    padding: 0 10px 0 0;
    background: var(--bg-surface);
    border-top: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .tabs {
    display: flex;
    align-items: stretch;
    flex: 1;
    min-width: 0;
    height: 100%;
    overflow-x: auto;
  }

  .tab-wrap {
    display: inline-flex;
    align-items: center;
    border-right: 1px solid var(--border-subtle);
  }

  .tab-wrap.active {
    background: var(--bg-app);
    box-shadow: inset 0 -2px 0 var(--accent);
  }

  .tab {
    display: inline-flex;
    align-items: center;
    height: 100%;
    padding: 0 10px;
    border: none;
    background: transparent;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
    white-space: nowrap;
  }

  .tab-wrap.active .tab,
  .tab.active {
    color: var(--text-primary);
  }

  .tab-x {
    padding: 0 6px 0 0;
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 12px;
    cursor: pointer;
  }

  .tab-x:hover {
    color: var(--status-danger);
  }

  .tab-add {
    width: 30px;
    padding: 0;
    justify-content: center;
    border-right: 1px solid var(--border-subtle);
  }

  .dash-tab {
    border-right: 1px solid var(--border-subtle);
  }

  .dash-tab.active {
    background: var(--bg-app);
    box-shadow: inset 0 -2px 0 var(--accent);
  }

  .status-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-left: 12px;
    padding-right: 4px;
    flex-shrink: 0;
    font-size: 11px;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .dot {
    color: var(--border-strong);
  }

  .drag-ghost {
    position: fixed;
    z-index: 9999;
    pointer-events: none;
    box-shadow: var(--shadow-floating);
    opacity: 0.94;
  }

  .ctx-backdrop {
    position: fixed;
    inset: 0;
    z-index: 95;
    border: none;
    background: transparent;
    padding: 0;
  }

  .tab-ctx-menu {
    position: fixed;
    z-index: 100;
    display: flex;
    flex-direction: column;
    min-width: 156px;
    padding: 4px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    box-shadow: var(--shadow-floating);
  }

  .tab-ctx-menu button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 18px;
    padding: 6px 10px;
    border: none;
    border-radius: var(--radius-xs);
    background: transparent;
    font-size: 12px;
    text-align: left;
    color: var(--text-primary);
    cursor: pointer;
    white-space: nowrap;
  }

  .ctx-key {
    font-size: 11px;
    color: var(--text-muted);
  }

  .tab-ctx-menu button:hover:not(:disabled) {
    background: var(--bg-surface-subtle);
  }

  .tab-ctx-menu button.danger {
    color: var(--status-danger);
  }

  .tab-ctx-menu button.danger:hover:not(:disabled) {
    background: var(--status-danger-bg);
  }

  .tab-ctx-menu button:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .ctx-sep {
    height: 1px;
    margin: 4px 2px;
    background: var(--border-subtle);
  }

  .agent-live-wrap {
    position: relative;
    display: inline-flex;
    align-items: center;
  }

  .agent-live-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 210px;
    height: 24px;
    padding: 0 9px;
    border-radius: 999px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface-subtle);
    color: var(--text-primary);
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
  }

  .agent-live-pill.working {
    border-color: var(--pill-dim-border);
    background: var(--status-info-bg);
    color: var(--status-info);
  }

  .agent-live-pill.done {
    border-color: var(--pill-meas-border);
    background: var(--status-success-bg);
    color: var(--status-success);
  }

  .agent-live-pill.error {
    border-color: color-mix(in srgb, var(--status-danger) 35%, var(--bg-surface));
    background: var(--status-danger-bg);
    color: var(--status-danger);
  }

  .agent-live-pill.pending {
    border-color: color-mix(in srgb, var(--status-warning) 55%, var(--bg-surface));
    background: var(--status-warning-bg);
    color: var(--status-warning);
  }

  .agent-live-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .agent-dot {
    width: 7px;
    height: 7px;
    border-radius: 999px;
    flex-shrink: 0;
    background: var(--border-strong);
  }

  .agent-dot.small {
    margin-top: 4px;
  }

  .agent-dot.working {
    background: var(--pill-dim-icon);
  }

  @media (prefers-reduced-motion: no-preference) {
    .agent-dot.working {
      animation: agentPulse 1.1s ease-in-out infinite;
    }
  }

  .agent-dot.done {
    background: var(--pill-meas-icon);
  }

  .agent-dot.error {
    background: var(--status-danger);
  }

  @keyframes agentPulse {
    0%, 100% { opacity: 1; transform: scale(1); }
    50% { opacity: 0.45; transform: scale(0.8); }
  }

  .agent-live-popover {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    z-index: 60;
    width: 300px;
    padding: 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    box-shadow: 0 12px 28px rgba(15, 23, 42, 0.14);
  }

  .agent-live-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
    font-size: 11px;
    font-weight: 700;
    color: var(--text-primary);
  }

  .agent-live-close {
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 15px;
    line-height: 1;
    cursor: pointer;
  }

  .agent-live-list {
    display: flex;
    flex-direction: column;
    gap: 7px;
    max-height: 220px;
    overflow-y: auto;
  }

  .agent-live-item {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    font-size: 11px;
  }

  .agent-live-body {
    min-width: 0;
    flex: 1;
  }

  .agent-live-title {
    color: var(--text-primary);
    font-weight: 500;
  }

  .agent-live-detail {
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .agent-open-btn {
    width: 100%;
    justify-content: center;
    margin-top: 9px;
  }

  .agent-open-btn.pending {
    border-color: color-mix(in srgb, var(--status-warning) 55%, var(--bg-surface));
    background: var(--status-warning-bg);
    color: var(--status-warning);
  }
</style>
