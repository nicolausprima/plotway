<script lang="ts">
  import type { Aggregation, NumberFormatKind, VizResult, VizSpec } from "../lib/types";
  import { formatValueWithOptions, shelfOutputName } from "../lib/utils/format";

  interface Props {
    result: VizResult;
    spec?: VizSpec;
    numberFormat?: NumberFormatKind;
    decimals?: number;
  }

  let { result, spec, numberFormat = "default", decimals }: Props = $props();
  const hasPercentOfTotal = $derived.by(() => {
    if (!spec) return false;
    const candidates = [
      ...spec.columns,
      ...spec.rows,
      ...(spec.marks.color ? [spec.marks.color] : []),
      ...(spec.marks.size ? [spec.marks.size] : []),
      ...(spec.marks.label ? [spec.marks.label] : []),
      ...(spec.marks.tooltip ?? []),
    ];
    return candidates.some(
      (item) => item.role === "measure" && item.table_calc === "percent_of_total"
    );
  });
  const effectiveNumberFormat = $derived<NumberFormatKind>(
    hasPercentOfTotal &&
      (!numberFormat || numberFormat === "default" || (numberFormat as string) === "auto")
      ? "percent"
      : numberFormat
  );
  const fmt = (n: number) => formatValueWithOptions(n, effectiveNumberFormat, decimals);

  function resolveAggMode(colName: string | undefined, currentSpec: VizSpec | undefined): Aggregation {
    if (!currentSpec) return "sum";
    const candidates = [
      ...currentSpec.columns,
      ...currentSpec.rows,
      ...(currentSpec.marks.color ? [currentSpec.marks.color] : []),
      ...(currentSpec.marks.size ? [currentSpec.marks.size] : []),
      ...(currentSpec.marks.label ? [currentSpec.marks.label] : []),
      ...(currentSpec.marks.tooltip ?? []),
    ].filter((item) => item.role === "measure");

    if (colName) {
      const matched =
        candidates.find((item) => shelfOutputName(item, true) === colName) ??
        candidates.find((item) => shelfOutputName(item, false) === colName) ??
        candidates.find((item) => item.field === colName);
      if (matched) return matched.agg ?? "sum";
    }
    return candidates[0]?.agg ?? "sum";
  }

  function minOf(values: number[]): number {
    let min = values[0];
    for (let i = 1; i < values.length; i++) {
      if (values[i] < min) min = values[i];
    }
    return min;
  }

  function maxOf(values: number[]): number {
    let max = values[0];
    for (let i = 1; i < values.length; i++) {
      if (values[i] > max) max = values[i];
    }
    return max;
  }

  function cellKey(rk: string, ck: string): string {
    return JSON.stringify([rk, ck]);
  }

  function combineCellValues(values: number[], mode: Aggregation): number | null {
    if (values.length === 0) {
      return mode === "sum" || mode === "count" ? 0 : null;
    }
    if (values.length === 1) return values[0];
    switch (mode) {
      case "sum":
      case "count":
        return values.reduce((a, b) => a + b, 0);
      case "avg":
        return values.reduce((a, b) => a + b, 0) / values.length;
      case "min":
        return minOf(values);
      case "max":
        return maxOf(values);
      case "median": {
        const sorted = [...values].sort((a, b) => a - b);
        const mid = Math.floor(sorted.length / 2);
        return sorted.length % 2 === 0
          ? (sorted[mid - 1] + sorted[mid]) / 2
          : sorted[mid];
      }
      case "count_distinct":
      case "none":
      default:
        // Non-additive when multiple rows collapse into one cell
        return null;
    }
  }

  function computeTotal(values: (number | null)[], mode: Aggregation): number | null {
    const nums = values.filter((v): v is number => v !== null && Number.isFinite(v));
    if (nums.length === 0) return null;
    switch (mode) {
      case "sum":
      case "count":
        return nums.reduce((a, b) => a + b, 0);
      case "min":
        return minOf(nums);
      case "max":
        return maxOf(nums);
      case "avg":
      case "median":
      case "count_distinct":
      case "none":
      default:
        // Not additive across pre-aggregated pivot cells
        return null;
    }
  }

  const NON_ADDITIVE_TOOLTIP = "Total not additive for this aggregation";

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
    const hasMeasure = valIdx >= 0;
    const aggMode = resolveAggMode(meas[0]?.c.name, spec);

    if (!hasMeasure) {
      return {
        hasMeasure: false,
        aggMode,
        rowLabel: rowIdx >= 0 ? result.columns[rowIdx].name : "Rows",
        totalLabel: "Total",
        colKeys: [] as string[],
        rowKeys: [] as string[],
        matrix: new Map<string, number | null>(),
        rowTotals: [] as (number | null)[],
        colTotals: [] as (number | null)[],
        grandTotal: null as number | null,
      };
    }

    const rowKeys: string[] = [];
    const colKeys: string[] = [];
    const rowSet = new Set<string>();
    const colSet = new Set<string>();
    const cellBuckets = new Map<string, number[]>();

    for (const r of result.rows) {
      const rk = rowIdx >= 0 ? String(r[rowIdx] ?? "–") : "Total";
      const ck = colIdx >= 0 ? String(r[colIdx] ?? "–") : result.columns[valIdx]?.name ?? "Value";
      const raw = r[valIdx];

      if (!rowSet.has(rk)) {
        rowSet.add(rk);
        rowKeys.push(rk);
      }
      if (!colSet.has(ck)) {
        colSet.add(ck);
        colKeys.push(ck);
      }

      if (raw !== null && raw !== undefined && raw !== "") {
        const v = typeof raw === "number" ? raw : Number(raw);
        if (Number.isFinite(v)) {
          const key = cellKey(rk, ck);
          const bucket = cellBuckets.get(key);
          if (bucket) {
            bucket.push(v);
          } else {
            cellBuckets.set(key, [v]);
          }
        }
      }
    }

    const matrix = new Map<string, number | null>();
    for (const rk of rowKeys) {
      for (const ck of colKeys) {
        const key = cellKey(rk, ck);
        matrix.set(key, combineCellValues(cellBuckets.get(key) ?? [], aggMode));
      }
    }

    const rowTotals = rowKeys.map((rk) =>
      computeTotal(
        colKeys.map((ck) => matrix.get(cellKey(rk, ck)) ?? null),
        aggMode
      )
    );
    const colTotals = colKeys.map((ck) =>
      computeTotal(
        rowKeys.map((rk) => matrix.get(cellKey(rk, ck)) ?? null),
        aggMode
      )
    );
    const allCells: (number | null)[] = [];
    for (const rk of rowKeys) {
      for (const ck of colKeys) {
        allCells.push(matrix.get(cellKey(rk, ck)) ?? null);
      }
    }
    const grandTotal = computeTotal(allCells, aggMode);
    const totalLabel = aggMode === "min" ? "Min" : aggMode === "max" ? "Max" : "Total";

    return {
      hasMeasure: true,
      aggMode,
      rowLabel: rowIdx >= 0 ? result.columns[rowIdx].name : "Rows",
      totalLabel,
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
  {#if !pivot.hasMeasure}
    <div class="pivot-empty">Add a measure to calculate values.</div>
  {:else}
    <table>
      <thead>
        <tr>
          <th class="sticky-col">{pivot.rowLabel}</th>
          {#each pivot.colKeys as ck (ck)}
            <th class="num">{ck}</th>
          {/each}
          <th class="num total-hdr">{pivot.totalLabel}</th>
        </tr>
      </thead>
      <tbody>
        {#each pivot.rowKeys as rk, rIdx (rk)}
          {@const rt = pivot.rowTotals[rIdx]}
          <tr>
            <td class="sticky-col row-hdr">{rk}</td>
            {#each pivot.colKeys as ck (ck)}
              {@const cellVal = pivot.matrix.get(cellKey(rk, ck)) ?? null}
              <td
                class="num tabular-nums"
                title={cellVal === null && (pivot.aggMode === "count_distinct" || pivot.aggMode === "none")
                  ? NON_ADDITIVE_TOOLTIP
                  : undefined}
              >
                {cellVal === null ? "–" : fmt(cellVal)}
              </td>
            {/each}
            <td
              class="num tabular-nums total-cell"
              title={rt === null ? NON_ADDITIVE_TOOLTIP : undefined}
            >
              {rt === null ? "–" : fmt(rt)}
            </td>
          </tr>
        {/each}
      </tbody>
      <tfoot>
        <tr>
          <th class="sticky-col total-hdr">{pivot.totalLabel}</th>
          {#each pivot.colTotals as ct, cIdx (cIdx)}
            <th
              class="num tabular-nums total-hdr"
              title={ct === null ? NON_ADDITIVE_TOOLTIP : undefined}
            >
              {ct === null ? "–" : fmt(ct)}
            </th>
          {/each}
          <th
            class="num tabular-nums grand-total"
            title={pivot.grandTotal === null ? NON_ADDITIVE_TOOLTIP : undefined}
          >
            {pivot.grandTotal === null ? "–" : fmt(pivot.grandTotal)}
          </th>
        </tr>
      </tfoot>
    </table>
  {/if}
</div>

<style>
  .pivot-wrap {
    width: 100%;
    height: 100%;
    overflow: auto;
  }

  .pivot-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    min-height: 120px;
    padding: 16px;
    font-size: 12.5px;
    color: var(--text-muted);
    text-align: center;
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
