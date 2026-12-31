<script lang="ts">
  import { onMount } from "svelte";
  import type { TextStyle } from "../lib/types";
  import Icon from "./Icon.svelte";

  interface Props {
    x: number;
    y: number;
    style: TextStyle;
    onChange: (next: TextStyle) => void;
    onClose: () => void;
  }

  let { x, y, style, onChange, onClose }: Props = $props();

  let openMenu = $state<"font" | "size" | null>(null);
  let dialogEl = $state<HTMLDivElement | null>(null);

  onMount(() => {
    dialogEl?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        if (openMenu) {
          openMenu = null;
        } else {
          onClose();
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const fonts: { id: NonNullable<TextStyle["font_family"]>; label: string; preview: string }[] = [
    { id: "sans", label: "Sans (Inter)", preview: "font-family: var(--font-sans);" },
    { id: "serif", label: "Serif (Georgia)", preview: "font-family: Georgia, 'Times New Roman', serif;" },
    { id: "mono", label: "Mono (Code)", preview: "font-family: var(--font-mono);" },
  ];

  const sizes = [12, 13, 14, 16, 18, 20, 24, 28, 32];
  const swatches = ["#18181B", "#52525B", "#2563EB", "#16A34A", "#DC2626", "#D97706"];

  const currentFont = $derived(
    fonts.find((f) => f.id === (style.font_family ?? "sans")) ?? fonts[0]
  );
  const currentSize = $derived(style.font_size ?? 14);

  const safeX = $derived(
    Math.min(x, (typeof window !== "undefined" ? window.innerWidth : 1200) - 252)
  );
  const safeY = $derived(
    Math.min(
      y,
      (typeof window !== "undefined" ? window.innerHeight : 760) - (openMenu ? 268 : 220)
    )
  );

  function patch(p: Partial<TextStyle>) {
    onChange({ ...style, ...p });
  }
</script>

<button
  class="ts-backdrop"
  type="button"
  aria-label="Close text style menu"
  onclick={onClose}
></button>

<div
  bind:this={dialogEl}
  class="ts-pop"
  role="dialog"
  aria-label="Text Style"
  tabindex="-1"
  style="left:{Math.max(8, safeX)}px; top:{Math.max(8, safeY)}px;"
  oncontextmenu={(e) => e.preventDefault()}
>
  <div class="ts-title">Text Style</div>

  <div class="ts-row">
    <!-- Custom Font Dropdown -->
    <div class="dd-wrap dd-flex">
      <button
        class="dd-trigger"
        type="button"
        aria-haspopup="listbox"
        aria-expanded={openMenu === "font"}
        onclick={() => (openMenu = openMenu === "font" ? null : "font")}
      >
        <span class="dd-val" style={currentFont.preview}>{currentFont.label}</span>
        <span class="dd-caret" aria-hidden="true">▾</span>
      </button>

      {#if openMenu === "font"}
        <div class="dd-menu" role="listbox">
          {#each fonts as f (f.id)}
            <button
              class="dd-item"
              class:selected={currentFont.id === f.id}
              type="button"
              role="option"
              aria-selected={currentFont.id === f.id}
              onclick={() => {
                patch({ font_family: f.id });
                openMenu = null;
              }}
            >
              <span style={f.preview}>{f.label}</span>
              {#if currentFont.id === f.id}
                <span class="dd-check">✓</span>
              {/if}
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <!-- Custom Size Dropdown -->
    <div class="dd-wrap dd-size">
      <button
        class="dd-trigger"
        type="button"
        aria-haspopup="listbox"
        aria-expanded={openMenu === "size"}
        onclick={() => (openMenu = openMenu === "size" ? null : "size")}
      >
        <span class="dd-val tabular-nums">{currentSize}px</span>
        <span class="dd-caret" aria-hidden="true">▾</span>
      </button>

      {#if openMenu === "size"}
        <div class="dd-menu dd-scroll" role="listbox">
          {#each sizes as sz (sz)}
            <button
              class="dd-item"
              class:selected={currentSize === sz}
              type="button"
              role="option"
              aria-selected={currentSize === sz}
              onclick={() => {
                patch({ font_size: sz });
                openMenu = null;
              }}
            >
              <span class="tabular-nums">{sz}px</span>
              {#if currentSize === sz}
                <span class="dd-check">✓</span>
              {/if}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <div class="ts-row ts-btns">
    <button
      class="ts-btn"
      class:active={style.bold ?? true}
      type="button"
      title="Bold"
      aria-label="Bold"
      aria-pressed={style.bold ?? true}
      onclick={() => patch({ bold: !(style.bold ?? true) })}
    >
      <strong>B</strong>
    </button>
    <button
      class="ts-btn"
      class:active={style.italic ?? false}
      type="button"
      title="Italic"
      aria-label="Italic"
      aria-pressed={style.italic ?? false}
      onclick={() => patch({ italic: !style.italic })}
    >
      <em>I</em>
    </button>
    <span class="ts-sep"></span>
    <button
      class="ts-btn"
      class:active={(style.align ?? "left") === "left"}
      type="button"
      title="Align Left"
      aria-label="Align Left"
      onclick={() => patch({ align: "left" })}
    >
      <Icon name="align_left" size={13} />
    </button>
    <button
      class="ts-btn"
      class:active={style.align === "center"}
      type="button"
      title="Align Center"
      aria-label="Align Center"
      onclick={() => patch({ align: "center" })}
    >
      <Icon name="align_center" size={13} />
    </button>
    <button
      class="ts-btn"
      class:active={style.align === "right"}
      type="button"
      title="Align Right"
      aria-label="Align Right"
      onclick={() => patch({ align: "right" })}
    >
      <Icon name="align_right" size={13} />
    </button>
  </div>

  <div class="ts-row ts-colors">
    {#each swatches as hex (hex)}
      <button
        class="swatch"
        class:selected={(style.color ?? "#18181B").toLowerCase() === hex.toLowerCase()}
        type="button"
        style="background:{hex};"
        aria-label="Color {hex}"
        onclick={() => patch({ color: hex })}
      ></button>
    {/each}
    <input
      class="color-input"
      type="color"
      aria-label="Custom color"
      value={style.color ?? "#18181B"}
      oninput={(e) => patch({ color: (e.currentTarget as HTMLInputElement).value })}
    />
  </div>

  <div class="ts-footer">
    <button class="ts-reset" type="button" onclick={() => onChange({})}>Reset</button>
    <button class="ts-done" type="button" onclick={onClose}>Done</button>
  </div>
</div>

<style>
  .ts-backdrop {
    position: fixed;
    inset: 0;
    z-index: 120;
    border: none;
    background: transparent;
    padding: 0;
  }

  .ts-pop {
    position: fixed;
    z-index: 130;
    width: 240px;
    padding: 10px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    box-shadow: var(--shadow-floating);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ts-title {
    font-size: 10.5px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
  }

  .ts-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .dd-wrap {
    position: relative;
  }

  .dd-flex {
    flex: 1;
    min-width: 0;
  }

  .dd-size {
    width: 74px;
    flex-shrink: 0;
  }

  .dd-trigger {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    width: 100%;
    height: 28px;
    padding: 0 8px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    font-size: 12px;
    color: var(--text-primary);
    cursor: pointer;
    text-align: left;
  }

  .dd-trigger:hover {
    background: var(--bg-surface-subtle);
  }

  .dd-val {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dd-caret {
    font-size: 10px;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .dd-menu {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    right: 0;
    z-index: 140;
    padding: 4px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    box-shadow: var(--shadow-floating);
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .dd-scroll {
    max-height: 170px;
    overflow-y: auto;
  }

  .dd-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    width: 100%;
    padding: 6px 8px;
    border: none;
    border-radius: var(--radius-xs);
    background: transparent;
    font-size: 12px;
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
    white-space: nowrap;
  }

  .dd-item:hover {
    background: var(--bg-surface-subtle);
  }

  .dd-item.selected {
    background: var(--status-info-bg);
    color: var(--status-info);
    font-weight: 600;
  }

  .dd-check {
    font-size: 11px;
    color: var(--pill-dim-icon);
  }

  .ts-btns {
    gap: 4px;
  }

  .ts-btn {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 26px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    font-size: 12px;
    color: var(--text-primary);
    cursor: pointer;
  }

  .ts-btn:hover {
    background: var(--bg-surface-subtle);
  }

  .ts-btn.active {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--text-inverse);
  }

  .ts-sep {
    width: 1px;
    height: 18px;
    background: var(--border-subtle);
  }

  .ts-colors {
    justify-content: space-between;
  }

  .swatch {
    width: 20px;
    height: 20px;
    border-radius: 9999px;
    border: 1px solid rgba(0, 0, 0, 0.14);
    cursor: pointer;
    padding: 0;
  }

  .swatch.selected {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .color-input {
    width: 24px;
    height: 22px;
    padding: 0;
    border: 1px solid var(--border-default);
    border-radius: var(--radius-xs);
    background: transparent;
    cursor: pointer;
  }

  .ts-footer {
    display: flex;
    justify-content: space-between;
    padding-top: 6px;
    border-top: 1px solid var(--border-subtle);
  }

  .ts-reset,
  .ts-done {
    height: 24px;
    padding: 0 10px;
    border-radius: var(--radius-xs);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
  }

  .ts-reset {
    border: 1px solid var(--border-default);
    background: var(--bg-surface);
    color: var(--text-secondary);
  }

  .ts-done {
    border: 1px solid var(--accent);
    background: var(--accent);
    color: var(--text-inverse);
  }
</style>
