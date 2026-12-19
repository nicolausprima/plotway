<script lang="ts">
  import type { Aggregation, DateGranularity, LogicalType, ShelfItem, TableCalc } from "../lib/types";
  import { shelfItemLabel, typeIcon } from "../lib/utils/format";

  interface Props {
    item: ShelfItem;
    logicalType?: LogicalType;
    source: string;
    index: number;
    onUpdate?: (next: ShelfItem) => void;
    onRemove?: () => void;
    onPointerStart?: (e: PointerEvent) => void;
  }

  let { item, logicalType, source, index, onUpdate, onRemove, onPointerStart }: Props = $props();
  let menuOpen = $state(false);

  const aggs: { id: Aggregation; label: string }[] = [
    { id: "sum", label: "SUM" },
    { id: "avg", label: "AVG" },
    { id: "count", label: "COUNT" },
    { id: "count_distinct", label: "COUNTD" },
    { id: "min", label: "MIN" },
    { id: "max", label: "MAX" },
    { id: "median", label: "MEDIAN" },
    { id: "none", label: "None (raw)" },
  ];

  const dateParts: { id: DateGranularity | "none"; label: string }[] = [
    { id: "none", label: "Full Date" },
    { id: "year", label: "Year" },
    { id: "quarter", label: "Quarter" },
    { id: "month", label: "Month" },
    { id: "week", label: "Week" },
    { id: "day", label: "Day" },
    { id: "hour", label: "Hour" },
  ];

  const isDate = $derived(logicalType === "date" || logicalType === "date_time");

  function setAgg(agg: Aggregation) {
    onUpdate?.({ ...item, agg });
    menuOpen = false;
  }

  const tableCalcs: { id: TableCalc; label: string }[] = [
    { id: "none", label: "None" },
    { id: "percent_of_total", label: "% of Total" },
    { id: "running_total", label: "Running Total" },
    { id: "diff_prev", label: "Diff vs Previous" },
  ];

  function setTableCalc(tc: TableCalc) {
    onUpdate?.({ ...item, table_calc: tc === "none" ? undefined : tc });
    menuOpen = false;
  }

  function setDatePart(dp: DateGranularity | "none") {
    onUpdate?.({ ...item, date_part: dp === "none" ? undefined : dp });
    menuOpen = false;
  }

  const hierarchy: DateGranularity[] = ["year", "quarter", "month", "week", "day", "hour"];
  function drillDate(dir: 1 | -1) {
    if (!onUpdate) return;
    const cur = item.date_part ? hierarchy.indexOf(item.date_part) : -1;
    const nextIdx = Math.max(-1, Math.min(hierarchy.length - 1, cur + dir));
    onUpdate({
      ...item,
      date_part: nextIdx < 0 ? undefined : hierarchy[nextIdx],
    });
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Delete" || e.key === "Backspace") {
      onRemove?.();
    } else if (e.key === "Escape") {
      menuOpen = false;
    }
  }
</script>

<div class="pill-wrap">
  <div
    class="pill"
    class:pill-dim={item.role === "dimension"}
    class:pill-meas={item.role === "measure"}
    role="button"
    tabindex="0"
    data-source={source}
    data-index={index}
    onpointerdown={onPointerStart}
    onkeydown={handleKeydown}
    title={shelfItemLabel(item)}
  >
    <span class="pill-icon" aria-hidden="true">
      {logicalType ? typeIcon(logicalType) : item.role === "measure" ? "#" : "Abc"}
    </span>
    <span class="pill-label">{shelfItemLabel(item)}</span>
    {#if onUpdate || onRemove}
      <button
        class="pill-caret"
        type="button"
        aria-label="Field options"
        onclick={(e) => {
          e.stopPropagation();
          menuOpen = !menuOpen;
        }}
      >
        ▾
      </button>
    {/if}
  </div>

  {#if menuOpen}
    <button
      class="backdrop"
      type="button"
      aria-label="Close menu"
      onclick={() => (menuOpen = false)}
    ></button>
    <div class="pill-menu" role="menu">
      {#if item.role === "measure" && onUpdate}
        <div class="menu-title">Aggregation</div>
        {#each aggs as a (a.id)}
          <button
            class="menu-item"
            class:selected={(item.agg ?? "sum") === a.id}
            type="button"
            onclick={() => setAgg(a.id)}
          >
            {a.label}
          </button>
        {/each}
        <div class="menu-sep"></div>
        <div class="menu-title">Table Calculation</div>
        {#each tableCalcs as tc (tc.id)}
          <button
            class="menu-item"
            class:selected={(item.table_calc ?? "none") === tc.id}
            type="button"
            onclick={() => setTableCalc(tc.id)}
          >
            {tc.label}
          </button>
        {/each}
        <div class="menu-sep"></div>
      {/if}

      {#if isDate && onUpdate}
        <div class="menu-title">Drill-down Hierarchy</div>
        <div class="drill-row">
          <button class="menu-item drill-btn" type="button" onclick={() => drillDate(-1)}>↑ Drill Up</button>
          <button class="menu-item drill-btn" type="button" onclick={() => drillDate(1)}>↓ Drill Down</button>
        </div>
        <div class="menu-sep"></div>
        <div class="menu-title">Date Granularity</div>
        {#each dateParts as dp (dp.id)}
          <button
            class="menu-item"
            class:selected={(item.date_part ?? "none") === dp.id}
            type="button"
            onclick={() => setDatePart(dp.id)}
          >
            {dp.label}
          </button>
        {/each}
        <div class="menu-sep"></div>
      {/if}

      {#if onRemove}
        <button
          class="menu-item danger"
          type="button"
          onclick={() => {
            menuOpen = false;
            onRemove();
          }}
        >
          Remove from shelf
        </button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .pill-wrap {
    position: relative;
    display: inline-flex;
  }

  .pill {
    cursor: grab;
  }

  .pill:active {
    cursor: grabbing;
  }

  .pill-dim:hover {
    background: var(--pill-dim-bg-hover);
  }

  .pill-meas:hover {
    background: var(--pill-meas-bg-hover);
  }

  .pill-icon {
    font-size: 10px;
    font-weight: 700;
    opacity: 0.78;
  }

  .pill-label {
    max-width: 170px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .pill-caret {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 14px;
    height: 14px;
    margin-left: 1px;
    padding: 0;
    border: none;
    border-radius: 9999px;
    background: transparent;
    color: inherit;
    font-size: 10px;
    cursor: pointer;
    opacity: 0.7;
  }

  .pill-caret:hover {
    opacity: 1;
    background: rgba(0, 0, 0, 0.08);
  }

  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 40;
    background: transparent;
    border: none;
    padding: 0;
    cursor: default;
  }

  .pill-menu {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    z-index: 50;
    min-width: 150px;
    padding: 4px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    box-shadow: var(--shadow-floating);
  }

  .menu-title {
    padding: 4px 8px 2px;
    font-size: 10px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
  }

  .menu-item {
    display: flex;
    align-items: center;
    width: 100%;
    padding: 5px 8px;
    border: none;
    border-radius: var(--radius-xs);
    background: transparent;
    font-size: 12px;
    text-align: left;
    color: var(--text-primary);
    cursor: pointer;
  }

  .menu-item:hover {
    background: var(--bg-surface-subtle);
  }

  .menu-item.selected {
    background: var(--accent-soft);
    font-weight: 600;
  }

  .menu-item.danger {
    color: var(--status-danger);
  }

  .menu-item.danger:hover {
    background: var(--status-danger-bg);
  }

  .menu-sep {
    height: 1px;
    margin: 4px 2px;
    background: var(--border-subtle);
  }

  .drill-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    padding: 2px 4px;
  }

  .drill-btn {
    justify-content: center;
    border: 1px solid var(--border-subtle);
    font-size: 11px;
    font-weight: 500;
  }
</style>
