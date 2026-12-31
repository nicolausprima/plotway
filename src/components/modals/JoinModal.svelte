<script lang="ts">
  import { onMount } from "svelte";
  import { createJoinDataset, formatIpcError } from "../../lib/ipc";
  import type { DatasetMeta, JoinKind, ProjectJoinDef } from "../../lib/types";

  interface Props {
    datasets: DatasetMeta[];
    onCreated: (meta: DatasetMeta, joinDef?: ProjectJoinDef) => void;
    onClose: () => void;
  }

  let { datasets, onCreated, onClose }: Props = $props();

  let leftId = $state("");
  let rightId = $state("");
  let leftKey = $state("");
  let rightKey = $state("");
  let kind = $state<JoinKind>("left");
  let name = $state("");
  let error = $state<string | null>(null);
  let busy = $state(false);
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

  $effect(() => {
    if (!leftId && datasets[0]) leftId = datasets[0].id;
    if (!rightId && datasets[1]) rightId = datasets[1].id;
    else if (!rightId && datasets[0]) rightId = datasets[0].id;
  });

  const leftDs = $derived(datasets.find((d) => d.id === leftId) ?? null);
  const rightDs = $derived(datasets.find((d) => d.id === rightId) ?? null);

  $effect(() => {
    if (leftKey && (!leftDs || !leftDs.fields.some((f) => f.name === leftKey))) {
      leftKey = "";
    }
    if (rightKey && (!rightDs || !rightDs.fields.some((f) => f.name === rightKey))) {
      rightKey = "";
    }
  });

  function handleLeftDatasetChange() {
    leftKey = "";
    error = null;
  }

  function handleRightDatasetChange() {
    rightKey = "";
    error = null;
  }

  async function submit() {
    error = null;
    if (!leftId || !rightId || !leftDs || !rightDs) {
      error = "Select datasets on both sides.";
      return;
    }
    if (!leftKey || !rightKey) {
      error = "Select key columns on both sides.";
      return;
    }
    if (!leftDs.fields.some((f) => f.name === leftKey)) {
      leftKey = "";
      error = "Selected left key column does not exist in the left dataset.";
      return;
    }
    if (!rightDs.fields.some((f) => f.name === rightKey)) {
      rightKey = "";
      error = "Selected right key column does not exist in the right dataset.";
      return;
    }
    busy = true;
    try {
      const meta = await createJoinDataset(leftId, rightId, leftKey, rightKey, kind, name);
      const joinDef: ProjectJoinDef = {
        id: meta.id,
        name: meta.name,
        left_id: leftId,
        right_id: rightId,
        left_key: leftKey,
        right_key: rightKey,
        kind,
      };
      onCreated(meta, joinDef);
      onClose();
    } catch (err) {
      error = formatIpcError(err).message;
    } finally {
      busy = false;
    }
  }
</script>

<div class="modal-backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div
    class="modal"
    role="dialog"
    aria-modal="true"
    aria-label="Join Dataset"
    tabindex="-1"
    bind:this={dialogEl}
  >
    <div class="modal-header">
      <h3>Join Datasets</h3>
      <button class="btn btn-ghost btn-icon" type="button" onclick={onClose} aria-label="Close">×</button>
    </div>

    <div class="modal-body">
      <div class="row-2">
        <label class="field-lbl">
          Left Dataset
          <select class="input" bind:value={leftId} onchange={handleLeftDatasetChange}>
            {#each datasets as ds (ds.id)}
              <option value={ds.id}>{ds.name}</option>
            {/each}
          </select>
        </label>
        <label class="field-lbl">
          Left Key
          <select class="input" bind:value={leftKey}>
            <option value="">Select column...</option>
            {#each leftDs?.fields ?? [] as f (f.name)}
              <option value={f.name}>{f.name}</option>
            {/each}
          </select>
        </label>
      </div>

      <div class="row-2">
        <label class="field-lbl">
          Right Dataset
          <select class="input" bind:value={rightId} onchange={handleRightDatasetChange}>
            {#each datasets as ds (ds.id)}
              <option value={ds.id}>{ds.name}</option>
            {/each}
          </select>
        </label>
        <label class="field-lbl">
          Right Key
          <select class="input" bind:value={rightKey}>
            <option value="">Select column...</option>
            {#each rightDs?.fields ?? [] as f (f.name)}
              <option value={f.name}>{f.name}</option>
            {/each}
          </select>
        </label>
      </div>

      <div class="row-2">
        <label class="field-lbl">
          Join Type
          <select class="input" bind:value={kind}>
            <option value="inner">Inner Join</option>
            <option value="left">Left Join</option>
            <option value="right">Right Join</option>
            <option value="full">Full Outer Join</option>
          </select>
        </label>
        <label class="field-lbl">
          Result Name (optional)
          <input class="input" type="text" bind:value={name} placeholder="Joined Dataset" />
        </label>
      </div>

      {#if error}
        <div class="err-box" role="alert">{error}</div>
      {/if}
    </div>

    <div class="modal-footer">
      <button class="btn" type="button" onclick={onClose}>Cancel</button>
      <button class="btn btn-primary" type="button" disabled={busy || datasets.length < 1} onclick={submit}>
        {busy ? "Joining..." : "Create Join"}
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
    width: 440px;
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

  .row-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .field-lbl {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
    color: var(--text-secondary);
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
