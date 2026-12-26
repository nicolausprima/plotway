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
    // Tiled mode
    colSpan: 1 | 2;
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

  function toCssTextStyle(s?: TextStyle, fallbackSize = 14, fallbackBold = false): string {
    const family =
      s?.font_family === "serif"
        ? "Georgia, 'Times New Roman', serif"
        : s?.font_family === "mono"
          ? "var(--font-mono)"
          : "var(--font-sans)";
    const size = s?.font_size ?? fallbackSize;
    const weight = (s?.bold ?? fallbackBold) ? 600 : 400;
    const style = s?.italic ? "italic" : "normal";
    const color = s?.color ?? "var(--text-primary)";
    const align = s?.align ?? "left";
    return `font-family:${family};font-size:${size}px;font-weight:${weight};font-style:${style};color:${color};text-align:${align};`;
  }
  const DASH_TABLE_PAGE_SIZE = 50;
  let widgets = $state<DashWidget[]>([]);
  let results = $state<Record<string, VizResult | null>>({});
  let tablePages = $state<Record<string, TablePage | null>>({});

  // Pointer drag / resize state for Floating mode
  let canvasEl = $state<HTMLDivElement | null>(null);
  let activeOp = $state<{
    id: string;
    type: "move" | "resize";
    startX: number;
    startY: number;
    origX: number;
    origY: number;
    origW: number;
    origH: number;
  } | null>(null);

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
        widgets = savedDashboard.widgets.map((w) => ({
          id: w.id,
          kind: w.kind,
          sheetId: w.sheet_id,
          text: w.text,
          textStyle: w.text_style,
          bgColor: w.bg_color,
          borderColor: w.border_color,
          showBorder: w.show_border,
          colSpan: w.col_span === 2 ? 2 : 1,
          heightPx: w.height_px || 320,
          x: w.x,
          y: w.y,
          w: w.w,
          h: w.h,
        }));
      } else if (sheets.length > 0) {
        initialized = true;
        widgets = sheets.map((sh, idx) => ({
          id: `w_sh_${sh.id}`,
          kind: "sheet",
          sheetId: sh.id,
          colSpan: 1,
          heightPx: 320,
          x: 16 + (idx % 2) * 480,
          y: 16 + Math.floor(idx / 2) * 320,
          w: 460,
          h: 300,
        }));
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
      colSpan: 1,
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
    const w: DashWidget = {
      id: `w_${kind}_${Date.now()}`,
      kind,
      text: kind === "text" ? "Enter title or analysis note..." : undefined,
      colSpan: kind === "divider" ? 2 : 1,
      heightPx: kind === "divider" ? 24 : kind === "text" ? 72 : 120,
      x: 32,
      y: 32,
      w: kind === "divider" ? 600 : 320,
      h: kind === "divider" ? 20 : kind === "text" ? 76 : 120,
    };
    widgets = [...widgets, w];
    selectedId = w.id;
  }

  function removeWidget(id: string) {
    widgets = widgets.filter((w) => w.id !== id);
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

  function toggleSpan(id: string) {
    widgets = widgets.map((w) =>
      w.id === id ? { ...w, colSpan: w.colSpan === 1 ? 2 : 1 } : w
    );
  }

  function updateWidget(id: string, patch: Partial<DashWidget>) {
    widgets = widgets.map((w) => (w.id === id ? { ...w, ...patch } : w));
  }

  function startOp(e: PointerEvent, w: DashWidget, type: "move" | "resize") {
    if (layoutMode !== "floating" || e.button !== 0) return;
    e.stopPropagation();
    selectedId = w.id;
    activeOp = {
      id: w.id,
      type,
      startX: e.clientX,
      startY: e.clientY,
      origX: w.x,
      origY: w.y,
      origW: w.w,
      origH: w.h,
    };
  }

  function onWinMove(e: PointerEvent) {
    if (!activeOp) return;
    const dx = e.clientX - activeOp.startX;
    const dy = e.clientY - activeOp.startY;
    if (activeOp.type === "move") {
      updateWidget(activeOp.id, {
        x: Math.max(0, Math.round(activeOp.origX + dx)),
        y: Math.max(0, Math.round(activeOp.origY + dy)),
      });
    } else {
      updateWidget(activeOp.id, {
        w: Math.max(160, Math.round(activeOp.origW + dx)),
        h: Math.max(40, Math.round(activeOp.origH + dy)),
      });
    }
  }

  function onWinUp() {
    activeOp = null;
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

<svelte:window onpointermove={onWinMove} onpointerup={onWinUp} />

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
          <input type="checkbox" bind:checked={showTitle} />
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
            <section class="side-sec">
              <div class="panel-label">Position & Size (px)</div>
              <div class="pos-grid">
                <label class="pos-lbl">X <input class="input tabular-nums" type="number" value={selectedWidget.x} oninput={(e) => updateWidget(selectedWidget!.id, { x: Number((e.currentTarget as HTMLInputElement).value) || 0 })} /></label>
                <label class="pos-lbl">Y <input class="input tabular-nums" type="number" value={selectedWidget.y} oninput={(e) => updateWidget(selectedWidget!.id, { y: Number((e.currentTarget as HTMLInputElement).value) || 0 })} /></label>
                <label class="pos-lbl">W <input class="input tabular-nums" type="number" value={selectedWidget.w} oninput={(e) => updateWidget(selectedWidget!.id, { w: Math.max(160, Number((e.currentTarget as HTMLInputElement).value) || 160) })} /></label>
                <label class="pos-lbl">H <input class="input tabular-nums" type="number" value={selectedWidget.h} oninput={(e) => updateWidget(selectedWidget!.id, { h: Math.max(40, Number((e.currentTarget as HTMLInputElement).value) || 40) })} /></label>
              </div>
            </section>
          {:else}
            <section class="side-sec">
              <div class="panel-label">Tiled Size</div>
              <label class="pos-lbl">
                Height (px)
                <input
                  class="input tabular-nums"
                  type="number"
                  min="40"
                  max="900"
                  step="20"
                  value={selectedWidget.heightPx}
                  oninput={(e) => updateWidget(selectedWidget!.id, { heightPx: Math.max(40, Number((e.currentTarget as HTMLInputElement).value) || 280) })}
                />
              </label>
              <button class="btn" type="button" onclick={() => toggleSpan(selectedWidget!.id)}>
                Width: {selectedWidget.colSpan === 2 ? "Full (2x)" : "Half (1x)"}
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
  <div class="dash-scroll" style="background:{dashBgColor};">
    <div class="dash-stage" style={canvasStyle} bind:this={canvasEl}>
      {#if showTitle || crossFilter}
        <div class="dash-header-bar">
          {#if showTitle}
            <input
              class="dash-title-input"
              type="text"
              spellcheck="false"
              style={toCssTextStyle(dashTitleStyle, 16, true)}
              bind:value={dashTitle}
              aria-label="Dashboard title"
              title="Right-click to style title"
              oncontextmenu={(e) => {
                e.preventDefault();
                e.stopPropagation();
                styleMenu = { target: "title", x: e.clientX, y: e.clientY };
              }}
            />
          {:else}
            <span></span>
          {/if}
        </div>
      {/if}

      <div
        class="dash-canvas"
        class:floating={layoutMode === "floating"}
        class:tiled={layoutMode === "tiled"}
        role="presentation"
        onclick={(e) => {
          if (e.target === e.currentTarget && crossFilter) {
            onCrossFilter(null);
          }
        }}
      >
        {#each widgets as w (w.id)}
          {@const sh = w.kind === "sheet" ? getSheet(w.sheetId) : null}
          <article
            class="dash-card"
            class:selected={!fullscreen && selectedId === w.id}
            class:wide={layoutMode === "tiled" && w.colSpan === 2}
            class:is-divider={w.kind === "divider"}
            style={`${
              layoutMode === "floating"
                ? `left:${w.x}px; top:${w.y}px; width:${w.w}px; height:${w.h}px;`
                : `height:${w.heightPx}px;`
            }${w.bgColor ? `background:${w.bgColor};` : ""}${
              w.showBorder === false
                ? "border-color:transparent;"
                : w.borderColor
                  ? `border-color:${w.borderColor};`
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
              {:else}
                <span class="card-obj-label">{w.kind}</span>
              {/if}

              <div class="card-actions">
                {#if layoutMode === "tiled"}
                  <button class="act-btn" type="button" title="Move up/left" onclick={() => moveTiled(w.id, -1)}>←</button>
                  <button class="act-btn" type="button" title="Move down/right" onclick={() => moveTiled(w.id, 1)}>→</button>
                  <button class="act-btn" type="button" title="Toggle width 1x / 2x" onclick={() => toggleSpan(w.id)}>
                    {w.colSpan === 2 ? "1x" : "2x"}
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

            {#if layoutMode === "floating" && !fullscreen}
              <div
                class="resize-handle"
                role="slider"
                aria-label="Resize widget"
                aria-valuenow={w.w}
                tabindex="-1"
                title="Drag to resize"
                onpointerdown={(e) => startOp(e, w, "resize")}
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

  .dash-title-input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .dash-title-input:focus {
    outline: none;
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

  .dash-canvas.tiled {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
    align-content: start;
  }

  .dash-canvas.floating {
    position: relative;
    min-height: 700px;
    border-radius: var(--radius-md);
    border: 1px dashed var(--border-default);
    background: var(--bg-surface);
  }

  .dash-card {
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

  .dash-card.wide {
    grid-column: span 2;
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

  .text-obj:focus {
    outline: none;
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
</style>
