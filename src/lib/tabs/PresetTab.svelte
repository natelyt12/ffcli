<script>
  import CaretDown from "phosphor-svelte/lib/CaretDown";
  import CaretRight from "phosphor-svelte/lib/CaretRight";
  import Check from "phosphor-svelte/lib/Check";
  import Copy from "phosphor-svelte/lib/Copy";
  import FloppyDisk from "phosphor-svelte/lib/FloppyDisk";
  import Plus from "phosphor-svelte/lib/Plus";
  import SlidersHorizontal from "phosphor-svelte/lib/SlidersHorizontal";
  import Popup from "$lib/Popup.svelte";
  import PresetComposer from "$lib/PresetComposer.svelte";
  import { presetsStore } from "$lib/stores/presets.svelte.js";
  import { scopeLabel, tr } from "$lib/stores/settings.svelte.js";

  let selectedPresetId = $state(presetsStore.items[0]?.id ?? "");
  let newPresetOpen = $state(false);
  let collapsedScopes = $state({});

  const scopeOrder = ["Video", "Audio", "Image"];

  const presetBuckets = $derived(
    scopeOrder
      .map((scope) => ({
        scope,
        items: presetsStore.items.filter((p) => p.scope === scope),
      }))
      .filter((bucket) => bucket.items.length > 0)
  );

  function toggleScope(scope) {
    collapsedScopes = { ...collapsedScopes, [scope]: !collapsedScopes[scope] };
  }

  const selectedPreset = $derived(
    presetsStore.items.find((p) => p.id === selectedPresetId) ?? presetsStore.items[0]
  );

  let draftName = $state("");
  let draftExt = $state(".mp4");
  let draftArgs = $state("");
  let justSaved = $state(false);

  $effect(() => {
    if (!selectedPreset) return;
    draftName = selectedPreset.name;
    draftExt = selectedPreset.ext;
    draftArgs = selectedPreset.args;
    justSaved = false;
  });

  const isDirty = $derived(
    Boolean(
      selectedPreset &&
        (draftName !== selectedPreset.name ||
          draftExt !== selectedPreset.ext ||
          draftArgs !== selectedPreset.args)
    )
  );

  const canSave = $derived(
    Boolean(
      selectedPreset &&
        isDirty &&
        draftName.trim() &&
        draftArgs.trim()
    )
  );

  function handleSaveChanges() {
    if (!canSave || !selectedPreset) return;
    presetsStore.updatePreset(selectedPreset.id, {
      name: draftName,
      ext: draftExt,
      args: draftArgs,
    });
    justSaved = true;
    setTimeout(() => (justSaved = false), 1500);
  }

  function handleDuplicate() {
    if (!selectedPreset) return;
    const copy = presetsStore.duplicatePreset(selectedPreset.id);
    if (copy) {
      selectedPresetId = copy.id;
      collapsedScopes = { ...collapsedScopes, [copy.scope]: false };
    }
  }

  function handlePresetCreated(item, close) {
    const created = presetsStore.addPreset(item);
    selectedPresetId = created.id;
    collapsedScopes = { ...collapsedScopes, [created.scope]: false };
    close();
  }
</script>

<header class="topbar">
  <div class="topbar-title">
    <SlidersHorizontal size={15} />
    <span>Presets</span>
  </div>
  <div class="topbar-actions">
    <button class="btn primary" onclick={() => (newPresetOpen = true)}>
      <Plus size={14} weight="bold" />
      <span>{tr("New Preset", "Tạo Preset")}</span>
    </button>
  </div>
</header>

<div class="split-body">
  <div class="list-pane">
    {#each presetBuckets as bucket}
      {@const isCollapsed = Boolean(collapsedScopes[bucket.scope])}
      <button
        type="button"
        class="group-toggle"
        onclick={() => toggleScope(bucket.scope)}
      >
        <span class="group-toggle-left">
          {#if isCollapsed}
            <CaretRight size={11} weight="bold" />
          {:else}
            <CaretDown size={11} weight="bold" />
          {/if}
          <span>{scopeLabel(bucket.scope)}</span>
        </span>
        <span class="group-count mono">{bucket.items.length}</span>
      </button>
      {#if !isCollapsed}
        {#each bucket.items as preset}
          <button
            class="preset-row"
            class:selected={selectedPresetId === preset.id}
            onclick={() => (selectedPresetId = preset.id)}
          >
            <span class="preset-name">{preset.name}</span>
            <span class="preset-meta mono">{preset.ext}</span>
          </button>
        {/each}
      {/if}
    {/each}
  </div>

  <div class="editor-pane">
    <div class="editor-header">
      <SlidersHorizontal size={13} />
      <span>{tr("PRESET DEFINITION", "CHI TIẾT PRESET")}</span>
    </div>
    {#if selectedPreset}
      <div class="form-grid">
        <label class="field">
          <span class="field-label">{tr("Name", "Tên")}</span>
          <input class="field-input" bind:value={draftName} />
        </label>
        <label class="field">
          <span class="field-label">{tr("Output Extension", "Đuôi file xuất")}</span>
          <input class="field-input mono" bind:value={draftExt} />
        </label>
        <label class="field">
          <span class="field-label">{tr("FFmpeg Arguments", "Tham số FFmpeg")}</span>
          <textarea class="field-textarea mono" rows="4" bind:value={draftArgs}></textarea>
        </label>
        <div class="editor-actions">
          <button
            type="button"
            class="btn primary"
            disabled={!canSave}
            onclick={handleSaveChanges}
          >
            {#if justSaved}
              <Check size={14} />
              <span>{tr("Saved", "Đã lưu")}</span>
            {:else}
              <FloppyDisk size={14} />
              <span>{tr("Save Changes", "Lưu thay đổi")}</span>
            {/if}
          </button>
          <button type="button" class="btn" onclick={handleDuplicate}>
            <Copy size={14} />
            <span>{tr("Duplicate", "Nhân bản")}</span>
          </button>
        </div>
      </div>
    {/if}
  </div>
</div>

<Popup
  open={newPresetOpen}
  title={tr("New Preset", "Tạo Preset mới")}
  width="520px"
  onclose={() => (newPresetOpen = false)}
>
  {#snippet children({ close })}
    <PresetComposer
      oncreate={(item) => handlePresetCreated(item, close)}
      oncancel={close}
    />
  {/snippet}
</Popup>

<style>
  .split-body {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .list-pane {
    width: 280px;
    flex-shrink: 0;
    border-right: 1px solid var(--border);
    background: var(--bg-panel);
    display: flex;
    flex-direction: column;
    overflow-y: auto;
  }

  .group-toggle {
    height: 28px;
    padding: 0 12px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-muted);
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
    transition: background-color 500ms ease-out, color 500ms ease-out;
  }

  .group-toggle:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
    transition-duration: 0s;
  }

  .group-toggle-left {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .group-count {
    font-size: 10px;
    color: var(--text-muted);
  }

  .preset-row {
    padding: 10px 14px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    border-bottom: 1px solid var(--border);
    border-left: 2px solid transparent;
    text-align: left;
    transition: background-color 500ms ease-out, color 500ms ease-out;
  }

  .preset-row:hover {
    background: var(--bg-hover);
    transition-duration: 0s;
  }

  .preset-row.selected {
    background: var(--bg-active);
    border-left-color: var(--accent);
  }

  .preset-name {
    font-weight: 500;
  }

  .preset-meta {
    font-size: 11px;
    color: var(--text-muted);
  }

  .editor-pane {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .editor-header {
    height: 30px;
    padding: 0 14px;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
  }

  .form-grid {
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .field-label {
    font-size: 11px;
    color: var(--text-secondary);
  }

  .editor-actions {
    display: flex;
    justify-content: flex-start;
    gap: 8px;
    padding-top: 2px;
  }

  .editor-actions .btn {
    height: 32px;
    border: 1px solid var(--border);
  }

  .editor-actions .btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
</style>
