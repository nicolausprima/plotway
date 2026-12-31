<script lang="ts">
  import { formatIpcError, getEnabledDbDrivers, loadDbQuery, testDbConnection } from "../../lib/ipc";
  import type { DatasetMeta } from "../../lib/types";
  import { onMount } from "svelte";

  interface Props {
    onLoaded: (meta: DatasetMeta, query?: string) => void;
    onClose: () => void;
  }

  let { onLoaded, onClose }: Props = $props();

  let driver = $state("sqlite");
  let connection = $state("");
  let sql = $state("SELECT * FROM table_name LIMIT 1000");
  let enabledDrivers = $state<string[]>([]);
  let statusMsg = $state<string | null>(null);
  let error = $state<{ message: string; detail?: string } | null>(null);
  let busy = $state<"test" | "load" | null>(null);
  let dialogEl = $state<HTMLDivElement | null>(null);

  const connPlaceholder = $derived(
    driver === "sqlite"
      ? "C:\\data\\analytics.db"
      : driver === "duckdb"
        ? "C:\\data\\analytics.duckdb (planned)"
        : driver === "mysql"
          ? "mysql://user:pass@localhost:3306/dbname"
          : "postgres://user:pass@localhost:5432/dbname"
  );

  onMount(() => {
    dialogEl?.focus();
    const handleKeydown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeydown);

    getEnabledDbDrivers().then((res) => {
      enabledDrivers = res;
    });

    return () => window.removeEventListener("keydown", handleKeydown);
  });

  async function handleTest() {
    error = null;
    statusMsg = null;
    busy = "test";
    try {
      statusMsg = await testDbConnection(driver, connection, sql);
    } catch (err) {
      error = formatIpcError(err);
    } finally {
      busy = null;
    }
  }

  async function handleLoad() {
    error = null;
    statusMsg = null;
    busy = "load";
    try {
      const meta = await loadDbQuery(driver, connection, sql);
      onLoaded(meta, sql);
      onClose();
    } catch (err) {
      error = formatIpcError(err);
    } finally {
      busy = null;
    }
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div
    class="modal"
    role="dialog"
    aria-modal="true"
    aria-label="Database Connection"
    tabindex="-1"
    bind:this={dialogEl}
  >
    <div class="modal-header">
      <h3>Database Connection (Read-Only)</h3>
      <button class="btn btn-ghost btn-icon" type="button" onclick={onClose} aria-label="Close">×</button>
    </div>

    <div class="modal-body">
      <label class="field-lbl">
        Driver
        <select class="input" bind:value={driver}>
          <option value="sqlite">SQLite (local)</option>
          <option value="postgres">PostgreSQL (remote)</option>
          <option value="mysql">MySQL / MariaDB (remote)</option>
          <option value="duckdb">DuckDB (planned)</option>
        </select>
      </label>

      <label class="field-lbl">
        Connection String / File Path
        <input
          class="input mono"
          type="text"
          bind:value={connection}
          placeholder={connPlaceholder}
        />
      </label>

      <label class="field-lbl">
        SQL Query (SELECT / WITH only)
        <textarea class="sql-box mono" rows="4" bind:value={sql}></textarea>
      </label>

      <p class="hint">
        Enabled drivers: {enabledDrivers.length > 0 ? enabledDrivers.join(", ") : "none"}.
        Passwords are never saved in .plotway files.
      </p>

      {#if statusMsg}
        <div class="ok-box">{statusMsg}</div>
      {/if}
      {#if error}
        <div class="err-box">
          <div>{error.message}</div>
          {#if error.detail}
            <div class="err-detail">{error.detail}</div>
          {/if}
        </div>
      {/if}
    </div>

    <div class="modal-footer">
      <button class="btn" type="button" onclick={handleTest} disabled={busy !== null}>
        {busy === "test" ? "Testing..." : "Test Query"}
      </button>
      <button class="btn btn-primary" type="button" onclick={handleLoad} disabled={busy !== null}>
        {busy === "load" ? "Loading..." : "Load Data"}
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
    width: 460px;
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

  .sql-box {
    width: 100%;
    padding: 8px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-default);
    font-size: 12px;
    resize: vertical;
  }

  .hint {
    margin: 0;
    font-size: 11px;
    color: var(--text-muted);
  }

  .ok-box {
    padding: 6px 8px;
    border-radius: var(--radius-xs);
    border: 1px solid #bbf7d0;
    background: var(--status-success-bg);
    color: var(--status-success);
    font-size: 11.5px;
  }

  .err-box {
    padding: 6px 8px;
    border-radius: var(--radius-xs);
    border: 1px solid #fecaca;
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
  }
</style>
