<script>
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import CaretDown from "phosphor-svelte/lib/CaretDown";
  import CaretRight from "phosphor-svelte/lib/CaretRight";
  import FilmStrip from "phosphor-svelte/lib/FilmStrip";
  import FolderOpen from "phosphor-svelte/lib/FolderOpen";
  import Image from "phosphor-svelte/lib/Image";
  import MusicNote from "phosphor-svelte/lib/MusicNote";
  import Queue from "phosphor-svelte/lib/Queue";
  import SlidersHorizontal from "phosphor-svelte/lib/SlidersHorizontal";
  import Terminal from "phosphor-svelte/lib/Terminal";
  import Checkbox from "$lib/Checkbox.svelte";
  import Popup from "$lib/Popup.svelte";
  import PresetComposer from "$lib/PresetComposer.svelte";
  import { presetsStore } from "$lib/stores/presets.svelte.js";
  import { queueStore } from "$lib/stores/queue.svelte.js";
  import { scopeLabel, tr } from "$lib/stores/settings.svelte.js";

  let {
    open = false,
    selectedFiles = [],
    thumbMap = {},
    defaultOutputDir = "",
    onclose = () => {},
    onqueued = () => {},
  } = $props();

  const KIND_META = {
    video: { label: "Video", icon: FilmStrip, defaultExt: ".mp4", scopeOrder: ["Video", "Audio", "Image"] },
    audio: { label: "Audio", icon: MusicNote, defaultExt: ".mp3", scopeOrder: ["Audio", "Video", "Image"] },
    image: { label: "Image", icon: Image, defaultExt: ".webp", scopeOrder: ["Image", "Video", "Audio"] },
  };

  let groupConfigs = $state({});
  let collapsedPresetScopes = $state({});
  let outputMode = $state("same");
  let customOutputDir = $state("");
  let overrideExisting = $state(false);

  const mediaGroups = $derived.by(() => {
    const grouped = { video: [], audio: [], image: [] };
    for (const file of selectedFiles) {
      if (grouped[file.type]) {
        grouped[file.type].push(file);
      }
    }
    return ["video", "audio", "image"]
      .filter((kind) => grouped[kind].length > 0)
      .map((kind) => ({
        kind,
        ...KIND_META[kind],
        files: grouped[kind],
      }));
  });

  function defaultPresetFor(kind) {
    const order = KIND_META[kind]?.scopeOrder ?? ["Video", "Audio", "Image"];
    for (const scope of order) {
      const match = presetsStore.items.find((p) => p.scope === scope);
      if (match) return match.id;
    }
    return presetsStore.items[0]?.id ?? "";
  }

  $effect(() => {
    if (!open) return;
    const next = {};
    for (const group of mediaGroups) {
      next[group.kind] = {
        mode: "preset",
        presetId: defaultPresetFor(group.kind),
        customName: "",
        customExt: group.defaultExt,
        customArgs: "",
        saveAsPreset: false,
      };
    }
    groupConfigs = next;
    collapsedPresetScopes = {};
    outputMode = "same";
    customOutputDir = defaultOutputDir;
    overrideExisting = false;
  });

  function togglePresetScope(kind, scope) {
    const key = `${kind}:${scope}`;
    collapsedPresetScopes = {
      ...collapsedPresetScopes,
      [key]: !collapsedPresetScopes[key],
    };
  }

  function groupedPresetsFor(kind) {
    const order = KIND_META[kind]?.scopeOrder ?? ["Video", "Audio", "Image"];
    return order
      .map((scope) => ({
        scope,
        items: presetsStore.items.filter((p) => p.scope === scope),
      }))
      .filter((bucket) => bucket.items.length > 0);
  }

  const WINDOWS_RESERVED = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i;

  function validateOutputDir(rawPath) {
    const trimmed = String(rawPath ?? "").trim();
    if (!trimmed) {
      return "Output folder path cannot be empty.";
    }
    if (trimmed.includes("\0")) {
      return "Path contains invalid null character.";
    }
    // Strip optional Windows drive prefix (e.g. C:\ or C:/) before checking segments
    const withoutDrive = trimmed.replace(/^[A-Za-z]:[\\/]?/, "");
    const segments = withoutDrive.split(/[\\/]+/).filter(Boolean);
    for (const seg of segments) {
      if (seg === "." || seg === "..") continue;
      if (/[<>:"|?*]/.test(seg)) {
        return 'Folder name cannot contain < > : " | ? * characters.';
      }
      if (/[ .]$/.test(seg) || WINDOWS_RESERVED.test(seg)) {
        return `"${seg}" is not a valid folder name.`;
      }
    }
    return "";
  }

  const outputDirError = $derived(
    outputMode === "custom" ? validateOutputDir(customOutputDir) : ""
  );

  const canSubmit = $derived.by(() => {
    if (selectedFiles.length === 0) return false;
    if (outputMode === "custom" && outputDirError) return false;
    for (const group of mediaGroups) {
      const cfg = groupConfigs[group.kind];
      if (!cfg) continue;
      if (cfg.mode === "preset" && !cfg.presetId) return false;
      if (cfg.mode === "custom") {
        if (!cfg.customArgs.trim()) return false;
        if (cfg.saveAsPreset && !cfg.customName.trim()) return false;
      }
    }
    return true;
  });

  async function pickOutputFolder() {
    try {
      const picked = await openDialog({
        directory: true,
        multiple: false,
        defaultPath: customOutputDir || defaultOutputDir || undefined,
      });
      if (typeof picked === "string" && picked) {
        customOutputDir = picked;
      }
    } catch {
      // ignore in browser preview
    }
  }

  function saveCustomPresetsIfRequested() {
    for (const group of mediaGroups) {
      const cfg = groupConfigs[group.kind];
      if (
        cfg?.mode === "custom" &&
        cfg.saveAsPreset &&
        cfg.customName.trim() &&
        cfg.customArgs.trim()
      ) {
        presetsStore.addPreset({
          name: cfg.customName,
          ext: cfg.customExt || group.defaultExt,
          args: cfg.customArgs,
        });
      }
    }
  }

  function parentDirOf(filePath) {
    const idx = Math.max(filePath.lastIndexOf("/"), filePath.lastIndexOf("\\"));
    return idx > 0 ? filePath.slice(0, idx) : defaultOutputDir;
  }

  function handleSubmit(close) {
    if (!canSubmit) return;
    saveCustomPresetsIfRequested();

    const jobsToAdd = [];
    for (const group of mediaGroups) {
      const cfg = groupConfigs[group.kind];
      if (!cfg) continue;

      let presetName = "Custom";
      let ext = group.defaultExt;
      let args = "";

      if (cfg.mode === "preset") {
        const preset = presetsStore.items.find((p) => p.id === cfg.presetId);
        if (!preset) continue;
        presetName = preset.name;
        ext = preset.ext;
        args = preset.args;
      } else {
        presetName = cfg.customName.trim() || "Custom";
        ext = cfg.customExt.trim() || group.defaultExt;
        args = cfg.customArgs.trim();
      }

      for (const file of group.files) {
        jobsToAdd.push({
          fileName: file.name,
          inputPath: file.path,
          outputDir: outputMode === "custom" ? customOutputDir.trim() : parentDirOf(file.path),
          ext,
          args,
          presetName,
          overrideExisting: outputMode === "same" && overrideExisting,
        });
      }
    }

    if (jobsToAdd.length > 0) {
      queueStore.enqueue(jobsToAdd);
      onqueued();
    }
    close();
  }
</script>

<Popup {open} title={tr("Batch Setup — Next Step", "Thiết lập hàng loạt — Tiếp tục")} width="840px" height="80vh" {onclose}>
  {#snippet children({ close })}
    <div class="groups-wrap">
      {#each mediaGroups as group}
        {@const Icon = group.icon}
        {@const cfg = groupConfigs[group.kind]}
        {#if cfg}
          {@const presetBuckets = groupedPresetsFor(group.kind)}
          <section class="group-card">
            <div class="group-head">
              <div class="group-title">
                <Icon size={14} />
                <span>{scopeLabel(group.label)}</span>
                <span class="group-count mono">{group.files.length}</span>
              </div>
              <div class="config-head">
                <div class="mode-tabs">
                  <button
                    type="button"
                    class="mode-tab"
                    class:active={cfg.mode === "preset"}
                    onclick={() => (cfg.mode = "preset")}
                  >
                    <SlidersHorizontal size={12} />
                    <span>Preset</span>
                  </button>
                  <button
                    type="button"
                    class="mode-tab"
                    class:active={cfg.mode === "custom"}
                    onclick={() => (cfg.mode = "custom")}
                  >
                    <Terminal size={12} />
                    <span>{tr("Custom", "Tùy chỉnh")}</span>
                  </button>
                </div>
              </div>
            </div>

            <div class="group-cols">
              <div class="media-col">
                <div class="media-list">
                  {#each group.files as file}
                    <div class="media-item" title={file.name}>
                      <div class="media-thumb">
                        {#if thumbMap[file.id]}
                          <img src={thumbMap[file.id]} alt={file.name} />
                        {:else}
                          <Icon size={13} />
                        {/if}
                      </div>
                      <span class="media-name">{file.name}</span>
                    </div>
                  {/each}
                </div>
              </div>

              <div class="config-col">
                {#if cfg.mode === "preset"}
                  <div class="preset-list">
                    {#if presetBuckets.length === 0}
                      <div class="empty-presets">
                        No matching presets for {group.label}. Switch to Custom tab to define one.
                      </div>
                    {:else}
                      {#each presetBuckets as bucket}
                        {@const scopeKey = `${group.kind}:${bucket.scope}`}
                        {@const isScopeCollapsed = Boolean(collapsedPresetScopes[scopeKey])}
                        <button
                          type="button"
                          class="preset-group-label"
                          onclick={() => togglePresetScope(group.kind, bucket.scope)}
                        >
                          <span class="preset-group-left">
                            {#if isScopeCollapsed}
                              <CaretRight size={10} weight="bold" />
                            {:else}
                              <CaretDown size={10} weight="bold" />
                            {/if}
                            <span>{scopeLabel(bucket.scope)}</span>
                          </span>
                          <span class="preset-group-count mono">{bucket.items.length}</span>
                        </button>
                        {#if !isScopeCollapsed}
                          {#each bucket.items as preset}
                            <button
                              type="button"
                              class="preset-item"
                              class:selected={cfg.presetId === preset.id}
                              onclick={() => (cfg.presetId = preset.id)}
                            >
                              <div class="preset-item-top">
                                <span class="preset-item-name">{preset.name}</span>
                                <span class="preset-item-meta mono">{preset.ext}</span>
                              </div>
                              <div class="preset-item-args mono">{preset.args}</div>
                            </button>
                          {/each}
                        {/if}
                      {/each}
                    {/if}
                  </div>
                {:else}
                  <PresetComposer
                    inline={true}
                    bind:name={cfg.customName}
                    bind:ext={cfg.customExt}
                    bind:args={cfg.customArgs}
                    bind:saveAsPreset={cfg.saveAsPreset}
                  />
                {/if}
              </div>
            </div>
          </section>
        {/if}
      {/each}
    </div>

    <div class="output-section">
      <div class="output-row">
        <span class="output-label">{tr("Output", "Đầu ra")}</span>
        <div class="seg-group">
          <button
            type="button"
            class="seg-btn"
            class:active={outputMode === "same"}
            onclick={() => (outputMode = "same")}
          >
            {tr("Same folder", "Cùng thư mục")}
          </button>
          <button
            type="button"
            class="seg-btn"
            class:active={outputMode === "custom"}
            onclick={() => (outputMode = "custom")}
          >
            {tr("Custom folder", "Thư mục khác")}
          </button>
        </div>

        {#if outputMode === "same"}
          <div class="override-wrap">
            <Checkbox bind:checked={overrideExisting} label={tr("Override old file", "Ghi đè file cũ")} />
          </div>
        {/if}
      </div>

      {#if outputMode === "custom"}
        <div class="custom-dir-row">
          <input
            class="field-input mono custom-dir-input"
            class:input-invalid={Boolean(outputDirError)}
            readonly
            placeholder={tr("Click Browse to choose output folder", "Bấm Chọn để chọn thư mục đầu ra")}
            title={customOutputDir || tr("Click to choose output folder", "Bấm để chọn thư mục đầu ra")}
            onclick={pickOutputFolder}
            value={customOutputDir}
          />
          <button type="button" class="btn browse-btn" onclick={pickOutputFolder}>
            <FolderOpen size={13} />
            <span>{tr("Browse", "Chọn")}</span>
          </button>
        </div>
        {#if outputDirError}
          <div class="dir-error">{outputDirError}</div>
        {/if}
      {/if}
    </div>

    <div class="popup-footer">
      <div class="footer-status mono">
        {selectedFiles.length} {tr(selectedFiles.length > 1 ? "files ready" : "file ready", "file sẵn sàng")}
      </div>
      <div class="footer-actions">
        <button type="button" class="btn" onclick={close}>{tr("Cancel", "Hủy")}</button>
        <button
          type="button"
          class="btn primary"
          disabled={!canSubmit}
          onclick={() => handleSubmit(close)}
        >
          <Queue size={14} />
          <span>{tr("Add to Queue", "Thêm vào hàng đợi")}</span>
        </button>
      </div>
    </div>
  {/snippet}
</Popup>

<style>
  .groups-wrap {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }

  .group-card {
    flex: 1;
    min-height: 150px;
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    display: flex;
    flex-direction: column;
  }

  .group-card:last-child {
    border-bottom: 0;
  }

  .group-head {
    height: 34px;
    display: grid;
    grid-template-columns: 240px 1fr;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
  }

  .group-title {
    padding: 0 12px;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
    border-right: 1px solid var(--border);
  }

  .group-count {
    padding: 1px 6px;
    font-size: 11px;
    font-weight: 500;
    color: var(--text-secondary);
    background: var(--bg-panel);
    border: 1px solid var(--border);
  }

  .config-head {
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: flex-start;
  }

  .mode-tabs {
    height: 100%;
    display: flex;
  }

  .mode-tab {
    height: 100%;
    padding: 0 14px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 500;
    color: var(--text-muted);
    border-right: 1px solid var(--border);
    border-bottom: 2px solid transparent;
    transition: background-color 300ms ease-out, color 300ms ease-out;
  }

  .mode-tab:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
    transition-duration: 0s;
  }

  .mode-tab.active {
    background: var(--bg-panel);
    color: var(--text-primary);
    border-bottom-color: var(--accent);
  }

  .group-cols {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 240px 1fr;
  }

  .media-col {
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--border);
    background: var(--bg-panel);
    min-width: 0;
    min-height: 0;
  }

  .media-list,
  .preset-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }

  .empty-presets {
    padding: 20px 14px;
    font-size: 12px;
    color: var(--text-muted);
  }

  .media-item {
    height: 36px;
    padding: 0 10px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    border-bottom: 1px solid var(--border);
  }

  .media-thumb {
    width: 24px;
    height: 24px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    color: var(--text-muted);
    overflow: hidden;
  }

  .media-thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .media-name {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .config-col {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
  }

  .preset-group-label {
    padding: 5px 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-muted);
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
    transition: background-color 300ms ease-out, color 300ms ease-out;
  }

  .preset-group-label:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
    transition-duration: 0s;
  }

  .preset-group-left {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .preset-group-count {
    font-size: 10px;
    color: var(--text-muted);
  }

  .preset-item {
    padding: 9px 12px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    text-align: left;
    border-bottom: 1px solid var(--border);
    border-left: 2px solid transparent;
    flex-shrink: 0;
    transition: background-color 300ms ease-out, color 300ms ease-out;
  }

  .preset-item:hover {
    background: var(--bg-hover);
    transition-duration: 0s;
  }

  .preset-item.selected {
    background: var(--bg-active);
    border-left-color: var(--accent);
  }

  .preset-item-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .preset-item-name {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .preset-item-meta {
    font-size: 11px;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .preset-item-args {
    font-size: 11px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .output-section {
    padding: 10px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    border-top: 1px solid var(--border);
    background: var(--bg-surface);
  }

  .output-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .output-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
  }

  .override-wrap {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
  }

  .seg-group {
    display: inline-flex;
    border: 1px solid var(--border);
    background: var(--bg-panel);
  }

  .seg-btn {
    height: 26px;
    padding: 0 10px;
    font-size: 11px;
    color: var(--text-muted);
    border-right: 1px solid var(--border);
    transition: background-color 300ms ease-out, color 300ms ease-out;
  }

  .seg-btn:last-child {
    border-right: 0;
  }

  .seg-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
    transition-duration: 0s;
  }

  .seg-btn.active {
    background: var(--bg-active);
    color: var(--text-primary);
  }

  .custom-dir-row {
    display: flex;
    gap: 0;
  }

  .custom-dir-input {
    flex: 1;
    min-width: 0;
    cursor: pointer;
    color: var(--text-secondary);
  }

  .custom-dir-input.input-invalid {
    border-color: var(--danger);
  }

  .dir-error {
    font-size: 11px;
    color: var(--danger);
  }

  .browse-btn {
    height: auto;
    border: 1px solid var(--border);
    border-left: 0;
    background: var(--bg-panel);
  }

  .popup-footer {
    height: 40px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-top: 1px solid var(--border);
    background: var(--bg-panel);
  }

  .footer-status {
    padding: 0 14px;
    font-size: 11px;
    color: var(--text-muted);
  }

  .footer-actions {
    height: 100%;
    display: flex;
  }

  .popup-footer .btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
</style>
