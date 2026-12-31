<script lang="ts">
  import { onDestroy, onMount } from "svelte";

  interface TourStep {
    selector: string;
    title: string;
    body: string;
    view?: "sheet" | "dashboard";
  }

  interface Props {
    onClose: () => void;
    onEnsureView?: (view: "sheet" | "dashboard") => void;
  }

  let { onClose, onEnsureView }: Props = $props();

  const STEPS: TourStep[] = [
    {
      selector: '[data-tour="open-data"]',
      title: "1. Open Your Data",
      body: "Click Data to load CSV, Excel, JSON, Parquet, or SQLite files locally, or use Sample Data from Welcome.",
      view: "sheet",
    },
    {
      selector: '[data-tour="shelves"]',
      title: "2. Drag Fields to Shelves",
      body: "Drag dimensions and measures from the left Data Pane into Columns and Rows (or double-click any field).",
      view: "sheet",
    },
    {
      selector: '[data-tour="chart-picker"]',
      title: "3. Pick Chart & Analytics",
      body: "Choose from 13 chart types plus Auto, then scroll the Chart Picker (Inspector) for Themes, Legend & Grid, Dual-Axis, Trendline, and KPI Delta.",
      view: "sheet",
    },
    {
      selector: '[data-tour="dashboard-tab"]',
      title: "4. Build a Dashboard",
      body: "Switch to Dashboard to arrange sheets in Tiled or Floating mode, add Global Filters, and cross-filter charts.",
      view: "dashboard",
    },
    {
      selector: '[data-tour="export-btn"]',
      title: "5. Save & Export",
      body: "Export charts as PNG/SVG/PDF, share .pwviz templates, or save the entire workspace as a .plotway file.",
    },
  ];

  let idx = $state(0);
  let rect = $state<DOMRect | null>(null);
  const step = $derived(STEPS[idx]);

  function measure() {
    const current = STEPS[idx];
    if (current.view && onEnsureView) {
      onEnsureView(current.view);
    }
    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        const el = document.querySelector(current.selector) as HTMLElement | null;
        if (el) {
          el.scrollIntoView({ behavior: "smooth", block: "nearest", inline: "nearest" });
          rect = el.getBoundingClientRect();
        } else {
          rect = null;
        }
      });
    });
  }

  function next() {
    if (idx < STEPS.length - 1) {
      idx += 1;
      measure();
    } else {
      onClose();
    }
  }

  function prev() {
    if (idx > 0) {
      idx -= 1;
      measure();
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") onClose();
    else if (e.key === "ArrowRight") next();
    else if (e.key === "ArrowLeft") prev();
  }

  onMount(() => {
    measure();
    window.addEventListener("resize", measure);
    window.addEventListener("keydown", onKey);
  });

  onDestroy(() => {
    window.removeEventListener("resize", measure);
    window.removeEventListener("keydown", onKey);
  });

  const popoverStyle = $derived.by(() => {
    if (!rect) {
      return "left: 50%; top: 50%; transform: translate(-50%, -50%);";
    }
    const w = 310;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    let left = rect.left;
    if (left + w > vw - 16) left = Math.max(16, vw - w - 16);
    const spaceBelow = vh - rect.bottom;
    let top = spaceBelow > 170 ? rect.bottom + 12 : Math.max(16, rect.top - 165);
    return `left: ${left}px; top: ${top}px;`;
  });
</script>

<div class="tour-overlay" role="dialog" aria-label="Quick Tour">
  {#if rect}
    <div
      class="tour-spot"
      style={`left:${rect.left - 4}px; top:${rect.top - 4}px; width:${rect.width + 8}px; height:${rect.height + 8}px;`}
    ></div>
  {/if}

  <div class="tour-card" style={popoverStyle}>
    <div class="tour-top">
      <span class="tour-progress">{idx + 1} / {STEPS.length}</span>
      <button class="tour-skip" type="button" onclick={onClose}>Skip</button>
    </div>
    <h4 class="tour-title">{step.title}</h4>
    <p class="tour-body">{step.body}</p>
    <div class="tour-actions">
      <button class="tour-btn" type="button" disabled={idx === 0} onclick={prev}>Back</button>
      <button class="tour-btn primary" type="button" onclick={next}>
        {idx === STEPS.length - 1 ? "Done" : "Next"}
      </button>
    </div>
  </div>
</div>

<style>
  .tour-overlay {
    position: fixed;
    inset: 0;
    z-index: 200;
    background: rgba(15, 23, 42, 0.34);
  }

  .tour-spot {
    position: fixed;
    border-radius: 8px;
    box-shadow: 0 0 0 9999px rgba(15, 23, 42, 0.34), 0 0 0 2px var(--accent);
    pointer-events: none;
    transition: all 220ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .tour-card {
    position: fixed;
    width: 310px;
    padding: 14px 16px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    box-shadow: 0 16px 36px rgba(15, 23, 42, 0.18);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .tour-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .tour-progress {
    font-size: 11px;
    font-weight: 600;
    color: var(--accent);
  }

  .tour-skip {
    border: none;
    background: transparent;
    font-size: 11.5px;
    color: var(--text-muted);
    cursor: pointer;
  }

  .tour-skip:hover {
    color: var(--text-primary);
  }

  .tour-title {
    margin: 0;
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text-primary);
  }

  .tour-body {
    margin: 0;
    font-size: 12px;
    line-height: 1.48;
    color: var(--text-secondary);
  }

  .tour-actions {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    margin-top: 4px;
  }

  .tour-btn {
    padding: 5px 12px;
    border-radius: 6px;
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    font-size: 12px;
    font-weight: 500;
    color: var(--text-primary);
    cursor: pointer;
  }

  .tour-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .tour-btn.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--text-inverse);
  }

  .tour-btn.primary:hover:not(:disabled) {
    background: var(--accent-hover);
    border-color: var(--accent-hover);
  }
</style>
