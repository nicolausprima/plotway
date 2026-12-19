<script lang="ts">
  import type { NumberFormatKind, VizResult } from "../lib/types";
  import { formatValueWithOptions } from "../lib/utils/format";

  interface Props {
    result: VizResult;
    numberFormat?: NumberFormatKind;
    decimals?: number;
  }

  let { result, numberFormat = "default", decimals }: Props = $props();
  const fmt = (n: number) => formatValueWithOptions(n, numberFormat, decimals);

  const pivot = $derived.by(() => {
    const dims = result.columns
      .map((c, i) => ({ c, i }))
      .filter((x) => x.c.role === "dimension");
    const meas = result.columns
      .map((c, i) => ({ c, i }))
      .filter((x) => x.c.role === "measure");

    const rowIdx = dims[0]?.i ?? -1;
    const colIdx = dims[1]?.i ?? -1;
    const valIdx = meas[0]?.i ?? -1;

    const rowKeys: string[] = [];
    const colKeys: string[] = [];
    const rowSet = new Set<string>();
    const colSet = new Set<string>();
    const matrix = new Map<string, number>();

    for (const r of result.rows) {
      const rk = rowIdx >= 0 ? String(r[rowIdx] ?? "-") : "Total";
      const ck = colIdx >= 0 ? String(r[colIdx] ?? "-") : result.columns[valIdx]?.name ?? "Value";
      const v = valIdx >= 0 && typeof r[valIdx] === "number" ? (r[valIdx] as number) : Number(r[valIdx] ?? 0);
      const num = Number.isFinite(v) ? v : 0;

      if (!rowSet.has(rk)) {
        rowSet.add(rk);
        rowKeys.push(rk);
      }
      if (!colSet.has(ck)) {
        colSet.add(ck);
        colKeys.push(ck);
      }
      const key = `${rk}\u0000${ck}`;
      matrix.set(key, (matrix.get(key) ?? 0) + num);
    }

    const rowTotals = rowKeys.map((rk) =>
      colKeys.reduce((acc, ck) => acc + (matrix.get(`${rk}\u0000${ck}`) ?? 0), 0)
    );
    const colTotals = colKeys.map((ck) =>
      rowKeys.reduce((acc, rk) => acc + (matrix.get(`${rk}\u0000${ck}`) ?? 0), 0)
    );
    const grandTotal = rowTotals.reduce((a, b) => a + b, 0);

    return {
      rowLabel: rowIdx >= 0 ? result.columns[rowIdx].name : "Baris",
      colKeys,
      rowKeys,
      matrix,
      rowTotals,
      colTotals,
      grandTotal,
    };
  });
</script>

<div class="pivot-wrap">
  <table>
    <thead>
      <tr>
        <th class="sticky-col">{pivot.rowLabel}</th>
        {#each pivot.colKeys as ck (ck)}
          <th class="num">{ck}</th>
        {/each}
        <th class="num total-hdr">Total</th>
      </tr>
    </thead>
    <tbody>
      {#each pivot.rowKeys as rk, rIdx (rk)}
        <tr>
          <td class="sticky-col row-hdr">{rk}</td>
          {#each pivot.colKeys as ck (ck)}
            <td class="num tabular-nums">
              {fmt(pivot.matrix.get(`${rk}\u0000${ck}`) ?? 0)}
            </td>
          {/each}
          <td class="num tabular-nums total-cell">{fmt(pivot.rowTotals[rIdx])}</td>
        </tr>
      {/each}
    </tbody>
    <tfoot>
      <tr>
        <th class="sticky-col total-hdr">Total</th>
        {#each pivot.colTotals as ct, cIdx (cIdx)}
          <th class="num tabular-nums total-hdr">{fmt(ct)}</th>
        {/each}
        <th class="num tabular-nums grand-total">{fmt(pivot.grandTotal)}</th>
      </tr>
    </tfoot>
  </table>
</div>

<style>
  .pivot-wrap {
    width: 100%;
    height: 100%;
    overflow: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  th,
  td {
    height: 26px;
    padding: 0 10px;
    border-bottom: 1px solid var(--border-subtle);
    border-right: 1px solid var(--border-subtle);
    white-space: nowrap;
  }

  thead th {
    position: sticky;
    top: 0;
    z-index: 2;
    height: 28px;
    background: var(--bg-surface-subtle);
    border-bottom: 1px solid var(--border-default);
    font-weight: 600;
    text-align: left;
  }

  .sticky-col {
    position: sticky;
    left: 0;
    z-index: 1;
    background: var(--bg-surface);
  }

  thead th.sticky-col {
    z-index: 3;
    background: var(--bg-surface-subtle);
  }

  .row-hdr {
    font-weight: 500;
  }

  .num {
    text-align: right;
  }

  .total-hdr,
  .total-cell {
    background: var(--bg-surface-subtle);
    font-weight: 600;
  }

  .grand-total {
    background: var(--accent-soft);
    color: var(--text-primary);
    font-weight: 700;
  }
</style>
