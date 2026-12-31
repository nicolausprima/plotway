<script lang="ts">
  import { onMount } from "svelte";
  import { getMcpSetupInfo, pickDirectory, type McpSetupInfo } from "../../lib/ipc";

  interface Props {
    onClose: () => void;
  }

  let { onClose }: Props = $props();

  let info = $state<McpSetupInfo | null>(null);
  let allowDir = $state("");
  let copied = $state(false);
  let loading = $state(true);
  let dialogEl = $state<HTMLDivElement | null>(null);

  const TOOLS = [
    ["list_datasets", "List loaded datasets & enabled drivers"],
    ["load_dataset", "Open CSV/TSV, JSON, Excel, or Parquet"],
    ["inspect_schema", "Inspect columns, types, and row counts"],
    ["get_table_page", "Read paginated raw rows (max 100)"],
    ["run_viz_query", "Run VizSpec aggregations (max 500)"],
    ["query_db_readonly", "Read-only SQLite / PostgreSQL / MySQL"],
    ["create_project", "Save a .plotway workbook for Desktop"],
  ] as const;

  const configJson = $derived(
    JSON.stringify(
      {
        mcpServers: {
          plotway: {
            command: info?.command_path ?? "plotway-mcp.exe",
            args: ["--allow-dir", allowDir.trim() || "C:\\path\\to\\your\\data"],
          },
        },
      },
      null,
      2
    )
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

    getMcpSetupInfo()
      .then((res) => {
        info = res;
        allowDir = res.default_allow_dir;
      })
      .finally(() => {
        loading = false;
      });

    return () => window.removeEventListener("keydown", handleKeydown);
  });

  async function handleBrowse() {
    const dir = await pickDirectory();
    if (dir) allowDir = dir;
  }

  async function handleCopy() {
    try {
      await navigator.clipboard.writeText(configJson);
      copied = true;
      window.setTimeout(() => (copied = false), 1800);
    } catch {
      copied = false;
    }
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div
    class="modal"
    role="dialog"
    aria-modal="true"
    aria-label="MCP Server Setup"
    tabindex="-1"
    bind:this={dialogEl}
  >
    <div class="modal-header">
      <div class="title-row">
        <h3>MCP Server (Built-in)</h3>
        {#if !loading && info}
          <span class="status-pill" class:ok={info.found} class:warn={!info.found}>
            {info.found ? "Ready" : "Not built yet"}
          </span>
        {/if}
      </div>
      <button class="btn btn-ghost btn-icon" type="button" onclick={onClose} aria-label="Close">×</button>
    </div>

    <div class="modal-body">
      <p class="intro">
        Connect AI assistants (Claude Desktop, Cursor, Antigravity) to Plotway locally over
        <code>stdio</code> with no open listening ports. The desktop app itself does not upload
        datasets, but MCP tool outputs are sent to your configured AI client (which may be a cloud
        service).
      </p>

      {#if !loading && info && !info.found}
        <div class="warn-box">
          <strong>Source build note:</strong> <code>plotway-mcp.exe</code> is bundled automatically in
          release installers. When running from source, build it with:
          <code class="cmd-line">cargo build --release -p tabrust-mcp --bin plotway-mcp</code>
        </div>
      {/if}

      <label class="field-lbl">
        Allowed Data Folder (<code>--allow-dir</code>)
        <div class="dir-row">
          <input
            class="input mono dir-input"
            type="text"
            bind:value={allowDir}
            placeholder="C:\Users\You\Documents\data"
          />
          <button class="btn btn-compact" type="button" onclick={handleBrowse}>Browse...</button>
        </div>
      </label>

      <div class="field-lbl">
        <div class="cfg-head">
          <span>MCP Client Configuration (JSON)</span>
          <button class="btn btn-compact" type="button" onclick={handleCopy}>
            {copied ? "Copied" : "Copy JSON"}
          </button>
        </div>
        <pre class="code-box mono">{configJson}</pre>
      </div>

      <div class="steps">
        <strong>Quick setup:</strong>
        <ol>
          <li>Pick the folder containing your CSV, Excel, Parquet, or SQLite files above.</li>
          <li>Click <strong>Copy JSON</strong> and paste into your AI app's MCP config file.</li>
          <li>
            Restart your AI client. 6 read-only tools + 1 project writer (<code>create_project</code>)
            activate automatically. Remote PostgreSQL/MySQL queries require adding the opt-in
            <code>--allow-remote-db</code> flag.
          </li>
        </ol>
      </div>

      <div class="tools-grid">
        {#each TOOLS as [name, desc]}
          <div class="tool-item">
            <code class="tool-name">{name}</code>
            <span class="tool-desc">{desc}</span>
          </div>
        {/each}
      </div>
    </div>

    <div class="modal-footer">
      <button class="btn btn-primary" type="button" onclick={onClose}>Done</button>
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
    width: 560px;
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
  }

  .title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .modal-header h3 {
    margin: 0;
    font-size: 13.5px;
    font-weight: 600;
  }

  .status-pill {
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 600;
  }

  .status-pill.ok {
    background: var(--pill-meas-bg);
    color: var(--status-success);
  }

  .status-pill.warn {
    background: var(--status-warning-bg);
    color: var(--status-warning);
  }

  .modal-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    overflow-y: auto;
  }

  .intro {
    margin: 0;
    font-size: 12px;
    line-height: 1.45;
    color: var(--text-secondary);
  }

  .warn-box {
    padding: 8px 10px;
    border-radius: var(--radius-xs);
    border: 1px solid color-mix(in srgb, var(--status-warning) 30%, transparent);
    background: var(--status-warning-bg);
    color: var(--status-warning);
    font-size: 11.5px;
    line-height: 1.45;
  }

  .cmd-line {
    display: block;
    margin-top: 4px;
    padding: 4px 6px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--status-warning) 8%, transparent);
    font-family: var(--font-mono, monospace);
    font-size: 11px;
    user-select: all;
  }

  .field-lbl {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .dir-row {
    display: flex;
    gap: 6px;
    align-items: center;
  }

  .dir-input {
    flex: 1 1 auto;
    min-width: 0;
  }

  .cfg-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .code-box {
    margin: 0;
    padding: 10px;
    border-radius: var(--radius-sm);
    background: var(--accent);
    color: var(--accent-soft);
    font-size: 11px;
    line-height: 1.45;
    overflow-x: auto;
    user-select: all;
  }

  .steps {
    font-size: 11.5px;
    color: var(--text-secondary);
    line-height: 1.45;
  }

  .steps ol {
    margin: 4px 0 0;
    padding-left: 18px;
  }

  .tools-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
  }

  .tool-item {
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 6px 8px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-subtle);
    background: var(--bg-app);
  }

  .tool-name {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .tool-desc {
    font-size: 10.5px;
    color: var(--text-muted);
  }

  .modal-footer {
    display: flex;
    justify-content: flex-end;
    padding: 10px 14px;
    border-top: 1px solid var(--border-subtle);
    background: var(--bg-app);
  }
</style>
