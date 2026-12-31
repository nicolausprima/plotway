<script lang="ts">
  import type { NumberFormatKind, TablePage } from "../lib/types";
  import { formatCell, formatRowCount } from "../lib/utils/format";

  interface Props {
    page: TablePage;
    loading?: boolean;
    numberFormat?: NumberFormatKind;
    decimals?: number;
    onPageChange: (offset: number) => void;
  }

  let { page, loading = false, numberFormat = "default", decimals, onPageChange }: Props = $props();

  const startRow = $derived(page.total_rows === 0 ? 0 : page.offset + 1);
  const endRow = $derived(Math.min(page.offset + page.rows.length, page.total_rows));
  const hasPrev = $derived(page.offset > 0);
  const hasNext = $derived(page.offset + page.limit < page.total_rows);
</script>

<div class="table-wrap">
  <div class="table-scroll">
    <table>
      <thead>
        <tr>
          {#each page.columns as col (col.name)}
            <th class:num={col.logical_type === "integer" || col.logical_type === "float"}>
              {col.name}
            </th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#if page.rows.length === 0}
          <tr>
            <td class="empty-row" colspan={Math.max(1, page.columns.length)}>
              No rows to display.
            </td>
          </tr>
        {:else}
          {#each page.rows as row, rIdx (rIdx)}
            <tr>
              {#each page.columns as col, cIdx (col.name)}
                {@const cellText = formatCell(row[cIdx], numberFormat, decimals)}
                <td
                  class:num={col.logical_type === "integer" || col.logical_type === "float"}
                  class:tabular-nums={col.logical_type === "integer" || col.logical_type === "float"}
                  title={cellText}
                >
                  {cellText}
                </td>
              {/each}
            </tr>
          {/each}
        {/if}
      </tbody>
    </table>
  </div>

  <div class="pager tabular-nums">
    <span>
      Showing {formatRowCount(startRow)}–{formatRowCount(endRow)} of {formatRowCount(page.total_rows)} rows · {page.elapsed_ms} ms
    </span>
    <div class="pager-btns">
      <button
        class="btn"
        type="button"
        disabled={!hasPrev || loading}
        onclick={() => onPageChange(Math.max(0, page.offset - page.limit))}
      >
        Previous
      </button>
      <button
        class="btn"
        type="button"
        disabled={!hasNext || loading}
        onclick={() => onPageChange(page.offset + page.limit)}
      >
        Next
      </button>
    </div>
  </div>
</div>

<style>
  .table-wrap {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    min-height: 0;
  }

  .table-scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  thead th {
    position: sticky;
    top: 0;
    z-index: 2;
    height: 28px;
    padding: 0 10px;
    background: var(--bg-surface-subtle);
    border-bottom: 1px solid var(--border-default);
    font-weight: 600;
    color: var(--text-primary);
    text-align: left;
    white-space: nowrap;
  }

  tbody td {
    height: 26px;
    padding: 0 10px;
    border-bottom: 1px solid var(--border-subtle);
    color: var(--text-primary);
    white-space: nowrap;
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  tbody tr:hover td {
    background: var(--bg-surface-subtle);
  }

  tbody td.empty-row {
    height: 72px;
    max-width: none;
    text-align: center;
    color: var(--text-muted);
    background: transparent;
  }

  tbody tr:hover td.empty-row {
    background: transparent;
  }

  th.num,
  td.num {
    text-align: right;
  }

  .pager {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: 8px;
    border-top: 1px solid var(--border-subtle);
    font-size: 11.5px;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .pager-btns {
    display: flex;
    gap: 6px;
  }
</style>
