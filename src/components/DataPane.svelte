<script lang="ts">
  import type { DatasetMeta, FieldSchema, LogicalType } from "../lib/types";
  import { formatRowCount } from "../lib/utils/format";
  import Icon from "./Icon.svelte";

  function iconName(t: LogicalType): string {
    if (t === "integer" || t === "float") return "num";
    if (t === "date" || t === "date_time") return "date";
    if (t === "boolean") return "bool";
    return "str";
  }

  interface Props {
    datasets: DatasetMeta[];
    activeDatasetId: string;
    calcFieldNames?: string[];
    onSelectDataset: (id: string) => void;
    onOpenFile: () => void;
    onRemoveDataset: (id: string) => void;
    onQuickAddField: (field: FieldSchema) => void;
    onDragStartField: (e: PointerEvent, field: FieldSchema) => void;
    onRemoveCalc?: (name: string) => void;
  }

  let {
    datasets,
    activeDatasetId,
    calcFieldNames = [],
    onSelectDataset,
    onOpenFile,
    onRemoveDataset,
    onQuickAddField,
    onDragStartField,
    onRemoveCalc,
  }: Props = $props();

  let search = $state("");

  const calcNameSet = $derived(new Set(calcFieldNames));

  const activeDataset = $derived(
    datasets.find((d) => d.id === activeDatasetId) ?? null
  );

  const filteredFields = $derived.by(() => {
    if (!activeDataset) return [];
    const q = search.trim().toLowerCase();
    if (!q) return activeDataset.fields;
    return activeDataset.fields.filter((f) => f.name.toLowerCase().includes(q));
  });

  const dimensions = $derived(filteredFields.filter((f) => f.role === "dimension"));
  const measures = $derived(filteredFields.filter((f) => f.role === "measure"));
</script>

<aside class="datapane" aria-label="Data Pane">
  <div class="pane-header">
    <span class="panel-label">Data</span>
  </div>

  {#if datasets.length > 0}
    <div class="dataset-select-wrap">
      <select
        class="input"
        value={activeDatasetId}
        onchange={(e) => onSelectDataset((e.currentTarget as HTMLSelectElement).value)}
      >
        {#each datasets as ds (ds.id)}
          <option value={ds.id}>{ds.name}</option>
        {/each}
      </select>
      {#if activeDataset}
        <div class="dataset-meta tabular-nums">
          <span>{activeDataset.source_format.toUpperCase()} · {formatRowCount(activeDataset.row_count)} rows</span>
          <button
            class="remove-ds"
            type="button"
            title="Remove dataset from workspace"
            onclick={() => onRemoveDataset(activeDataset.id)}
          >
            Remove
          </button>
        </div>
      {/if}
    </div>
  {/if}

  <div class="datapane-search">
    <input
      class="input"
      type="text"
      placeholder="Search fields..."
      bind:value={search}
      disabled={!activeDataset}
    />
  </div>

  <div class="datapane-body">
    {#if !activeDataset}
      <div class="empty-mini">
        <p class="empty-mini-title">No data source loaded</p>
        <p class="empty-mini-desc">
          Open CSV, JSON/NDJSON, Excel (.xlsx), or Parquet to start analyzing.
        </p>
        <button class="btn btn-primary open-cta" type="button" onclick={onOpenFile}>
          <Icon name="data" size={13} />
          <span>Open Data File</span>
        </button>
      </div>
    {:else}
      <div class="field-group">
        <div class="group-title">Dimensions ({dimensions.length})</div>
        {#each dimensions as f (f.name)}
          <div
            class="field-item dim"
            role="button"
            tabindex="0"
            onpointerdown={(e) => onDragStartField(e, f)}
            ondblclick={() => onQuickAddField(f)}
            onkeydown={(e) => (e.key === "Enter" || e.key === " ") && onQuickAddField(f)}
            title="Drag to shelf or double-click"
          >
            <span class="field-icon dim-icon"><Icon name={iconName(f.logical_type)} size={12} /></span>
            <span class="field-name">{f.name}</span>
            {#if onRemoveCalc && calcNameSet.has(f.name)}
              <button
                class="calc-del"
                type="button"
                aria-label="Remove calculated field {f.name}"
                title="Remove calculated field"
                onpointerdown={(e) => e.stopPropagation()}
                ondblclick={(e) => e.stopPropagation()}
                onkeydown={(e) => (e.key === "Enter" || e.key === " ") && e.stopPropagation()}
                onclick={(e) => {
                  e.stopPropagation();
                  onRemoveCalc(f.name);
                }}
              >×</button>
            {/if}
          </div>
        {/each}
      </div>

      <div class="group-sep"></div>

      <div class="field-group">
        <div class="group-title">Measures ({measures.length})</div>
        {#each measures as f (f.name)}
          <div
            class="field-item meas"
            role="button"
            tabindex="0"
            onpointerdown={(e) => onDragStartField(e, f)}
            ondblclick={() => onQuickAddField(f)}
            onkeydown={(e) => (e.key === "Enter" || e.key === " ") && onQuickAddField(f)}
            title="Drag to shelf or double-click"
          >
            <span class="field-icon meas-icon"><Icon name={iconName(f.logical_type)} size={12} /></span>
            <span class="field-name">{f.name}</span>
            {#if onRemoveCalc && calcNameSet.has(f.name)}
              <button
                class="calc-del"
                type="button"
                aria-label="Remove calculated field {f.name}"
                title="Remove calculated field"
                onpointerdown={(e) => e.stopPropagation()}
                ondblclick={(e) => e.stopPropagation()}
                onkeydown={(e) => (e.key === "Enter" || e.key === " ") && e.stopPropagation()}
                onclick={(e) => {
                  e.stopPropagation();
                  onRemoveCalc(f.name);
                }}
              >×</button>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </div>
</aside>

<style>
  .datapane {
    display: flex;
    flex-direction: column;
    width: var(--datapane-w);
    min-width: 190px;
    background: var(--bg-surface);
    border-right: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .pane-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 32px;
    padding: 0 12px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .dataset-select-wrap {
    padding: 8px 10px 6px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .dataset-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 5px;
    font-size: 10.5px;
    color: var(--text-muted);
  }

  .remove-ds {
    padding: 0;
    border: none;
    background: transparent;
    font-size: 10.5px;
    color: var(--text-muted);
    cursor: pointer;
  }

  .remove-ds:hover {
    color: var(--status-danger);
    text-decoration: underline;
  }

  .datapane-search {
    padding: 8px 10px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .datapane-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 8px 6px;
  }

  .empty-mini {
    padding: 8px 6px;
  }

  .empty-mini-title {
    margin: 0 0 4px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .empty-mini-desc {
    margin: 0 0 10px;
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .open-cta {
    width: 100%;
  }

  .field-group {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .group-title {
    padding: 4px 8px;
    font-size: 10px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
  }

  .group-sep {
    height: 1px;
    margin: 8px 6px;
    background: var(--border-subtle);
  }

  .field-item {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 24px;
    padding: 0 8px;
    border: none;
    border-radius: var(--radius-xs);
    background: transparent;
    font-size: 12px;
    color: var(--text-primary);
    text-align: left;
    cursor: grab;
  }

  .field-item:hover {
    background: var(--bg-surface-subtle);
  }

  .field-icon {
    width: 20px;
    font-size: 10px;
    font-weight: 700;
    text-align: center;
    flex-shrink: 0;
  }

  .dim-icon {
    color: var(--pill-dim-icon);
  }

  .meas-icon {
    color: var(--pill-meas-icon);
  }

  .field-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .calc-del {
    padding: 0 3px;
    border: none;
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--text-muted);
    font-size: 13px;
    line-height: 1;
    cursor: pointer;
    opacity: 0.45;
    flex-shrink: 0;
  }

  .field-item:hover .calc-del,
  .calc-del:focus-visible {
    opacity: 1;
  }

  .calc-del:hover {
    color: var(--status-danger);
    background: var(--status-danger-bg);
  }
</style>
