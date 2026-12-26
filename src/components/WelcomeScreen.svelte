<script lang="ts">
  import type { RecentFileEntry } from "../lib/utils/recent";

  interface Props {
    recentFiles: RecentFileEntry[];
    loadingSample?: boolean;
    hasActiveWorkspace?: boolean;
    onOpenFile: () => void;
    onTrySample: () => void;
    onOpenProject: () => void;
    onOpenRecent: (entry: RecentFileEntry) => void;
    onClearRecent: () => void;
    onStartTour: () => void;
    onDismiss: () => void;
  }

  let {
    recentFiles,
    loadingSample = false,
    hasActiveWorkspace = false,
    onOpenFile,
    onTrySample,
    onOpenProject,
    onOpenRecent,
    onClearRecent,
    onStartTour,
    onDismiss,
  }: Props = $props();

  function middleTruncatePath(fullPath: string, maxLen = 58): string {
    if (fullPath.length <= maxLen) return fullPath;
    const sep = fullPath.includes("\\") ? "\\" : "/";
    const parts = fullPath.split(/[\\/]/);
    if (parts.length <= 3) {
      const keep = Math.floor((maxLen - 3) / 2);
      return `${fullPath.slice(0, keep)}...${fullPath.slice(-keep)}`;
    }
    const tail = parts.slice(-2).join(sep);
    const headBudget = Math.max(12, maxLen - tail.length - 5);
    let head = parts[0];
    for (let i = 1; i < parts.length - 2; i++) {
      const candidate = `${head}${sep}${parts[i]}`;
      if (candidate.length > headBudget) break;
      head = candidate;
    }
    return `${head}${sep}...${sep}${tail}`;
  }

  function formatRelative(ts: number): string {
    const diff = Math.max(0, Date.now() - ts);
    const min = Math.floor(diff / 60000);
    if (min < 1) return "Just now";
    if (min < 60) return `${min}m ago`;
    const hrs = Math.floor(min / 60);
    if (hrs < 24) return `${hrs}h ago`;
    const days = Math.floor(hrs / 24);
    return `${days}d ago`;
  }
</script>

<div class="welcome-root" role="region" aria-label="Welcome to Plotway">
  <div class="welcome-card">
    <div class="welcome-head">
      <svg class="welcome-logo" width="44" height="44" viewBox="0 0 256 256" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
        <rect x="12" y="12" width="232" height="232" rx="48" fill="#F8FAFC" stroke="#E2E8F0" stroke-width="6"/>
        <rect x="46" y="64" width="110" height="36" rx="18" fill="#2563EB"/>
        <rect x="166" y="64" width="44" height="36" rx="18" fill="#DBEAFE" stroke="#93C5FD" stroke-width="3"/>
        <rect x="46" y="112" width="76" height="36" rx="18" fill="#16A34A"/>
        <rect x="132" y="112" width="78" height="36" rx="18" fill="#18181B"/>
        <rect x="46" y="160" width="164" height="36" rx="18" fill="#DCFCE7" stroke="#86EFAC" stroke-width="3"/>
        <circle cx="70" cy="178" r="9" fill="#16A34A"/>
      </svg>
      <div>
        <h1 class="welcome-title">Welcome to Plotway</h1>
        <p class="welcome-sub">Fast, local visual analytics. Open your own data or explore a pre-built retail dashboard.</p>
      </div>
    </div>

    <div class="action-grid">
      <button class="action-card primary" type="button" disabled={loadingSample} onclick={onTrySample}>
        <span class="action-badge">Instant</span>
        <strong>{loadingSample ? "Loading sample..." : "Try Sample Data"}</strong>
        <span class="action-desc">500-row retail sales dataset with 3 sheets and an executive dashboard.</span>
      </button>

      <button class="action-card" type="button" onclick={onOpenFile}>
        <span class="action-badge subtle">Local file</span>
        <strong>Open Data File</strong>
        <span class="action-desc">CSV, TSV, JSON, NDJSON, Excel, or Parquet. (Use DB for SQLite, PostgreSQL, or MySQL.)</span>
      </button>

      <button class="action-card" type="button" onclick={onOpenProject}>
        <span class="action-badge subtle">Workspace</span>
        <strong>Open Project</strong>
        <span class="action-desc">Resume a saved <code>.plotway</code> workbook with all sheets and styles.</span>
      </button>
    </div>

    {#if recentFiles.length > 0}
      <div class="recent-section">
        <div class="recent-hdr">
          <span class="recent-label">Recent Files</span>
          <button class="link-btn" type="button" onclick={onClearRecent}>Clear</button>
        </div>
        <div class="recent-list">
          {#each recentFiles as entry (entry.path)}
            <button class="recent-row" type="button" title={entry.path} onclick={() => onOpenRecent(entry)}>
              <span class="recent-kind" class:proj={entry.kind === "project"}>
                {entry.kind === "project" ? "PW" : "DATA"}
              </span>
              <span class="recent-info">
                <span class="recent-name">{entry.name}</span>
                <span class="recent-path">{middleTruncatePath(entry.path)}</span>
              </span>
              <span class="recent-time">{formatRelative(entry.openedAt)}</span>
            </button>
          {/each}
        </div>
      </div>
    {/if}

    <div class="welcome-foot">
      <button class="link-btn strong" type="button" onclick={onStartTour}>Start Quick Tour (5 steps)</button>
      {#if hasActiveWorkspace}
        <button
          class="continue-btn"
          type="button"
          title="Return to your currently open workspace (in-memory session)"
          onclick={onDismiss}
        >
          Continue last session →
        </button>
      {:else}
        <button class="link-btn" type="button" onclick={onDismiss}>
          Skip to empty workspace
        </button>
      {/if}
    </div>
  </div>
</div>

<style>
  .welcome-root {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 28px;
    background: var(--bg-app);
    overflow-y: auto;
  }

  .welcome-card {
    width: 100%;
    max-width: 780px;
    padding: 32px;
    border-radius: 14px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    box-shadow: 0 12px 36px rgba(24, 24, 27, 0.06);
    display: flex;
    flex-direction: column;
    gap: 24px;
  }

  .welcome-head {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .welcome-logo {
    display: block;
    flex: none;
  }

  .welcome-title {
    margin: 0;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.02em;
    color: var(--text-primary);
  }

  .welcome-sub {
    margin: 4px 0 0;
    font-size: 13px;
    color: var(--text-secondary);
  }

  .action-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }

  .action-card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 16px;
    border-radius: 10px;
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    text-align: left;
    color: var(--text-primary);
    cursor: pointer;
    transition: border-color 140ms ease, transform 140ms ease, box-shadow 140ms ease;
  }

  .action-card:hover:not(:disabled) {
    border-color: var(--accent);
    transform: translateY(-1px);
    box-shadow: 0 6px 16px rgba(24, 24, 27, 0.06);
  }

  .action-card:disabled {
    opacity: 0.6;
    cursor: wait;
  }

  .action-card.primary {
    border-color: #93c5fd;
    background: #eff6ff;
  }

  .action-card strong {
    font-size: 13.5px;
    font-weight: 600;
  }

  .action-desc {
    font-size: 11.5px;
    line-height: 1.45;
    color: var(--text-secondary);
  }

  .action-badge {
    padding: 2px 7px;
    border-radius: 999px;
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.02em;
    background: #2563eb;
    color: #fff;
  }

  .action-badge.subtle {
    background: var(--bg-surface-subtle);
    color: var(--text-secondary);
  }

  .recent-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    border-top: 1px solid var(--border-subtle);
    padding-top: 16px;
  }

  .recent-hdr {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .recent-label {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
  }

  .recent-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .recent-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 10px;
    border-radius: 8px;
    border: 1px solid transparent;
    background: transparent;
    text-align: left;
    cursor: pointer;
    width: 100%;
  }

  .recent-row:hover {
    background: var(--bg-surface-subtle);
    border-color: var(--border-subtle);
  }

  .recent-kind {
    font-size: 9.5px;
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 4px;
    background: #dbeafe;
    color: #1d4ed8;
    flex: none;
  }

  .recent-kind.proj {
    background: #dcfce7;
    color: #15803d;
  }

  .recent-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }

  .recent-name {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .recent-path {
    font-size: 11px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .recent-time {
    font-size: 11px;
    color: var(--text-muted);
    flex: none;
  }

  .welcome-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-top: 1px solid var(--border-subtle);
    padding-top: 14px;
  }

  .link-btn {
    border: none;
    background: transparent;
    padding: 2px 4px;
    font-size: 12px;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .link-btn:hover {
    color: var(--text-primary);
    text-decoration: underline;
  }

  .link-btn.strong {
    color: #2563eb;
    font-weight: 600;
  }

  .continue-btn {
    display: inline-flex;
    align-items: center;
    padding: 6px 14px;
    border-radius: 999px;
    border: 1px solid #93c5fd;
    background: #eff6ff;
    color: #1d4ed8;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: background 120ms ease, border-color 120ms ease;
  }

  .continue-btn:hover {
    background: #dbeafe;
    border-color: #2563eb;
  }

  @media (max-width: 720px) {
    .action-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
