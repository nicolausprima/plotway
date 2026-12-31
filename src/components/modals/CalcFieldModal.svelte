<script lang="ts">
  import { onMount } from "svelte";
  import { formatIpcError, validateCalcField } from "../../lib/ipc";
  import type { CalcFieldSpec, FieldRole } from "../../lib/types";

  interface Props {
    datasetId: string;
    existingCalcs?: CalcFieldSpec[];
    onAdd: (calc: CalcFieldSpec) => void;
    onRemove?: (name: string) => void;
    onClose: () => void;
  }

  let { datasetId, existingCalcs = [], onAdd, onRemove, onClose }: Props = $props();

  let name = $state("");
  let expression = $state("");
  let role = $state<FieldRole>("measure");
  let error = $state<string | null>(null);
  let checking = $state(false);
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

  async function submit() {
    error = null;
    checking = true;
    try {
      await validateCalcField(datasetId, name, expression, existingCalcs);
      onAdd({ name: name.trim(), expression: expression.trim(), role });
      onClose();
    } catch (err) {
      error = formatIpcError(err).message;
    } finally {
      checking = false;
    }
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div
    class="modal"
    role="dialog"
    aria-modal="true"
    aria-label="Create Calculated Field"
    tabindex="-1"
    bind:this={dialogEl}
  >
    <div class="modal-header">
      <h3>Calculated Field (fx)</h3>
      <button class="btn btn-ghost btn-icon" type="button" onclick={onClose} aria-label="Close">×</button>
    </div>

    <div class="modal-body">
      <label class="field-lbl">
        Field Name
        <input class="input" type="text" bind:value={name} placeholder="e.g. profit_margin" />
      </label>

      <label class="field-lbl">
        Role
        <select class="input" bind:value={role}>
          <option value="measure">Measure (green)</option>
          <option value="dimension">Dimension (blue)</option>
        </select>
      </label>

      <label class="field-lbl">
        Expression
        <textarea
          class="expr-box mono"
          rows="3"
          bind:value={expression}
          placeholder="e.g. profit / sales * 100"
        ></textarea>
      </label>

      <p class="hint">
        Operators: <code>+ - * / ( )</code> · Functions: <code>abs, round, lower, upper, coalesce</code>
      </p>

      {#if existingCalcs.length > 0}
        <div class="existing-calcs">
          <div class="existing-title">Existing fields ({existingCalcs.length})</div>
          <div class="existing-list">
            {#each existingCalcs as calc (calc.name)}
              <div class="existing-item">
                <div class="existing-meta">
                  <span
                    class="existing-name"
                    class:dim-text={calc.role === "dimension"}
                    class:meas-text={calc.role === "measure"}
                  >{calc.name}</span>
                  <code class="existing-expr mono" title={calc.expression}>{calc.expression}</code>
                </div>
                {#if onRemove}
                  <button
                    class="existing-del"
                    type="button"
                    aria-label="Remove calculated field {calc.name}"
                    title="Remove {calc.name}"
                    onclick={() => onRemove(calc.name)}
                  >×</button>
                {/if}
              </div>
            {/each}
          </div>
        </div>
      {/if}

      {#if error}
        <div class="err-box" role="alert">{error}</div>
      {/if}
    </div>

    <div class="modal-footer">
      <button class="btn" type="button" onclick={onClose}>Cancel</button>
      <button class="btn btn-primary" type="button" disabled={checking} onclick={submit}>
        {checking ? "Validating..." : "Add Field"}
      </button>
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
    width: 400px;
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

  .field-lbl {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .expr-box {
    width: 100%;
    padding: 8px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-default);
    font-size: 12px;
    resize: vertical;
    color: var(--text-primary);
  }

  .hint {
    margin: 0;
    font-size: 11px;
    color: var(--text-muted);
  }

  .existing-calcs {
    display: flex;
    flex-direction: column;
    gap: 4px;
    border-top: 1px solid var(--border-subtle);
    padding-top: 8px;
  }

  .existing-title {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--text-secondary);
  }

  .existing-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 120px;
    overflow-y: auto;
  }

  .existing-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 4px 6px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-subtle);
    background: var(--bg-app);
  }

  .existing-meta {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .existing-name {
    font-size: 11.5px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dim-text {
    color: var(--pill-dim-icon);
  }

  .meas-text {
    color: var(--pill-meas-icon);
  }

  .existing-expr {
    font-size: 10.5px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .existing-del {
    padding: 0 4px;
    border: none;
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--text-muted);
    font-size: 14px;
    line-height: 1;
    cursor: pointer;
    flex-shrink: 0;
  }

  .existing-del:hover {
    color: var(--status-danger);
    background: var(--status-danger-bg);
  }

  .err-box {
    padding: 6px 8px;
    border-radius: var(--radius-xs);
    border: 1px solid #fecaca;
    background: var(--status-danger-bg);
    color: var(--status-danger);
    font-size: 11.5px;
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
