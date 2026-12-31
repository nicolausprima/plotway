<script lang="ts">
  import { onMount } from "svelte";
  import { formatIpcError, getFieldValues } from "../lib/ipc";
  import type { FieldSchema, FilterSpec } from "../lib/types";

  interface Props {
    datasetId: string;
    field: FieldSchema;
    onApply: (filter: FilterSpec) => void;
    onClose: () => void;
  }

  let { datasetId, field, onApply, onClose }: Props = $props();

  let search = $state("");
  let values = $state<string[]>([]);
  let selected = $state<Set<string>>(new Set());
  let exclude = $state(false);
  let minVal = $state<string | number | null>("");
  let maxVal = $state<string | number | null>("");
  let startDate = $state("");
  let endDate = $state("");
  let loadingVals = $state(false);
  let error = $state<string | null>(null);
  let fetchError = $state<string | null>(null);
  let fetchSeq = 0;
  let dialogEl = $state<HTMLDivElement | null>(null);

  onMount(() => {
    dialogEl?.focus();
    const handleKeydown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeydown);
    return () => window.removeEventListener("keydown", handleKeydown);
  });

  const isNumeric = $derived(field.logical_type === "integer" || field.logical_type === "float");
  const isDate = $derived(field.logical_type === "date" || field.logical_type === "date_time");

  async function fetchValues() {
    if (isNumeric || isDate) return;
    const seq = ++fetchSeq;
    loadingVals = true;
    fetchError = null;
    try {
      const next = await getFieldValues(datasetId, field.name, search, 200);
      if (seq !== fetchSeq) return;
      values = next;
    } catch (err) {
      if (seq !== fetchSeq) return;
      values = [];
      fetchError = formatIpcError(err).message || "Failed to load field values.";
    } finally {
      if (seq === fetchSeq) {
        loadingVals = false;
      }
    }
  }

  $effect(() => {
    void datasetId;
    void field.name;
    void search;
    fetchValues();
  });

  function toggleValue(val: string) {
    const next = new Set(selected);
    if (next.has(val)) next.delete(val);
    else next.add(val);
    selected = next;
    if (error && next.size > 0) error = null;
  }

  function submit() {
    error = null;
    if (isNumeric) {
      const minText = String(minVal ?? "").trim();
      const maxText = String(maxVal ?? "").trim();
      if (minText === "" && maxText === "") {
        error = "Enter a minimum value, a maximum value, or both.";
        return;
      }
      const min = minText === "" ? undefined : Number(minText);
      const max = maxText === "" ? undefined : Number(maxText);
      if ((min !== undefined && !Number.isFinite(min)) || (max !== undefined && !Number.isFinite(max))) {
        error = "Enter valid finite numbers for the range bounds.";
        return;
      }
      if (min !== undefined && max !== undefined && min > max) {
        error = "Minimum must be less than or equal to maximum.";
        return;
      }
      onApply({ kind: "range", field: field.name, min, max });
    } else if (isDate) {
      const start = startDate.trim();
      const end = endDate.trim();
      if (!start && !end) {
        error = "Select a start date, an end date, or both.";
        return;
      }
      if (start && end && start > end) {
        error = "Start date must be on or before end date.";
        return;
      }
      onApply({
        kind: "date_range",
        field: field.name,
        start: start || undefined,
        end: end || undefined,
      });
    } else {
      if (selected.size === 0) {
        error = "Select at least one value before applying the filter.";
        return;
      }
      onApply({
        kind: "in",
        field: field.name,
        values: [...selected],
        exclude,
      });
    }
    onClose();
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div class="modal" role="dialog" aria-modal="true" aria-label="Filter {field.name}" tabindex="-1" bind:this={dialogEl}>
    <div class="modal-header">
      <h3>Filter: {field.name}</h3>
      <button class="btn btn-ghost btn-icon" type="button" onclick={onClose} aria-label="Close">×</button>
    </div>

    <div class="modal-body">
      {#if isNumeric}
        <div class="row-2">
          <label class="field-lbl">
            Minimum
            <input class="input tabular-nums" type="number" bind:value={minVal} placeholder="No limit" />
          </label>
          <label class="field-lbl">
            Maximum
            <input class="input tabular-nums" type="number" bind:value={maxVal} placeholder="No limit" />
          </label>
        </div>
      {:else if isDate}
        <div class="row-2">
          <label class="field-lbl">
            Start date
            <input class="input" type="date" bind:value={startDate} />
          </label>
          <label class="field-lbl">
            End date
            <input class="input" type="date" bind:value={endDate} />
          </label>
        </div>
      {:else}
        <input class="input" type="text" placeholder="Search values..." bind:value={search} />
        <label class="exclude-row">
          <input type="checkbox" bind:checked={exclude} />
          <span>Exclude selected values</span>
        </label>
        <div class="val-list">
          {#if loadingVals}
            <p class="muted-msg">Loading values...</p>
          {:else if fetchError}
            <div class="err-box fetch-err" role="alert">{fetchError}</div>
          {:else if values.length === 0}
            <p class="muted-msg">No values found.</p>
          {:else}
            {#each values as val (val)}
              <label class="val-item">
                <input type="checkbox" checked={selected.has(val)} onchange={() => toggleValue(val)} />
                <span>{val}</span>
              </label>
            {/each}
          {/if}
        </div>
      {/if}
      {#if error}
        <div class="err-box" role="alert">{error}</div>
      {/if}
    </div>

    <div class="modal-footer">
      <button class="btn" type="button" onclick={onClose}>Cancel</button>
      <button class="btn btn-primary" type="button" onclick={submit}>Apply Filter</button>
    </div>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(24, 24, 27, 0.25);
  }

  .modal {
    width: 360px;
    max-width: calc(100vw - 32px);
    border-radius: var(--radius-md);
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    box-shadow: var(--shadow-floating);
    overflow: hidden;
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .modal-header h3 {
    margin: 0;
    font-size: 13.5px;
    font-weight: 600;
  }

  .modal-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
  }

  .row-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .field-lbl {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .exclude-row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .val-list {
    max-height: 210px;
    overflow-y: auto;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    padding: 4px;
  }

  .val-item {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 4px 6px;
    border-radius: var(--radius-xs);
    font-size: 12px;
    cursor: pointer;
  }

  .val-item:hover {
    background: var(--bg-surface-subtle);
  }

  .muted-msg {
    margin: 8px;
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .err-box {
    padding: 6px 8px;
    border-radius: var(--radius-xs);
    border: 1px solid #fecaca;
    background: var(--status-danger-bg);
    color: var(--status-danger);
    font-size: 11.5px;
  }

  .fetch-err {
    margin: 4px;
  }

  .modal-footer {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    padding: 10px 14px;
    border-top: 1px solid var(--border-subtle);
    background: var(--bg-app);
  }
</style>
