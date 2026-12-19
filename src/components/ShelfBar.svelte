<script lang="ts">
  import type { DatasetMeta, ShelfItem } from "../lib/types";
  import FieldPill from "./FieldPill.svelte";

  interface Props {
    label: string;
    shelfKey: "columns" | "rows";
    items: ShelfItem[];
    dataset: DatasetMeta | null;
    dragOver?: boolean;
    onUpdateItem: (index: number, next: ShelfItem) => void;
    onRemoveItem: (index: number) => void;
    onStartDragItem: (e: PointerEvent, index: number) => void;
  }

  let {
    label,
    shelfKey,
    items,
    dataset,
    dragOver = false,
    onUpdateItem,
    onRemoveItem,
    onStartDragItem,
  }: Props = $props();

  function getLogicalType(fieldName: string) {
    return dataset?.fields.find((f) => f.name === fieldName)?.logical_type;
  }
</script>

<div class="shelf-row">
  <span class="shelf-label">{label}</span>
  <div
    class="shelf-drop"
    class:drag-over={dragOver}
    data-drop-zone={shelfKey}
    role="region"
    aria-label="{label} shelf"
  >
    {#if items.length === 0}
      <span class="shelf-placeholder">Drag fields here...</span>
    {:else}
      {#each items as item, idx (`${item.field}-${idx}`)}
        <FieldPill
          {item}
          logicalType={getLogicalType(item.field)}
          source={shelfKey}
          index={idx}
          onUpdate={(next) => onUpdateItem(idx, next)}
          onRemove={() => onRemoveItem(idx)}
          onPointerStart={(e) => onStartDragItem(e, idx)}
        />
      {/each}
    {/if}
  </div>
</div>

<style>
  .shelf-row {
    display: flex;
    align-items: center;
    min-height: var(--shelf-min-h);
    padding: 4px 10px;
    gap: 8px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .shelf-row:last-child {
    border-bottom: none;
  }

  .shelf-label {
    width: 62px;
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .shelf-drop {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
    flex: 1;
    min-height: 24px;
    padding: 2px 6px;
    border-radius: var(--radius-sm);
    border: 1px dashed transparent;
    background: var(--bg-surface-subtle);
    transition: background 120ms ease, border-color 120ms ease;
  }

  .shelf-drop.drag-over {
    background: var(--accent-soft);
    border-color: var(--accent);
  }

  .shelf-placeholder {
    font-size: 11.5px;
    color: var(--text-muted);
    padding: 0 2px;
  }
</style>
