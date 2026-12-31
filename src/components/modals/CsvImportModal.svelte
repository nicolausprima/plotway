<script lang="ts">
  import { onMount } from "svelte";
  import {
    formatIpcError,
    loadCsvWithOptions,
    previewCsvImport,
    removeDataset,
  } from "../../lib/ipc";
  import type { CsvImportOptions, CsvPreview, DatasetMeta } from "../../lib/types";

  interface Props {
    paths: string[];
    onImported: (metas: DatasetMeta[]) => void;
    onClose: () => void;
  }

  let { paths, onImported, onClose }: Props = $props();

  let activeIdx = $state(0);
  let delimiter = $state("auto");
  let encoding = $state("utf-8");
  let hasHeader = $state(true);
  let preview = $state<CsvPreview | null>(null);
  let loadingPreview = $state(false);
  let importing = $state(false);
  let error = $state<{ message: string; detail?: string } | null>(null);
  let dialogEl = $state<HTMLDivElement | null>(null);
  let previewSeq = 0;

  onMount(() => {
    dialogEl?.focus();
    const handleKeydown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !importing) {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeydown);
    return () => window.removeEventListener("keydown", handleKeydown);
  });

  const safeIdx = $derived(
    paths.length === 0 ? 0 : Math.min(activeIdx, paths.length - 1)
  );
  const activePath = $derived(paths[safeIdx] ?? "");

  function fileBaseName(path: string): string {
    const parts = path.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  function delimiterLabel(value: string): string {
    if (value === "\t" || value === "\\t") return "Tab";
    if (value === ",") return "Comma (,)";
    if (value === ";") return "Semicolon (;)";
    if (value === "|") return "Pipe (|)";
    return value;
  }

  function buildOptions(): CsvImportOptions {
    return {
      delimiter: delimiter === "auto" ? undefined : delimiter,
      has_header: hasHeader,
      encoding,
    };
  }

  $effect(() => {
    const path = activePath;
    const opts = buildOptions();
    if (!path) {
      preview = null;
      return;
    }
    const seq = ++previewSeq;
    loadingPreview = true;
    error = null;
    previewCsvImport(path, opts)
      .then((res) => {
        if (seq !== previewSeq) return;
        preview = res;
      })
      .catch((err) => {
        if (seq !== previewSeq) return;
        preview = null;
        error = formatIpcError(err);
      })
      .finally(() => {
        if (seq === previewSeq) {
          loadingPreview = false;
        }
      });
  });

  function handleTabKeydown(e: KeyboardEvent, idx: number) {
    if (paths.length <= 1) return;
    let nextIdx: number | null = null;
    if (e.key === "ArrowRight") nextIdx = (idx + 1) % paths.length;
    else if (e.key === "ArrowLeft") nextIdx = (idx - 1 + paths.length) % paths.length;
    else if (e.key === "Home") nextIdx = 0;
    else if (e.key === "End") nextIdx = paths.length - 1;
    if (nextIdx === null) return;
    e.preventDefault();
    activeIdx = nextIdx;
    const strip = (e.currentTarget as HTMLElement).parentElement;
    const tabs = strip?.querySelectorAll<HTMLButtonElement>('[role="tab"]');
    tabs?.[nextIdx]?.focus();
  }

  async function handleImport() {
    if (paths.length === 0 || importing) return;
    error = null;
    importing = true;
    const opts = buildOptions();
    const metas: DatasetMeta[] = [];
    try {
      for (const p of paths) {
        const meta = await loadCsvWithOptions(p, opts);
        metas.push(meta);
      }
      onImported(metas);
      onClose();
    } catch (err) {
      if (metas.length > 0) {
        await Promise.allSettled(metas.map((m) => removeDataset(m.id)));
      }
      error = formatIpcError(err);
    } finally {
      importing = false;
    }
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && !importing && onClose()}>
  <div
    class="modal"
    role="dialog"
    aria-modal="true"
    aria-label="Import CSV Options"
    tabindex="-1"
    bind:this={dialogEl}
  >
    <div class="modal-header">
      <h3>{paths.length > 1 ? `Import CSV Files (${paths.length})` : "Import CSV"}</h3>
      <button
        class="btn btn-ghost btn-icon"
        type="button"
        disabled={importing}
        onclick={onClose}
        aria-label="Close"
      >
        ×
      </button>
    </div>

    <div class="modal-body">
      {#if paths.length > 1}
        <div class="file-strip" role="tablist" aria-label="Selected CSV files">
          {#each paths as p, idx (p)}
            <button
              class="file-pill"
              class:active={idx === safeIdx}
              type="button"
              role="tab"
              aria-selected={idx === safeIdx}
              tabindex={idx === safeIdx ? 0 : -1}
              title={p}
              onclick={() => (activeIdx = idx)}
              onkeydown={(e) => handleTabKeydown(e, idx)}
            >
              {fileBaseName(p)}
            </button>
          {/each}
        </div>
        <p class="batch-note">These import options apply to all {paths.length} files in the batch.</p>
      {:else if activePath}
        <div class="single-file mono" title={activePath}>{fileBaseName(activePath)}</div>
      {/if}

      <div class="opts-row">
        <label class="field-lbl">
          Delimiter
          <select class="input" bind:value={delimiter} disabled={importing}>
            <option value="auto">Auto-detect</option>
            <option value=",">Comma (,)</option>
            <option value=";">Semicolon (;)</option>
            <option value={"\t"}>Tab</option>
            <option value="|">Pipe (|)</option>
          </select>
        </label>

        <label class="field-lbl">
          Encoding
          <select class="input" bind:value={encoding} disabled={importing}>
            <option value="utf-8">UTF-8</option>
            <option value="windows-1252">Windows-1252</option>
            <option value="latin-1">Latin-1 (ISO-8859-1)</option>
          </select>
        </label>

        <label class="header-check">
          <input type="checkbox" bind:checked={hasHeader} disabled={importing} />
          <span>First row is header</span>
        </label>
      </div>

      <div class="preview-header">
        <span class="preview-title">{preview && preview.rows.length > 8 ? "Preview (first 8 rows)" : "Preview"}</span>
        {#if loadingPreview}
          <span class="preview-meta">Loading preview...</span>
        {:else if preview?.detected_delimiter}
          <span class="detected-pill">
            Detected: {delimiterLabel(preview.detected_delimiter)}
          </span>
        {/if}
      </div>

      <div class="preview-wrap">
        {#if loadingPreview && !preview}
          <div class="preview-empty">Loading preview rows...</div>
        {:else if preview && preview.columns.length > 0}
          <table>
            <thead>
              <tr>
                {#each preview.columns as col, cIdx (`${col}-${cIdx}`)}
                  <th>{col}</th>
                {/each}
              </tr>
            </thead>
            <tbody>
              {#if preview.rows.length === 0}
                <tr>
                  <td class="preview-empty-cell" colspan={preview.columns.length}>
                    No data rows found.
                  </td>
                </tr>
              {:else}
                {#each preview.rows.slice(0, 8) as row, rIdx (rIdx)}
                  <tr>
                    {#each preview.columns as _, cIdx (cIdx)}
                      <td title={row[cIdx] ?? ""}>{row[cIdx] ?? ""}</td>
                    {/each}
                  </tr>
                {/each}
              {/if}
            </tbody>
          </table>
        {:else if !error}
          <div class="preview-empty">No preview available.</div>
        {/if}
      </div>

      {#if error}
        <div class="err-box" role="alert">
          <div>{error.message}</div>
          {#if error.detail}
            <div class="err-detail mono">{error.detail}</div>
          {/if}
        </div>
      {/if}
    </div>

    <div class="modal-footer">
      <button class="btn" type="button" disabled={importing} onclick={onClose}>Cancel</button>
      <button
        class="btn btn-primary"
        type="button"
        disabled={importing || paths.length === 0}
        onclick={handleImport}
      >
        {importing
          ? "Importing..."
          : paths.length > 1
            ? `Import ${paths.length} Files`
            : "Import"}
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
    width: 700px;
    max-width: calc(100vw - 32px);
    max-height: calc(100vh - 48px);
    display: flex;
    flex-direction: column;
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
    flex-shrink: 0;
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
    overflow-y: auto;
    min-height: 0;
  }

  .single-file {
    font-size: 11.5px;
    color: var(--text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .file-strip {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    padding-bottom: 2px;
  }

  .file-pill {
    padding: 4px 10px;
    border-radius: 999px;
    border: 1px solid var(--border-default);
    background: var(--bg-app);
    color: var(--text-secondary);
    font-size: 11.5px;
    white-space: nowrap;
    cursor: pointer;
    flex-shrink: 0;
  }

  .file-pill:hover {
    border-color: var(--accent);
    color: var(--text-primary);
  }

  .file-pill.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--text-primary);
    font-weight: 600;
  }

  .batch-note {
    margin: -4px 0 0;
    font-size: 11px;
    color: var(--text-muted);
  }

  .opts-row {
    display: grid;
    grid-template-columns: 1fr 1fr auto;
    gap: 10px;
    align-items: end;
  }

  .field-lbl {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .header-check {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    font-size: 12px;
    color: var(--text-secondary);
    white-space: nowrap;
    cursor: pointer;
  }

  .preview-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .preview-title {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
  }

  .preview-meta {
    font-size: 11px;
    color: var(--text-muted);
  }

  .detected-pill {
    padding: 2px 8px;
    border-radius: 999px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-app);
    color: var(--text-secondary);
    font-size: 11px;
  }

  .preview-wrap {
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    overflow: auto;
    max-height: 240px;
    min-height: 84px;
  }

  .preview-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 84px;
    padding: 12px;
    font-size: 12px;
    color: var(--text-muted);
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 11.5px;
  }

  th,
  td {
    height: 26px;
    padding: 0 8px;
    border-bottom: 1px solid var(--border-subtle);
    border-right: 1px solid var(--border-subtle);
    white-space: nowrap;
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: left;
  }

  thead th {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--bg-surface-subtle);
    border-bottom: 1px solid var(--border-default);
    font-weight: 600;
    color: var(--text-primary);
  }

  tbody tr:nth-child(even) td {
    background: var(--bg-app);
  }

  .preview-empty-cell {
    text-align: center;
    color: var(--text-muted);
    padding: 12px;
  }

  .err-box {
    padding: 6px 8px;
    border-radius: var(--radius-xs);
    border: 1px solid color-mix(in srgb, var(--status-danger) 30%, transparent);
    background: var(--status-danger-bg);
    color: var(--status-danger);
    font-size: 11.5px;
  }

  .err-detail {
    margin-top: 3px;
    opacity: 0.85;
    font-size: 11px;
  }

  .modal-footer {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    padding: 10px 14px;
    border-top: 1px solid var(--border-subtle);
    background: var(--bg-app);
    flex-shrink: 0;
  }

  @media (max-width: 560px) {
    .opts-row {
      grid-template-columns: 1fr;
    }
  }
</style>
