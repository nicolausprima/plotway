<script lang="ts">
  interface Props {
    name: string;
    size?: number;
    colored?: boolean;
  }

  let { name, size = 14, colored = false }: Props = $props();

  // Plotway logo palette: Blue (#2563EB), Green (#16A34A), Graphite (#18181B)
  const BLUE = "#2563EB";
  const BLUE_SOFT = "#93C5FD";
  const GREEN = "#16A34A";
  const GREEN_SOFT = "#86EFAC";
  const INK = "#18181B";

  const c1 = $derived(colored ? BLUE : "currentColor");
  const c2 = $derived(colored ? GREEN : "currentColor");
  const cInk = $derived(colored ? INK : "currentColor");
  const bSoft = $derived(colored ? BLUE_SOFT : "currentColor");
  const gSoft = $derived(colored ? GREEN_SOFT : "currentColor");
</script>

<svg
  class="ui-icon"
  width={size}
  height={size}
  viewBox="0 0 16 16"
  fill="none"
  stroke="currentColor"
  stroke-width="1.5"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  style="display:block;flex-shrink:0;"
>
  {#if name === "data"}
    <path d="M8 3v10M3 8h10" stroke={colored ? c2 : "currentColor"} />
  {:else if name === "database"}
    <ellipse cx="8" cy="4" rx="5" ry="2" stroke={c1} fill={colored ? "#DBEAFE" : "none"} />
    <path d="M3 4v8c0 1.1 2.24 2 5 2s5-.9 5-2V4" stroke={c1} />
    <path d="M3 8c0 1.1 2.24 2 5 2s5-.9 5-2" stroke={c1} />
  {:else if name === "join"}
    <circle cx="6" cy="8" r="3.5" stroke={c1} fill={colored ? "#DBEAFE" : "none"} fill-opacity="0.5" />
    <circle cx="10" cy="8" r="3.5" stroke={c2} fill={colored ? "#DCFCE7" : "none"} fill-opacity="0.5" />
  {:else if name === "fx"}
    <path d="M4.5 13c1 0 1.5-.8 2-3.5l.6-3.2c.4-2.1 1.1-3.3 2.5-3.3" stroke={c2} />
    <path d="M4.5 6.8h4.2" stroke={c2} />
    <path d="M9.6 8.2l3.4 4.2M13 8.2l-3.4 4.2" stroke={c1} />
  {:else if name === "open"}
    <path
      d="M2 5a1.5 1.5 0 0 1 1.5-1.5H6l1.5 1.5h5A1.5 1.5 0 0 1 14 6.5v5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5V5Z"
      stroke={c1}
      fill={colored ? "#DBEAFE" : "none"}
      fill-opacity="0.45"
    />
  {:else if name === "save"}
    <path
      d="M3 2.5h8l2.5 2.5v8A1 1 0 0 1 12.5 14h-9a1 1 0 0 1-1-1V3.5a1 1 0 0 1 .5-1Z"
      stroke={c2}
      fill={colored ? "#DCFCE7" : "none"}
      fill-opacity="0.4"
    />
    <path d="M5.5 2.5v3.5h5v-3" stroke={c2} />
    <rect x="5" y="9" width="6" height="5" rx="0.5" stroke={cInk} />
  {:else if name === "undo"}
    <path d="M5.5 6H2.5V3" />
    <path d="M2.8 6a5.5 5.5 0 1 1 1.1 5.6" />
  {:else if name === "redo"}
    <path d="M10.5 6h3V3" />
    <path d="M13.2 6a5.5 5.5 0 1 0-1.1 5.6" />
  {:else if name === "refresh"}
    <path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9" stroke={c1} />
    <path d="M13.5 2.5V6H10" stroke={c1} />
  {:else if name === "export"}
    <path d="M8 10V2.5M5 5.5L8 2.5l3 3" stroke={c1} />
    <path d="M2.5 10.5v2a1 1 0 0 0 1 1h9a1 1 0 0 0 1-1v-2" stroke={cInk} />
  {:else if name === "panel"}
    <rect x="2" y="2.5" width="12" height="11" rx="1.5" />
    <path d="M9.5 2.5v11" />
  {:else if name === "fullscreen"}
    <path d="M2.5 6V2.5H6M10 2.5h3.5V6M13.5 10v3.5H10M6 13.5H2.5V10" stroke={cInk} />
  {:else if name === "align_left"}
    <path d="M2.5 4h11M2.5 8h7M2.5 12h9" />
  {:else if name === "align_center"}
    <path d="M2.5 4h11M4.5 8h7M3.5 12h9" />
  {:else if name === "align_right"}
    <path d="M2.5 4h11M6.5 8h7M4.5 12h9" />
  {:else if name === "auto"}
    <path d="M8 2l1.2 3.2L12.5 6.5 9.2 7.8 8 11 6.8 7.8 3.5 6.5l3.3-1.3L8 2Z" stroke={c1} fill={colored ? "#DBEAFE" : "none"} />
    <path d="M12.5 11.5l.6 1.5 1.4.5-1.4.6-.6 1.4-.5-1.4-1.5-.6 1.5-.5.5-1.5Z" stroke-width="1.2" stroke={c2} />
  {:else if name === "column"}
    <path d="M2 13.5h12" stroke={cInk} />
    <rect x="3.2" y="7.5" width="2.4" height="6" rx="0.4" stroke={c1} fill={bSoft} fill-opacity={colored ? "0.7" : "0.25"} />
    <rect x="6.8" y="3.5" width="2.4" height="10" rx="0.4" stroke={c2} fill={gSoft} fill-opacity={colored ? "0.75" : "0.25"} />
    <rect x="10.4" y="5.5" width="2.4" height="8" rx="0.4" stroke={cInk} fill={colored ? "#E4E4E7" : "currentColor"} fill-opacity={colored ? "0.8" : "0.25"} />
  {:else if name === "bar"}
    <path d="M2.5 2v12" stroke={cInk} />
    <rect x="2.5" y="3.2" width="7" height="2.4" rx="0.4" stroke={c1} fill={bSoft} fill-opacity={colored ? "0.7" : "0.25"} />
    <rect x="2.5" y="6.8" width="11" height="2.4" rx="0.4" stroke={c2} fill={gSoft} fill-opacity={colored ? "0.75" : "0.25"} />
    <rect x="2.5" y="10.4" width="5" height="2.4" rx="0.4" stroke={cInk} fill={colored ? "#E4E4E7" : "currentColor"} fill-opacity={colored ? "0.8" : "0.25"} />
  {:else if name === "bar_stacked"}
    <path d="M2 13.5h12" stroke={cInk} />
    <rect x="3.5" y="8" width="2.6" height="5.5" rx="0.3" stroke={c1} fill={bSoft} fill-opacity={colored ? "0.8" : "0.3"} />
    <rect x="3.5" y="4.5" width="2.6" height="3.5" rx="0.3" stroke={c2} fill={gSoft} fill-opacity={colored ? "0.8" : "0"} />
    <rect x="8" y="6.5" width="2.6" height="7" rx="0.3" stroke={c1} fill={bSoft} fill-opacity={colored ? "0.8" : "0.3"} />
    <rect x="8" y="3" width="2.6" height="3.5" rx="0.3" stroke={c2} fill={gSoft} fill-opacity={colored ? "0.8" : "0"} />
    <rect x="12" y="9" width="2.2" height="4.5" rx="0.3" stroke={c1} fill={bSoft} fill-opacity={colored ? "0.8" : "0.3"} />
  {:else if name === "line"}
    <path d="M2 13.5h12" stroke={cInk} />
    <path d="M2.5 11l3.5-4 3.2 2 4.3-5.5" stroke={c1} />
    {#if colored}
      <circle cx="6" cy="7" r="1.2" fill={c2} stroke="none" />
      <circle cx="13.5" cy="3.5" r="1.3" fill={c2} stroke="none" />
    {/if}
  {:else if name === "area"}
    <path d="M2 13.5h12" stroke={cInk} />
    <path d="M2.5 13.5V10l3.5-3.5 3.2 2 4.3-4.5v9.5Z" fill={colored ? "#DCFCE7" : "currentColor"} fill-opacity={colored ? "0.9" : "0.2"} stroke="none" />
    <path d="M2.5 10l3.5-3.5 3.2 2 4.3-4.5" stroke={c2} />
  {:else if name === "scatter"}
    <path d="M2.5 2.5v11h11" stroke={cInk} />
    <circle cx="5.5" cy="9.5" r="1.3" fill={c1} stroke="none" />
    <circle cx="8.5" cy="6" r="1.3" fill={c2} stroke="none" />
    <circle cx="11.5" cy="8" r="1.3" fill={c1} stroke="none" />
    <circle cx="10.5" cy="4.2" r="1.2" fill={c2} stroke="none" />
  {:else if name === "pie"}
    <circle cx="8" cy="8" r="5.5" stroke={c1} fill={colored ? "#DBEAFE" : "none"} fill-opacity="0.55" />
    <path d="M8 2.5V8l4.4 3.3A5.5 5.5 0 0 0 8 2.5Z" stroke={c2} fill={colored ? "#86EFAC" : "none"} fill-opacity="0.7" />
  {:else if name === "donut"}
    <circle cx="8" cy="8" r="5.5" stroke={c1} />
    <circle cx="8" cy="8" r="2.2" stroke={cInk} />
    <path d="M8 2.5v3.3M13.5 8h-3.3" stroke={c2} />
  {:else if name === "heatmap"}
    <rect x="2.5" y="2.5" width="3.2" height="3.2" rx="0.5" stroke={c1} fill={bSoft} fill-opacity={colored ? "0.35" : "0.2"} />
    <rect x="6.4" y="2.5" width="3.2" height="3.2" rx="0.5" stroke={c1} fill={c1} fill-opacity={colored ? "0.65" : "0.55"} />
    <rect x="10.3" y="2.5" width="3.2" height="3.2" rx="0.5" stroke={cInk} fill={cInk} />
    <rect x="2.5" y="6.4" width="3.2" height="3.2" rx="0.5" stroke={c1} fill={c1} fill-opacity={colored ? "0.6" : "0.55"} />
    <rect x="6.4" y="6.4" width="3.2" height="3.2" rx="0.5" stroke={c1} fill={c1} />
    <rect x="10.3" y="6.4" width="3.2" height="3.2" rx="0.5" stroke={c2} fill={gSoft} fill-opacity={colored ? "0.55" : "0.35"} />
    <rect x="2.5" y="10.3" width="3.2" height="3.2" rx="0.5" stroke={c2} fill={gSoft} fill-opacity={colored ? "0.4" : "0.15"} />
    <rect x="6.4" y="10.3" width="3.2" height="3.2" rx="0.5" stroke={c2} fill={c2} fill-opacity={colored ? "0.6" : "0.45"} />
    <rect x="10.3" y="10.3" width="3.2" height="3.2" rx="0.5" stroke={c2} fill={c2} />
  {:else if name === "pivot"}
    <rect x="2" y="2.5" width="12" height="11" rx="1" stroke={cInk} />
    <path d="M2 6h12" stroke={c1} />
    <path d="M6 2.5v11" stroke={c2} />
    <path d="M6 9.8h8M10 6v7.5" stroke={c1} stroke-opacity="0.55" />
  {:else if name === "map"}
    <path d="M8 13.5s4-3.6 4-6.8a4 4 0 1 0-8 0c0 3.2 4 6.8 4 6.8Z" stroke={c1} fill={colored ? "#DBEAFE" : "none"} fill-opacity="0.65" />
    <circle cx="8" cy="6.6" r="1.4" stroke={c2} fill={colored ? c2 : "none"} />
  {:else if name === "table"}
    <rect x="2" y="2.5" width="12" height="11" rx="1" stroke={cInk} />
    <path d="M2 6h12" stroke={c1} />
    <path d="M2 9.8h12M6.5 6v7.5" stroke={c2} stroke-opacity="0.7" />
  {:else if name === "kpi"}
    <rect x="2" y="3.5" width="12" height="9" rx="1.5" stroke={c1} fill={colored ? "#DCFCE7" : "none"} fill-opacity="0.35" />
    <path d="M5 9.5l2-2 1.8 1.5L11 6" stroke={c2} />
  {:else if name === "date"}
    <rect x="2.5" y="3.5" width="11" height="10" rx="1.2" />
    <path d="M2.5 6.8h11M5.5 2v2.5M10.5 2v2.5" />
  {:else if name === "bool"}
    <path d="M3 8.5l3.2 3L13 4.5" />
  {:else if name === "num"}
    <path d="M3 6h10M3 10h10M6.2 2.5L4.8 13.5M11.2 2.5l-1.4 11" />
  {:else}
    <path d="M3.5 12.5L7.5 3.5l4 9M4.9 9.5h5.2" />
  {/if}
</svg>
