<script lang="ts">
  import { executeViz, getFieldValues, queryTablePage } from "../lib/ipc";
  import type {
    DatasetMeta,
    DateGranularity,
    FilterSpec,
    ProjectDashboard,
    TablePage,
    TextStyle,
    VizResult,
    VizSpec,
  } from "../lib/types";
  import { makeRequestId } from "../lib/utils/format";
  import ChartCanvas from "./ChartCanvas.svelte";
  import Icon from "./Icon.svelte";
  import TextStylePopover from "./TextStylePopover.svelte";

  export interface DashboardSheetItem {
    id: string;
    name: string;
    spec: VizSpec;
  }

  interface DashWidget {
    id: string;
    kind: "sheet" | "text" | "divider" | "blank";
    sheetId?: string;
    text?: string;
    textStyle?: TextStyle;
    bgColor?: string;
    borderColor?: string;
    showBorder?: boolean;
    // Tiled mode (12-column grid)
    colSpan: number;
    heightPx: number;
    // Floating mode
    x: number;
    y: number;
    w: number;
    h: number;
  }

  interface Props {
    sheets: DashboardSheetItem[];
    datasets?: DatasetMeta[];
    savedDashboard?: ProjectDashboard;
    onDashboardChange?: (dash: ProjectDashboard) => void;
    crossFilter: { field: string; value: string; date_part?: DateGranularity } | null;
    fullscreen?: boolean;
    onCrossFilter: (filter: { field: string; value: string; date_part?: DateGranularity } | null) => void;
    onOpenSheet: (sheetId: string) => void;
  }

  let {
    sheets,
    datasets = [],
    savedDashboard,
    onDashboardChange,
    crossFilter,
    fullscreen = false,
    onCrossFilter,
    onOpenSheet,
  }: Props = $props();

  let sideTab = $state<"dashboard" | "layout">("dashboard");
  let layoutMode = $state<"tiled" | "floating">("tiled");
  let sizeMode = $state<"auto" | "1280x720" | "1600x900" | "1120x790">("auto");
  let showTitle = $state(true);
  let dashTitle = $state("Main Dashboard");
  let dashTitleStyle = $state<TextStyle>({ font_size: 16, bold: true, align: "left", color: "#18181B" });
  let dashBgColor = $state("#F7F7F8");
  const safeDashBg = $derived(sanitizeHexColor(dashBgColor));
  let globalFilterField = $state("");
  let globalFilterValue = $state("");
  let globalFilterOptions = $state<string[]>([]);

  const availableGlobalFields = $derived.by(() => {
    const set = new Set<string>();
    for (const sh of sheets) {
      for (const c of sh.spec.columns) {
        if (c.role === "dimension") set.add(c.field);
      }
      for (const r of sh.spec.rows) {
        if (r.role === "dimension") set.add(r.field);
      }
      if (sh.spec.marks.color?.role === "dimension") {
        set.add(sh.spec.marks.color.field);
      }
    }
    return [...set];
  });

  function sheetHasField(sh: DashboardSheetItem, fieldName: string): boolean {
    if (!fieldName) return false;
    if (sh.spec.calculated_fields?.some((cf) => cf.name === fieldName)) {
      return true;
    }
    const ds = datasets.find((d) => d.id === sh.spec.dataset_id);
    if (ds) {
      return ds.fields.some((f) => f.name === fieldName);
    }
    // Fallback when datasets prop is not supplied
    if (sh.spec.columns.some((c) => c.field === fieldName)) return true;
    if (sh.spec.rows.some((r) => r.field === fieldName)) return true;
    if (sh.spec.marks.color?.field === fieldName) return true;
    if (sh.spec.marks.size?.field === fieldName) return true;
    if (sh.spec.marks.label?.field === fieldName) return true;
    if (sh.spec.marks.tooltip?.some((t) => t.field === fieldName)) return true;
    if (sh.spec.filters.some((f) => f.field === fieldName)) return true;
    return false;
  }

  let globalOptSeq = 0;
  async function loadGlobalOptions(field: string) {
    globalFilterValue = "";
    const seq = ++globalOptSeq;
    if (!field) {
      globalFilterOptions = [];
      return;
    }
    const ownerSheet = sheets.find(
      (s) => s.spec.dataset_id && sheetHasField(s, field)
    );
    const dsId = ownerSheet?.spec.dataset_id;
    if (!dsId) {
      globalFilterOptions = [];
      return;
    }
    try {
      const vals = await getFieldValues(dsId, field, undefined, 100);
      if (seq === globalOptSeq) {
        globalFilterOptions = vals;
      }
    } catch {
      if (seq === globalOptSeq) {
        globalFilterOptions = [];
      }
    }
  }
  let styleMenu = $state<{ target: "title" | string; x: number; y: number } | null>(null);
  let selectedId = $state<string | null>(null);

  const bgSwatches = ["#FFFFFF", "#F7F7F8", "#EFF6FF", "#F0FDF4", "#FEFCE8", "#18181B"];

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

  function toCssTextStyle(s?: TextStyle, fallbackSize = 14, fallbackBold = false): string {
    const family =
      s?.font_family === "serif"
        ? "Georgia, 'Times New Roman', serif"
        : s?.font_family === "mono"
          ? "var(--font-mono)"
          : "var(--font-sans)";
    const size = sanitizeFontSize(s?.font_size, fallbackSize);
    const weight = (s?.bold ?? fallbackBold) ? 600 : 400;
    const style = s?.italic ? "italic" : "normal";
    const color = sanitizeHexColor(s?.color) ?? "var(--text-primary)";
    const align = sanitizeAlign(s?.align);
    return `font-family:${family};font-size:${size}px;font-weight:${weight};font-style:${style};color:${color};text-align:${align};`;
  }
  const DASH_TABLE_PAGE_SIZE = 50;
  let widgets = $state<DashWidget[]>([]);
  let results = $state<Record<string, VizResult | null>>({});
  let tablePages = $state<Record<string, TablePage | null>>({});

  const TITLE_WIDGET_ID = "__dash_title__";
  const TILED_GAP_PX = 10;
  const STAGE_PRESETS: Record<Exclude<typeof sizeMode, "auto">, { w: number; h: number }> = {
    "1280x720": { w: 1280, h: 720 },
    "1600x900": { w: 1600, h: 900 },
    "1120x790": { w: 1120, h: 790 },
  };
  const SPAN_PRESETS = [
    { span: 4, label: "1/3" },
    { span: 6, label: "1/2" },
    { span: 8, label: "2/3" },
    { span: 12, label: "Full" },
  ] as const;

  function widgetGuardrails(kind: DashWidget["kind"]): {
    minSpan: number;
    minH: number;
    defaultSpan: number;
    defaultH: number;
  } {
    switch (kind) {
      case "sheet":
        return { minSpan: 4, minH: 220, defaultSpan: 6, defaultH: 320 };
      case "text":
        return { minSpan: 2, minH: 56, defaultSpan: 6, defaultH: 72 };
      case "divider":
        return { minSpan: 3, minH: 24, defaultSpan: 12, defaultH: 24 };
      case "blank":
        return { minSpan: 1, minH: 24, defaultSpan: 4, defaultH: 120 };
    }
  }

  let measureCtx: CanvasRenderingContext2D | null = null;
  function measureTextWidth(
    text: string,
    s?: TextStyle,
    fallbackSize = 13,
    fallbackBold = false
  ): number {
    const fontSize = s?.font_size ?? fallbackSize;
    const weight = (s?.bold ?? fallbackBold) ? "600" : "400";
    const italic = s?.italic ? "italic " : "";
    const family =
      s?.font_family === "serif"
        ? "Georgia, 'Times New Roman', serif"
        : s?.font_family === "mono"
          ? "ui-monospace, SFMono-Regular, Consolas, monospace"
          : "Inter, 'Segoe UI', system-ui, sans-serif";
    const lines = (text || " ").split(/\r?\n/);
    const longest = lines.reduce((a, b) => (a.length >= b.length ? a : b), "");
    if (typeof document !== "undefined") {
      if (!measureCtx) {
        const c = document.createElement("canvas");
        measureCtx = c.getContext("2d");
      }
      if (measureCtx) {
        measureCtx.font = `${italic}${weight} ${fontSize}px ${family}`;
        return Math.ceil(measureCtx.measureText(longest).width);
      }
    }
    return Math.ceil(longest.length * fontSize * 0.6);
  }

  function getColStepPx(): number {
    const fallbackW = sizeMode !== "auto" ? STAGE_PRESETS[sizeMode].w : 960;
    const gridW = gridEl?.clientWidth || canvasEl?.clientWidth || fallbackW;
    return Math.max(20, (gridW + TILED_GAP_PX) / 12);
  }

  function getWidgetMinPx(w: DashWidget): { minW: number; minH: number } {
    const headerFloor = 210;
    if (w.kind === "sheet") {
      return { minW: 260, minH: 220 };
    }
    if (w.id === TITLE_WIDGET_ID) {
      const fontSize = w.textStyle?.font_size ?? 16;
      const textW = measureTextWidth(w.text || "Main Dashboard", w.textStyle, 16, true) + 28;
      const minH = Math.max(56, 28 + Math.ceil(fontSize * 1.45) + 20);
      return { minW: Math.max(headerFloor, textW), minH };
    }
    if (w.kind === "text") {
      const fontSize = w.textStyle?.font_size ?? 13;
      const lineCount = Math.max(1, (w.text ?? "").split(/\r?\n/).length);
      const minH = Math.max(56, 28 + lineCount * Math.ceil(fontSize * 1.45) + 20);
      return { minW: Math.max(headerFloor, 200), minH };
    }
    if (w.kind === "divider") {
      return { minW: headerFloor, minH: 24 };
    }
    return { minW: 80, minH: 24 };
  }

  function getWidgetMinSpan(w: DashWidget, colStepPx = getColStepPx()): number {
    const baseMin = widgetGuardrails(w.kind).minSpan;
    if (w.kind === "sheet") {
      return Math.max(4, Math.min(12, Math.ceil(260 / colStepPx)));
    }
    if (w.kind === "divider") return 3;
    if (w.kind === "blank") return 1;
    const { minW } = getWidgetMinPx(w);
    return Math.max(baseMin, Math.min(12, Math.ceil(minW / colStepPx)));
  }

  function clampSpan(kind: DashWidget["kind"], span: number): number {
    const { minSpan } = widgetGuardrails(kind);
    return Math.max(minSpan, Math.min(12, Math.round(span)));
  }

  function clampWidgetSpan(w: DashWidget, span: number, colStepPx = getColStepPx()): number {
    const minSpan = getWidgetMinSpan(w, colStepPx);
    return Math.max(minSpan, Math.min(12, Math.round(span)));
  }

  function clampHeight(kind: DashWidget["kind"], h: number): number {
    const { minH } = widgetGuardrails(kind);
    const maxH = Math.max(minH, canvasMaxHeight);
    return Math.max(minH, Math.min(maxH, Math.round(h)));
  }

  function computeTiledRows(list: DashWidget[]): DashWidget[][] {
    const rows: DashWidget[][] = [];
    let current: DashWidget[] = [];
    let usedCols = 0;
    for (const w of list) {
      const span = Math.max(1, Math.min(12, Math.round(w.colSpan)));
      if (current.length > 0 && usedCols + span > 12) {
        rows.push(current);
        current = [w];
        usedCols = span;
      } else {
        current.push(w);
        usedCols += span;
      }
    }
    if (current.length > 0) rows.push(current);
    return rows;
  }

  function getTiledRowBounds(targetId: string): {
    rowIndex: number;
    rowCount: number;
    otherRowsH: number;
    maxAllowedH: number;
    minH: number;
  } {
    const target = widgets.find((w) => w.id === targetId);
    const minH = target ? getWidgetMinPx(target).minH : 56;
    const rows = computeTiledRows(widgets);
    const rowIndex = rows.findIndex((r) => r.some((w) => w.id === targetId));
    if (rowIndex < 0) {
      return {
        rowIndex: 0,
        rowCount: Math.max(1, rows.length),
        otherRowsH: 0,
        maxAllowedH: Math.max(minH, canvasMaxHeight),
        minH,
      };
    }
    let otherRowsH = 0;
    for (let i = 0; i < rows.length; i++) {
      if (i === rowIndex) continue;
      otherRowsH += rows[i].reduce((m, w) => Math.max(m, w.heightPx), 0);
    }
    otherRowsH += Math.max(0, rows.length - 1) * TILED_GAP_PX;
    const maxAllowedH = Math.max(minH, canvasMaxHeight - otherRowsH);
    return { rowIndex, rowCount: rows.length, otherRowsH, maxAllowedH, minH };
  }

  function fitTiledRowsToCanvas() {
    if (layoutMode !== "tiled" || widgets.length === 0) return;
    const rows = computeTiledRows(widgets);
    const gapsH = Math.max(0, rows.length - 1) * TILED_GAP_PX;
    const totalH = rows.reduce((sum, r) => sum + r.reduce((m, w) => Math.max(m, w.heightPx), 0), 0) + gapsH;
    let excess = totalH - canvasMaxHeight;
    if (excess <= 0) return;

    const patches = new Map<string, number>();
    let guard = 0;
    while (excess > 0 && guard < 100) {
      guard++;
      let reduced = false;
      for (let i = 0; i < rows.length && excess > 0; i++) {
        const row = rows[i];
        const curRowH = row.reduce((m, w) => Math.max(m, patches.get(w.id) ?? w.heightPx), 0);
        const flex = row.filter((w) => w.kind === "sheet" || w.kind === "blank");
        if (flex.length === 0) continue;
        const rowMinH = row.reduce((m, w) => {
          const h = patches.get(w.id) ?? w.heightPx;
          const min = w.kind === "sheet" || w.kind === "blank" ? getWidgetMinPx(w).minH : h;
          return Math.max(m, min);
        }, 0);
        const canCut = curRowH - rowMinH;
        if (canCut <= 0) continue;
        const cut = Math.min(excess, canCut);
        const targetRowH = curRowH - cut;
        for (const fw of flex) {
          const fh = patches.get(fw.id) ?? fw.heightPx;
          if (fh > targetRowH) {
            patches.set(fw.id, Math.max(getWidgetMinPx(fw).minH, targetRowH));
          }
        }
        excess -= cut;
        reduced = true;
      }
      if (!reduced) break;
    }

    if (patches.size > 0) {
      widgets = widgets.map((w) => {
        const nextH = patches.get(w.id);
        return nextH !== undefined && nextH !== w.heightPx ? { ...w, heightPx: nextH } : w;
      });
    }
  }

  function clampWidgetHeight(w: DashWidget, h: number): number {
    const { minH, maxAllowedH } = getTiledRowBounds(w.id);
    return Math.max(minH, Math.min(maxAllowedH, Math.round(h)));
  }

  function wouldOverlap(
    id: string,
    rect: { x: number; y: number; w: number; h: number },
    gap = 6
  ): boolean {
    for (const other of widgets) {
      if (other.id === id) continue;
      const noOverlap =
        rect.x + rect.w + gap <= other.x ||
        other.x + other.w + gap <= rect.x ||
        rect.y + rect.h + gap <= other.y ||
        other.y + other.h + gap <= rect.y;
      if (!noOverlap) return true;
    }
    return false;
  }

  function getFloatingBounds(): { w: number; h: number } {
    const fallbackW = sizeMode !== "auto" ? STAGE_PRESETS[sizeMode].w : 960;
    const w = Math.max(160, Math.floor(gridEl?.clientWidth || canvasEl?.clientWidth || fallbackW));
    const h = Math.max(40, Math.floor(gridEl?.clientHeight || canvasMaxHeight));
    return { w, h };
  }

  function clampFloatingX(x: number, w: number): number {
    const bounds = getFloatingBounds();
    return Math.max(0, Math.min(Math.max(0, bounds.w - w), Math.round(x)));
  }

  function clampFloatingY(y: number, h: number): number {
    const bounds = getFloatingBounds();
    return Math.max(0, Math.min(Math.max(0, bounds.h - h), Math.round(y)));
  }

  function clampFloatingW(w: number, x: number): number {
    const bounds = getFloatingBounds();
    return Math.max(160, Math.min(Math.max(160, bounds.w - x), Math.round(w)));
  }

  function clampFloatingH(h: number, y: number): number {
    const bounds = getFloatingBounds();
    return Math.max(40, Math.min(Math.max(40, bounds.h - y), Math.round(h)));
  }

  function normalizeLegacyColSpan(kind: DashWidget["kind"], raw: number | undefined): number {
    if (raw === 1) return clampSpan(kind, 6);
    if (raw === 2) return clampSpan(kind, 12);
    if (typeof raw === "number" && Number.isFinite(raw)) return clampSpan(kind, raw);
    return widgetGuardrails(kind).defaultSpan;
  }

  function formatSpanLabel(span: number): string {
    const preset = SPAN_PRESETS.find((p) => p.span === span);
    return preset ? preset.label : `${span}/12`;
  }

  // Pointer drag / resize state for Floating & Tiled modes
  let scrollEl = $state<HTMLDivElement | null>(null);
  let headerEl = $state<HTMLDivElement | null>(null);
  let canvasEl = $state<HTMLDivElement | null>(null);
  let gridEl = $state<HTMLDivElement | null>(null);
  let viewportScrollH = $state(0);
  let headerBarH = $state(0);
  let hitLimitId = $state<string | null>(null);

  $effect(() => {
    const sc = scrollEl;
    const hd = headerEl;
    if (!sc || typeof ResizeObserver === "undefined") return;
    const update = () => {
      viewportScrollH = sc.clientHeight;
      headerBarH = hd?.offsetHeight ?? 0;
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(sc);
    if (hd) ro.observe(hd);
    return () => ro.disconnect();
  });

  const canvasMaxHeight = $derived.by(() => {
    const headerReserve = crossFilter ? (headerBarH > 0 ? headerBarH + 10 : 44) : 0;
    if (sizeMode !== "auto") {
      return Math.max(160, Math.floor(STAGE_PRESETS[sizeMode].h - headerReserve));
    }
    const padV = fullscreen ? 20 : 24;
    const avail = viewportScrollH > 0 ? viewportScrollH - padV : 520;
    return Math.max(160, Math.floor(avail - headerReserve));
  });

  $effect(() => {
    void layoutMode;
    void sizeMode;
    void canvasMaxHeight;
    void widgets.length;
    if (initialized && layoutMode === "tiled") {
      fitTiledRowsToCanvas();
    }
  });
  let activeOp = $state<{
    id: string;
    type: "move" | "resize";
    startX: number;
    startY: number;
    origX: number;
    origY: number;
    origW: number;
    origH: number;
    origColSpan: number;
    origHeightPx: number;
    colStepPx: number;
  } | null>(null);

  function makeTitleWidget(): DashWidget {
    return {
      id: TITLE_WIDGET_ID,
      kind: "text",
      text: dashTitle || "Main Dashboard",
      textStyle: dashTitleStyle ?? {
        font_size: 16,
        bold: true,
        align: "left",
        color: "#18181B",
      },
      showBorder: true,
      colSpan: 12,
      heightPx: 56,
      x: 12,
      y: 12,
      w: 560,
      h: 52,
    };
  }

  // Initialize widgets once from savedDashboard or existing sheets
  let initialized = false;
  $effect(() => {
    if (!initialized) {
      if (savedDashboard) {
        initialized = true;
        layoutMode = savedDashboard.layout_mode || "tiled";
        sizeMode = savedDashboard.size_mode || "auto";
        showTitle = savedDashboard.show_title;
        dashTitle = savedDashboard.title || "Main Dashboard";
        if (savedDashboard.title_style) dashTitleStyle = savedDashboard.title_style;
        if (savedDashboard.bg_color) dashBgColor = savedDashboard.bg_color;
        const mapped: DashWidget[] = savedDashboard.widgets.map((w) => ({
          id: w.id,
          kind: w.kind,
          sheetId: w.sheet_id,
          text: w.text,
          textStyle: w.text_style,
          bgColor: w.bg_color,
          borderColor: w.border_color,
          showBorder: w.show_border,
          colSpan: normalizeLegacyColSpan(w.kind, w.col_span),
          heightPx: clampHeight(w.kind, w.height_px || widgetGuardrails(w.kind).defaultH),
          x: w.x,
          y: w.y,
          w: w.w,
          h: w.h,
        }));
        if (savedDashboard.show_title && !mapped.some((w) => w.id === TITLE_WIDGET_ID)) {
          mapped.unshift(makeTitleWidget());
        }
        widgets = mapped;
      } else if (sheets.length > 0) {
        initialized = true;
        const initial: DashWidget[] = sheets.map((sh, idx) => ({
          id: `w_sh_${sh.id}`,
          kind: "sheet",
          sheetId: sh.id,
          colSpan: 6,
          heightPx: 320,
          x: 16 + (idx % 2) * 480,
          y: 16 + Math.floor(idx / 2) * 320,
          w: 460,
          h: 300,
        }));
        if (showTitle) {
          initial.unshift(makeTitleWidget());
        }
        widgets = initial;
      }
    }
  });

  // Sync Dashboard layout back to parent so .tabrust saves everything
  $effect(() => {
    if (!initialized || !onDashboardChange) return;
    onDashboardChange({
      layout_mode: layoutMode,
      size_mode: sizeMode,
      show_title: showTitle,
      title: dashTitle,
      title_style: dashTitleStyle,
      bg_color: dashBgColor,
      widgets: widgets.map((w) => ({
        id: w.id,
        kind: w.kind,
        sheet_id: w.sheetId,
        text: w.text,
        text_style: w.textStyle,
        bg_color: w.bgColor,
        border_color: w.borderColor,
        show_border: w.showBorder,
        col_span: w.colSpan,
        height_px: w.heightPx,
        x: w.x,
        y: w.y,
        w: w.w,
        h: w.h,
      })),
    });
  });

  const placedSheetIds = $derived(
    new Set(widgets.filter((w) => w.kind === "sheet" && w.sheetId).map((w) => w.sheetId!))
  );

  const selectedWidget = $derived(widgets.find((w) => w.id === selectedId) ?? null);

  let refreshSeq = 0;

  function buildSheetFilters(sh: DashboardSheetItem): FilterSpec[] {
    const filters: FilterSpec[] = [...sh.spec.filters];
    if (
      globalFilterField &&
      globalFilterValue &&
      sheetHasField(sh, globalFilterField)
    ) {
      filters.push({ kind: "in", field: globalFilterField, values: [globalFilterValue] });
    }
    if (crossFilter && sheetHasField(sh, crossFilter.field)) {
      filters.push({
        kind: "in",
        field: crossFilter.field,
        values: [crossFilter.value],
        ...(crossFilter.date_part ? { date_part: crossFilter.date_part } : {}),
      });
    }
    return filters;
  }

  async function refreshAll() {
    const seq = ++refreshSeq;
    const next: Record<string, VizResult | null> = {};
    const nextPages: Record<string, TablePage | null> = {};
    for (const sh of sheets) {
      if (seq !== refreshSeq) return;
      if (!sh.spec.dataset_id) {
        next[sh.id] = null;
        nextPages[sh.id] = null;
        continue;
      }
      const hasFields = sh.spec.columns.length > 0 || sh.spec.rows.length > 0;
      if (!hasFields) {
        next[sh.id] = null;
        nextPages[sh.id] = null;
        continue;
      }
      const specWithFilters: VizSpec = { ...sh.spec, filters: buildSheetFilters(sh) };
      if (sh.spec.chart_type === "table") {
        next[sh.id] = null;
        try {
          nextPages[sh.id] = await queryTablePage(
            makeRequestId(),
            specWithFilters,
            0,
            DASH_TABLE_PAGE_SIZE
          );
        } catch {
          nextPages[sh.id] = null;
        }
        continue;
      }
      try {
        const res = await executeViz(makeRequestId(), specWithFilters);
        if (seq !== refreshSeq) return;
        next[sh.id] = res;
        if (res.effective_chart === "table") {
          try {
            nextPages[sh.id] = await queryTablePage(
              makeRequestId(),
              specWithFilters,
              0,
              DASH_TABLE_PAGE_SIZE
            );
          } catch {
            nextPages[sh.id] = null;
          }
        } else {
          nextPages[sh.id] = null;
        }
      } catch {
        next[sh.id] = null;
        nextPages[sh.id] = null;
      }
    }
    if (seq !== refreshSeq) return;
    results = next;
    tablePages = nextPages;
  }

  async function handleTablePageChange(sh: DashboardSheetItem, offset: number) {
    if (!sh.spec.dataset_id) return;
    const seq = refreshSeq;
    const specWithFilters: VizSpec = { ...sh.spec, filters: buildSheetFilters(sh) };
    try {
      const page = await queryTablePage(
        makeRequestId(),
        specWithFilters,
        offset,
        DASH_TABLE_PAGE_SIZE
      );
      if (seq !== refreshSeq) return;
      tablePages = { ...tablePages, [sh.id]: page };
    } catch {
      if (seq !== refreshSeq) return;
      tablePages = { ...tablePages, [sh.id]: null };
    }
  }

  $effect(() => {
    void sheets;
    void crossFilter;
    void globalFilterField;
    void globalFilterValue;
    refreshAll();
  });

  function toggleSheetWidget(sh: DashboardSheetItem) {
    if (placedSheetIds.has(sh.id)) {
      widgets = widgets.filter((w) => !(w.kind === "sheet" && w.sheetId === sh.id));
      if (selectedId && !widgets.some((w) => w.id === selectedId)) {
        selectedId = null;
      }
      return;
    }
    const idx = widgets.length;
    const w: DashWidget = {
      id: `w_sh_${sh.id}_${Date.now()}`,
      kind: "sheet",
      sheetId: sh.id,
      colSpan: 6,
      heightPx: 320,
      x: 24 + (idx % 3) * 32,
      y: 24 + (idx % 3) * 32,
      w: 480,
      h: 310,
    };
    widgets = [...widgets, w];
    selectedId = w.id;
  }

  function addObject(kind: "text" | "divider" | "blank") {
    const g = widgetGuardrails(kind);
    const w: DashWidget = {
      id: `w_${kind}_${Date.now()}`,
      kind,
      text: kind === "text" ? "Enter title or analysis note..." : undefined,
      colSpan: g.defaultSpan,
      heightPx: g.defaultH,
      x: 32,
      y: 32,
      w: kind === "divider" ? 600 : 320,
      h: kind === "divider" ? 20 : kind === "text" ? 76 : 120,
    };
    widgets = [...widgets, w];
    selectedId = w.id;
  }

  function toggleTitle(next: boolean) {
    showTitle = next;
    if (next) {
      if (!widgets.some((w) => w.id === TITLE_WIDGET_ID)) {
        widgets = [makeTitleWidget(), ...widgets];
      }
    } else {
      widgets = widgets.filter((w) => w.id !== TITLE_WIDGET_ID);
      if (selectedId === TITLE_WIDGET_ID) selectedId = null;
    }
  }

  function removeWidget(id: string) {
    widgets = widgets.filter((w) => w.id !== id);
    if (id === TITLE_WIDGET_ID) showTitle = false;
    if (selectedId === id) selectedId = null;
  }

  function moveTiled(id: string, dir: -1 | 1) {
    const idx = widgets.findIndex((w) => w.id === id);
    const nextIdx = idx + dir;
    if (idx < 0 || nextIdx < 0 || nextIdx >= widgets.length) return;
    const copy = [...widgets];
    const [item] = copy.splice(idx, 1);
    copy.splice(nextIdx, 0, item);
    widgets = copy;
  }

  function cycleSpan(id: string) {
    widgets = widgets.map((w) => {
      if (w.id !== id) return w;
      const minSpan = getWidgetMinSpan(w);
      const validPresets = SPAN_PRESETS.filter((p) => p.span >= minSpan);
      if (validPresets.length === 0) return { ...w, colSpan: 12 };
      const nextPreset = validPresets.find((p) => p.span > w.colSpan) ?? validPresets[0];
      return { ...w, colSpan: clampWidgetSpan(w, nextPreset.span) };
    });
  }

  function resetWidgetSize(id: string) {
    widgets = widgets.map((w) => {
      if (w.id !== id) return w;
      const g = widgetGuardrails(w.kind);
      return {
        ...w,
        colSpan: clampWidgetSpan(w, g.defaultSpan),
        heightPx: clampWidgetHeight(w, g.defaultH),
      };
    });
  }

  function updateWidget(id: string, patch: Partial<DashWidget>) {
    let shouldRefit = false;
    widgets = widgets.map((w) => {
      if (w.id !== id) return w;
      const next: DashWidget = { ...w, ...patch };
      if (
        w.kind === "text" &&
        (patch.text !== undefined || patch.textStyle !== undefined)
      ) {
        const { minW, minH } = getWidgetMinPx(next);
        if (layoutMode === "tiled") {
          next.heightPx = clampWidgetHeight(next, Math.max(next.heightPx, minH));
          const neededSpan = clampWidgetSpan(next, next.colSpan);
          if (neededSpan > next.colSpan) next.colSpan = neededSpan;
          shouldRefit = true;
        } else {
          const bounds = getFloatingBounds();
          next.h = Math.max(next.h, Math.min(Math.max(40, bounds.h - next.y), minH));
          next.w = Math.max(next.w, Math.min(Math.max(160, bounds.w - next.x), minW));
        }
      }
      return next;
    });
    if (id === TITLE_WIDGET_ID) {
      if (patch.text !== undefined) dashTitle = patch.text;
      if (patch.textStyle !== undefined) dashTitleStyle = patch.textStyle;
    }
    if (shouldRefit) {
      fitTiledRowsToCanvas();
    }
  }

  function startOp(e: PointerEvent, w: DashWidget, type: "move" | "resize") {
    if (e.button !== 0) return;
    if (type === "move" && layoutMode !== "floating") return;
    e.stopPropagation();
    selectedId = w.id;
    const gridW = gridEl?.clientWidth ?? canvasEl?.clientWidth ?? 960;
    const colStepPx = Math.max(20, (gridW + TILED_GAP_PX) / 12);
    activeOp = {
      id: w.id,
      type,
      startX: e.clientX,
      startY: e.clientY,
      origX: w.x,
      origY: w.y,
      origW: w.w,
      origH: w.h,
      origColSpan: w.colSpan,
      origHeightPx: w.heightPx,
      colStepPx,
    };
  }

  function onWinMove(e: PointerEvent) {
    if (!activeOp) return;
    const dx = e.clientX - activeOp.startX;
    const dy = e.clientY - activeOp.startY;
    const target = widgets.find((w) => w.id === activeOp!.id);
    if (!target) return;
    if (activeOp.type === "move") {
      const rawX = Math.round(activeOp.origX + dx);
      const rawY = Math.round(activeOp.origY + dy);
      const desiredX = clampFloatingX(rawX, target.w);
      const desiredY = clampFloatingY(rawY, target.h);
      let hit = desiredX !== rawX || desiredY !== rawY;
      let nextX = desiredX;
      let nextY = desiredY;
      if (wouldOverlap(target.id, { x: desiredX, y: desiredY, w: target.w, h: target.h })) {
        hit = true;
        if (!wouldOverlap(target.id, { x: desiredX, y: target.y, w: target.w, h: target.h })) {
          nextY = target.y;
        } else if (!wouldOverlap(target.id, { x: target.x, y: desiredY, w: target.w, h: target.h })) {
          nextX = target.x;
        } else {
          nextX = target.x;
          nextY = target.y;
        }
      }
      hitLimitId = hit ? target.id : null;
      updateWidget(activeOp.id, { x: nextX, y: nextY });
    } else if (layoutMode === "tiled") {
      const dCols = Math.round(dx / activeOp.colStepPx);
      const rawSpan = activeOp.origColSpan + dCols;
      const nextSpan = clampWidgetSpan(target, rawSpan, activeOp.colStepPx);
      const snappedH = Math.round((activeOp.origHeightPx + dy) / 20) * 20;
      const nextH = clampWidgetHeight(target, snappedH);
      const hit = nextSpan !== rawSpan || nextH !== snappedH;
      hitLimitId = hit ? target.id : null;
      updateWidget(activeOp.id, { colSpan: nextSpan, heightPx: nextH });
    } else {
      const { minW, minH } = getWidgetMinPx(target);
      const bounds = getFloatingBounds();
      const maxW = Math.max(160, bounds.w - target.x);
      const maxH = Math.max(40, bounds.h - target.y);
      const effMinW = Math.min(minW, maxW);
      const effMinH = Math.min(minH, maxH);
      const rawW = Math.round(activeOp.origW + dx);
      const rawH = Math.round(activeOp.origH + dy);
      const desiredW = Math.max(effMinW, Math.min(maxW, rawW));
      const desiredH = Math.max(effMinH, Math.min(maxH, rawH));
      let hit = desiredW !== rawW || desiredH !== rawH;
      let nextW = desiredW;
      let nextH = desiredH;
      if (wouldOverlap(target.id, { x: target.x, y: target.y, w: desiredW, h: desiredH })) {
        hit = true;
        if (!wouldOverlap(target.id, { x: target.x, y: target.y, w: desiredW, h: target.h })) {
          nextH = target.h;
        } else if (!wouldOverlap(target.id, { x: target.x, y: target.y, w: target.w, h: desiredH })) {
          nextW = target.w;
        } else {
          nextW = target.w;
          nextH = target.h;
        }
      }
      hitLimitId = hit ? target.id : null;
      updateWidget(activeOp.id, { w: nextW, h: nextH });
    }
  }

  function onWinUp() {
    activeOp = null;
    hitLimitId = null;
  }

  const canvasStyle = $derived.by(() => {
    if (fullscreen) return "width:100%;height:100%;min-height:100%;margin:0;";
    if (sizeMode === "1280x720") return "width:1280px;min-height:720px;margin:0 auto;";
    if (sizeMode === "1600x900") return "width:1600px;min-height:900px;margin:0 auto;";
    if (sizeMode === "1120x790") return "width:1120px;min-height:790px;margin:0 auto;";
    return "width:100%;min-height:100%;";
  });

  function getSheet(sheetId?: string) {
    return sheets.find((s) => s.id === sheetId) ?? null;
  }
</script>

<svelte:window onpointermove={onWinMove} onpointerup={onWinUp} onpointercancel={onWinUp} />

<div class="dash-root" class:fullscreen>
  <!-- Left Dashboard Sidebar (hidden in Full Screen) -->
  {#if !fullscreen}
  <aside class="dash-side" aria-label="Dashboard Sidebar">
    <div class="side-tabs">
      <button
        class="side-tab"
        class:active={sideTab === "dashboard"}
        type="button"
        onclick={() => (sideTab = "dashboard")}
      >
        Dashboard
      </button>
      <button
        class="side-tab"
        class:active={sideTab === "layout"}
        type="button"
        onclick={() => (sideTab = "layout")}
      >
        Layout
      </button>
    </div>

    {#if sideTab === "dashboard"}
      <div class="side-body">
        <section class="side-sec">
          <div class="panel-label">Size</div>
          <select class="input" bind:value={sizeMode}>
            <option value="auto">Automatic</option>
            <option value="1280x720">Desktop (1280 × 720)</option>
            <option value="1600x900">Widescreen (1600 × 900)</option>
            <option value="1120x790">A4 Landscape (1120 × 790)</option>
          </select>
        </section>

        <section class="side-sec">
          <div class="panel-label">Sheets</div>
          <div class="sheet-list">
            {#each sheets as sh (sh.id)}
              {@const placed = placedSheetIds.has(sh.id)}
              <label
                class="list-item check-item"
                class:placed
                title={placed ? "Uncheck to hide from dashboard" : "Check to show on dashboard"}
              >
                <input
                  type="checkbox"
                  checked={placed}
                  onchange={() => toggleSheetWidget(sh)}
                />
                <Icon name="column" size={13} />
                <span class="item-name">{sh.name}</span>
              </label>
            {/each}
          </div>
        </section>

        <section class="side-sec">
          <div class="panel-label">Objects</div>
          <div class="obj-list">
            <button class="list-item" type="button" onclick={() => addObject("text")}>
              <Icon name="str" size={13} />
              <span class="item-name">Text</span>
              <span class="item-add">+</span>
            </button>
            <button class="list-item" type="button" onclick={() => addObject("divider")}>
              <Icon name="line" size={13} />
              <span class="item-name">Divider</span>
              <span class="item-add">+</span>
            </button>
            <button class="list-item" type="button" onclick={() => addObject("blank")}>
              <Icon name="table" size={13} />
              <span class="item-name">Blank Spacer</span>
              <span class="item-add">+</span>
            </button>
          </div>
        </section>

        <div class="mode-toggle" role="group" aria-label="Layout Mode">
          <button
            class="mode-btn"
            class:active={layoutMode === "tiled"}
            type="button"
            onclick={() => (layoutMode = "tiled")}
          >
            Tiled
          </button>
          <button
            class="mode-btn"
            class:active={layoutMode === "floating"}
            type="button"
            onclick={() => (layoutMode = "floating")}
          >
            Floating
          </button>
        </div>

        <label class="title-check">
          <input
            type="checkbox"
            checked={showTitle}
            onchange={(e) => toggleTitle((e.currentTarget as HTMLInputElement).checked)}
          />
          <span>Show dashboard title</span>
        </label>

        <section class="side-sec">
          <div class="panel-label">Canvas Background</div>
          <div class="bg-row">
            {#each bgSwatches as hex (hex)}
              <button
                class="bg-swatch"
                class:selected={dashBgColor.toLowerCase() === hex.toLowerCase()}
                type="button"
                style="background:{hex};"
                title={hex}
                aria-label="Canvas background {hex}"
                onclick={() => (dashBgColor = hex)}
              ></button>
            {/each}
            <input
              class="bg-picker"
              type="color"
              aria-label="Custom canvas background"
              bind:value={dashBgColor}
            />
          </div>
        </section>

        {#if availableGlobalFields.length > 0}
          <section class="side-sec" aria-label="Global Dashboard Filter">
            <div class="panel-label">Global Filter</div>
            <div class="gf-stack">
              <select
                class="gf-select"
                bind:value={globalFilterField}
                onchange={() => loadGlobalOptions(globalFilterField)}
              >
                <option value="">Select field...</option>
                {#each availableGlobalFields as fld (fld)}
                  <option value={fld}>{fld}</option>
                {/each}
              </select>
              {#if globalFilterField}
                <select class="gf-select" bind:value={globalFilterValue}>
                  <option value="">All values</option>
                  {#each globalFilterOptions as opt (opt)}
                    <option value={opt}>{opt}</option>
                  {/each}
                </select>
                {#if globalFilterValue}
                  <button
                    class="gf-clear"
                    type="button"
                    onclick={() => (globalFilterValue = "")}
                  >
                    Reset filter
                  </button>
                {/if}
              {/if}
            </div>
          </section>
        {/if}
      </div>
    {:else}
      <div class="side-body">
        {#if !selectedWidget}
          <p class="side-empty">Select a widget on the canvas to edit its position and size.</p>
        {:else}
          <section class="side-sec">
            <div class="panel-label">Selected Item</div>
            <div class="layout-info">
              {selectedWidget.kind === "sheet"
                ? getSheet(selectedWidget.sheetId)?.name ?? "Sheet"
                : selectedWidget.kind.toUpperCase()}
            </div>
          </section>

          {#if layoutMode === "floating"}
            {@const minPx = getWidgetMinPx(selectedWidget)}
            <section class="side-sec">
              <div class="panel-label">Position & Size (px)</div>
              <div class="pos-grid">
                <label class="pos-lbl">X <input class="input tabular-nums" type="number" min="0" value={selectedWidget.x} oninput={(e) => updateWidget(selectedWidget!.id, { x: clampFloatingX(Number((e.currentTarget as HTMLInputElement).value) || 0, selectedWidget!.w) })} /></label>
                <label class="pos-lbl">Y <input class="input tabular-nums" type="number" min="0" value={selectedWidget.y} oninput={(e) => updateWidget(selectedWidget!.id, { y: clampFloatingY(Number((e.currentTarget as HTMLInputElement).value) || 0, selectedWidget!.h) })} /></label>
                <label class="pos-lbl">W <input class="input tabular-nums" type="number" min={minPx.minW} value={selectedWidget.w} onchange={(e) => updateWidget(selectedWidget!.id, { w: Math.max(Math.min(minPx.minW, Math.max(160, getFloatingBounds().w - selectedWidget!.x)), clampFloatingW(Number((e.currentTarget as HTMLInputElement).value) || minPx.minW, selectedWidget!.x)) })} /></label>
                <label class="pos-lbl">H <input class="input tabular-nums" type="number" min={minPx.minH} value={selectedWidget.h} onchange={(e) => updateWidget(selectedWidget!.id, { h: Math.max(Math.min(minPx.minH, Math.max(40, getFloatingBounds().h - selectedWidget!.y)), clampFloatingH(Number((e.currentTarget as HTMLInputElement).value) || minPx.minH, selectedWidget!.y)) })} /></label>
              </div>
            </section>
          {:else}
            {@const g = widgetGuardrails(selectedWidget.kind)}
            {@const minSpan = getWidgetMinSpan(selectedWidget)}
            {@const minPx = getWidgetMinPx(selectedWidget)}
            {@const maxTiledH = getTiledRowBounds(selectedWidget.id).maxAllowedH}
            <section class="side-sec">
              <div class="panel-label">Tiled Size (12-col Grid)</div>
              <div class="span-preset-row" role="group" aria-label="Width presets">
                {#each SPAN_PRESETS as preset (preset.span)}
                  <button
                    class="preset-btn"
                    class:active={selectedWidget.colSpan === preset.span}
                    type="button"
                    disabled={preset.span < minSpan}
                    aria-pressed={selectedWidget.colSpan === preset.span}
                    aria-label="Set width to {preset.label} ({preset.span} columns)"
                    onclick={() => updateWidget(selectedWidget!.id, { colSpan: clampWidgetSpan(selectedWidget!, preset.span) })}
                  >
                    {preset.label}
                  </button>
                {/each}
              </div>
              <div class="pos-grid">
                <label class="pos-lbl">
                  Cols ({minSpan}–12)
                  <input
                    class="input tabular-nums"
                    type="number"
                    min={minSpan}
                    max="12"
                    step="1"
                    value={selectedWidget.colSpan}
                    onchange={(e) => updateWidget(selectedWidget!.id, { colSpan: clampWidgetSpan(selectedWidget!, Number((e.currentTarget as HTMLInputElement).value) || g.defaultSpan) })}
                  />
                </label>
                <label class="pos-lbl">
                  Height (px)
                  <input
                    class="input tabular-nums"
                    type="number"
                    min={minPx.minH}
                    max={maxTiledH}
                    step="20"
                    value={selectedWidget.heightPx}
                    onchange={(e) => updateWidget(selectedWidget!.id, { heightPx: clampWidgetHeight(selectedWidget!, Number((e.currentTarget as HTMLInputElement).value) || g.defaultH) })}
                  />
                </label>
              </div>
              <button class="btn" type="button" onclick={() => resetWidgetSize(selectedWidget!.id)}>
                Reset size
              </button>
            </section>
          {/if}

          <section class="side-sec">
            <div class="panel-label">Card Background & Border</div>
            <div class="bg-row">
              {#each bgSwatches as hex (hex)}
                <button
                  class="bg-swatch"
                  class:selected={(selectedWidget.bgColor ?? "#FFFFFF").toLowerCase() === hex.toLowerCase()}
                  type="button"
                  style="background:{hex};"
                  title={hex}
                  aria-label="Card background {hex}"
                  onclick={() => updateWidget(selectedWidget!.id, { bgColor: hex })}
                ></button>
              {/each}
              <input
                class="bg-picker"
                type="color"
                aria-label="Custom card background"
                value={selectedWidget.bgColor ?? "#FFFFFF"}
                oninput={(e) => updateWidget(selectedWidget!.id, { bgColor: (e.currentTarget as HTMLInputElement).value })}
              />
            </div>
            <label class="title-check">
              <input
                type="checkbox"
                checked={selectedWidget.showBorder ?? true}
                onchange={(e) => updateWidget(selectedWidget!.id, { showBorder: (e.currentTarget as HTMLInputElement).checked })}
              />
              <span>Show card border</span>
            </label>
            {#if selectedWidget.showBorder ?? true}
              <label class="pos-lbl">
                Border Color
                <input
                  class="bg-picker-wide"
                  type="color"
                  value={selectedWidget.borderColor ?? "#E5E7EB"}
                  oninput={(e) => updateWidget(selectedWidget!.id, { borderColor: (e.currentTarget as HTMLInputElement).value })}
                />
              </label>
            {/if}
          </section>

          <button class="btn danger-btn" type="button" onclick={() => removeWidget(selectedWidget!.id)}>
            Remove from Dashboard
          </button>
        {/if}
      </div>
    {/if}
  </aside>
  {/if}

  <!-- Main Dashboard Canvas -->
  <div class="dash-scroll" style={safeDashBg ? `background:${safeDashBg};` : ""} bind:this={scrollEl}>
    <div class="dash-stage" style={canvasStyle} bind:this={canvasEl}>
      {#if crossFilter}
        <div class="dash-header-bar" bind:this={headerEl}>
          <span class="cf-chip">
            Filter: <strong>{crossFilter.field}</strong> = {crossFilter.value}
          </span>
          <button
            class="act-btn"
            type="button"
            aria-label="Clear cross-filter"
            onclick={() => onCrossFilter(null)}
          >
            Clear
          </button>
        </div>
      {/if}

      <div
        bind:this={gridEl}
        class="dash-canvas"
        class:floating={layoutMode === "floating"}
        class:tiled={layoutMode === "tiled"}
        style={!fullscreen ? `height:${canvasMaxHeight}px;max-height:${canvasMaxHeight}px;` : undefined}
        role="presentation"
        onclick={(e) => {
          if (e.target === e.currentTarget && crossFilter) {
            onCrossFilter(null);
          }
        }}
      >
        {#each widgets as w (w.id)}
          {@const sh = w.kind === "sheet" ? getSheet(w.sheetId) : null}
          {@const safeBg = sanitizeHexColor(w.bgColor)}
          {@const safeBorder = sanitizeHexColor(w.borderColor)}
          <article
            class="dash-card"
            class:selected={!fullscreen && selectedId === w.id}
            class:at-limit={!fullscreen && hitLimitId === w.id}
            class:is-divider={w.kind === "divider"}
            style={`${
              layoutMode === "floating"
                ? `left:${w.x}px; top:${w.y}px; width:${w.w}px; height:${w.h}px;`
                : `grid-column: span ${w.colSpan}; height:${w.heightPx}px;`
            }${safeBg ? `background:${safeBg};` : ""}${
              w.showBorder === false
                ? "border-color:transparent;"
                : safeBorder
                  ? `border-color:${safeBorder};`
                  : ""
            }`}
            onpointerdown={() => {
              if (!fullscreen) selectedId = w.id;
            }}
          >
            {#if !fullscreen}
            <header
              class="card-hdr"
              class:draggable={layoutMode === "floating"}
              role="toolbar"
              aria-label="Widget controls"
              tabindex="-1"
              onpointerdown={(e) => startOp(e, w, "move")}
            >
              {#if w.kind === "sheet" && sh}
                <button class="card-name" type="button" onclick={() => onOpenSheet(sh.id)}>
                  {sh.name}
                </button>
              {:else if w.id === TITLE_WIDGET_ID}
                <span class="card-obj-label">Title</span>
              {:else}
                <span class="card-obj-label">{w.kind}</span>
              {/if}

              <div class="card-actions">
                {#if layoutMode === "tiled"}
                  <button class="act-btn" type="button" title="Move up/left" aria-label="Move widget up or left" onclick={() => moveTiled(w.id, -1)}>←</button>
                  <button class="act-btn" type="button" title="Move down/right" aria-label="Move widget down or right" onclick={() => moveTiled(w.id, 1)}>→</button>
                  <button
                    class="act-btn"
                    type="button"
                    title="Cycle width (1/3, 1/2, 2/3, Full)"
                    aria-label="Widget width {formatSpanLabel(w.colSpan)}, click to cycle"
                    onclick={() => cycleSpan(w.id)}
                  >
                    {formatSpanLabel(w.colSpan)}
                  </button>
                {/if}
                <button class="act-btn act-del" type="button" title="Remove widget" onclick={() => removeWidget(w.id)}>×</button>
              </div>
            </header>
            {/if}

            <div class="card-body">
              {#if w.kind === "sheet" && sh}
                <ChartCanvas
                  title={sh.name}
                  spec={sh.spec}
                  result={results[sh.id] ?? null}
                  tablePage={tablePages[sh.id] ?? null}
                  loading={false}
                  error={null}
                  onCancelQuery={() => {}}
                  onTablePageChange={(offset) => handleTablePageChange(sh, offset)}
                  {crossFilter}
                  onClearCrossFilter={() => onCrossFilter(null)}
                  onPointClick={(field, value, datePart) => {
                    if (
                      crossFilter &&
                      crossFilter.field === field &&
                      crossFilter.value === value &&
                      (crossFilter.date_part ?? undefined) === (datePart ?? undefined)
                    ) {
                      onCrossFilter(null);
                    } else {
                      onCrossFilter(
                        datePart ? { field, value, date_part: datePart } : { field, value }
                      );
                    }
                  }}
                />
              {:else if w.kind === "text"}
                <textarea
                  class="text-obj"
                  spellcheck="false"
                  style={toCssTextStyle(w.textStyle, 13, false)}
                  value={w.text ?? ""}
                  title="Right-click to style text"
                  oninput={(e) => updateWidget(w.id, { text: (e.currentTarget as HTMLTextAreaElement).value })}
                  oncontextmenu={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    styleMenu = { target: w.id, x: e.clientX, y: e.clientY };
                  }}
                  placeholder="Enter title or note..."
                ></textarea>
              {:else if w.kind === "divider"}
                <div class="divider-line"></div>
              {:else}
                <div class="blank-obj"></div>
              {/if}
            </div>

            {#if !fullscreen}
              {@const minSpan = getWidgetMinSpan(w)}
              {@const minPx = getWidgetMinPx(w)}
              <div
                class="resize-handle"
                role="slider"
                aria-label={layoutMode === "tiled" ? "Resize widget width and height" : "Resize widget"}
                aria-valuemin={layoutMode === "tiled" ? minSpan : minPx.minW}
                aria-valuemax={layoutMode === "tiled" ? 12 : 2400}
                aria-valuenow={layoutMode === "tiled" ? w.colSpan : w.w}
                aria-valuetext={layoutMode === "tiled" ? `${formatSpanLabel(w.colSpan)}, ${w.heightPx}px` : `${w.w}px`}
                tabindex="0"
                title={layoutMode === "tiled" ? "Drag to resize (snaps to 12-col grid and 20px height)" : "Drag to resize"}
                onpointerdown={(e) => startOp(e, w, "resize")}
                onkeydown={(e) => {
                  if (layoutMode !== "tiled") return;
                  if (e.key === "ArrowRight") {
                    e.preventDefault();
                    updateWidget(w.id, { colSpan: clampWidgetSpan(w, w.colSpan + 1) });
                  } else if (e.key === "ArrowLeft") {
                    e.preventDefault();
                    updateWidget(w.id, { colSpan: clampWidgetSpan(w, w.colSpan - 1) });
                  } else if (e.key === "ArrowDown") {
                    e.preventDefault();
                    updateWidget(w.id, { heightPx: clampWidgetHeight(w, w.heightPx + 20) });
                  } else if (e.key === "ArrowUp") {
                    e.preventDefault();
                    updateWidget(w.id, { heightPx: clampWidgetHeight(w, w.heightPx - 20) });
                  }
                }}
              ></div>
            {/if}
          </article>
        {/each}
      </div>
    </div>
  </div>
</div>

{#if styleMenu}
  {@const activeStyle =
    styleMenu.target === "title"
      ? dashTitleStyle
      : widgets.find((x) => x.id === styleMenu!.target)?.textStyle ?? { font_size: 13, bold: false }}
  <TextStylePopover
    x={styleMenu.x}
    y={styleMenu.y}
    style={activeStyle}
    onChange={(next) => {
      if (!styleMenu) return;
      if (styleMenu.target === "title") {
        dashTitleStyle = next;
      } else {
        updateWidget(styleMenu.target, { textStyle: next });
      }
    }}
    onClose={() => (styleMenu = null)}
  />
{/if}

<style>
  .dash-root {
    display: flex;
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  /* Left Dashboard Sidebar */
  .dash-side {
    display: flex;
    flex-direction: column;
    width: 224px;
    background: var(--bg-surface);
    border-right: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .side-tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    height: 32px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .side-tab {
    border: none;
    background: var(--bg-app);
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .side-tab.active {
    background: var(--bg-surface);
    color: var(--text-primary);
    box-shadow: inset 0 -2px 0 var(--accent);
  }

  .side-body {
    display: flex;
    flex-direction: column;
    gap: 14px;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 12px;
  }

  .side-sec {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .sheet-list,
  .obj-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .list-item {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 26px;
    padding: 0 8px;
    border: none;
    border-radius: var(--radius-xs);
    background: transparent;
    font-size: 12px;
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
  }

  .list-item:hover {
    background: var(--bg-surface-subtle);
  }

  .item-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .item-add {
    color: var(--text-muted);
    font-weight: 600;
  }

  .check-item {
    user-select: none;
  }

  .check-item input[type="checkbox"] {
    margin: 0;
    cursor: pointer;
    accent-color: var(--accent);
    flex-shrink: 0;
  }

  .mode-toggle {
    display: grid;
    grid-template-columns: 1fr 1fr;
    border: 1px solid var(--border-default);
    border-radius: var(--radius-sm);
    overflow: hidden;
  }

  .mode-btn {
    height: 28px;
    border: none;
    background: var(--bg-surface);
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .mode-btn.active {
    background: var(--accent);
    color: var(--text-inverse);
  }

  .title-check {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    color: var(--text-primary);
    cursor: pointer;
  }

  .side-empty {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
  }

  .layout-info {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .pos-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }

  .pos-lbl {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11px;
    color: var(--text-secondary);
  }

  .danger-btn {
    color: var(--status-danger);
    border-color: #fecaca;
  }

  .danger-btn:hover {
    background: var(--status-danger-bg);
  }

  .bg-row {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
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

  .bg-picker-wide {
    width: 100%;
    height: 26px;
    padding: 0;
    border: 1px solid var(--border-default);
    border-radius: var(--radius-xs);
    background: transparent;
    cursor: pointer;
  }

  /* Canvas Scroll Area */
  .dash-scroll {
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: auto;
    padding: 12px;
    background: var(--bg-app);
  }

  .dash-stage {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }

  .dash-header-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 6px 10px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }

  .cf-chip {
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .gf-stack {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .gf-select {
    width: 100%;
    height: 28px;
    padding: 0 8px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    font-size: 11.5px;
    color: var(--text-primary);
  }

  .gf-clear {
    width: 100%;
    height: 26px;
    padding: 0 10px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-default);
    background: var(--bg-surface-subtle);
    font-size: 11px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .gf-clear:hover {
    color: var(--text-primary);
    border-color: var(--accent);
  }

  .span-preset-row {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 4px;
  }

  .preset-btn {
    height: 26px;
    padding: 0 2px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    font-size: 11px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .preset-btn:hover:not(:disabled) {
    background: var(--bg-surface-subtle);
    color: var(--text-primary);
  }

  .preset-btn.active {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--text-inverse);
  }

  .preset-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .dash-canvas.tiled {
    display: grid;
    grid-template-columns: repeat(12, minmax(0, 1fr));
    gap: 10px;
    align-content: start;
    overflow: hidden;
  }

  .dash-canvas.floating {
    position: relative;
    min-height: 0;
    overflow: hidden;
    border-radius: var(--radius-md);
    border: 1px dashed var(--border-default);
    background: var(--bg-surface);
  }

  .dash-card {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    overflow: hidden;
  }

  .dash-canvas.floating .dash-card {
    position: absolute;
    box-shadow: 0 2px 10px rgba(24, 24, 27, 0.06);
  }

  .dash-card.selected {
    border-color: var(--accent);
  }

  .dash-card.at-limit {
    border-color: var(--status-warning) !important;
  }

  .dash-root.fullscreen .dash-scroll {
    padding: 10px 12px;
  }

  .dash-root.fullscreen .dash-stage {
    height: 100%;
    min-height: 100%;
  }

  .dash-root.fullscreen .dash-canvas.tiled {
    flex: 1;
    min-height: 0;
    grid-auto-rows: minmax(220px, 1fr);
    align-content: stretch;
  }

  .dash-root.fullscreen .dash-canvas.tiled .dash-card {
    height: 100% !important;
    min-height: 0;
  }

  .card-hdr {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 28px;
    padding: 0 6px 0 10px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-app);
    flex-shrink: 0;
    gap: 6px;
  }

  .card-hdr.draggable {
    cursor: grab;
  }

  .card-hdr.draggable:active {
    cursor: grabbing;
  }

  .card-name {
    padding: 0;
    border: none;
    background: transparent;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-primary);
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .card-name:hover {
    text-decoration: underline;
  }

  .card-obj-label {
    font-size: 10.5px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
  }

  .card-actions {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    flex-shrink: 0;
  }

  .act-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 20px;
    height: 19px;
    padding: 0 4px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    font-size: 10.5px;
    line-height: 1;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .act-btn:hover {
    background: var(--bg-surface-subtle);
    color: var(--text-primary);
  }

  .act-del:hover {
    color: var(--status-danger);
    border-color: #fecaca;
    background: var(--status-danger-bg);
  }

  .card-body {
    display: flex;
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  .text-obj {
    width: 100%;
    height: 100%;
    padding: 10px 12px;
    border: none;
    background: transparent;
    font-family: inherit;
    font-size: 13px;
    color: var(--text-primary);
    resize: none;
  }

  .text-obj:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }

  .divider-line {
    width: 100%;
    height: 1px;
    margin: auto 12px;
    background: var(--border-default);
  }

  .blank-obj {
    width: 100%;
    height: 100%;
  }

  .resize-handle {
    position: absolute;
    right: 2px;
    bottom: 2px;
    width: 12px;
    height: 12px;
    cursor: nwse-resize;
    border-right: 2px solid var(--border-strong);
    border-bottom: 2px solid var(--border-strong);
  }

  .resize-handle:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 2px;
  }
</style>
