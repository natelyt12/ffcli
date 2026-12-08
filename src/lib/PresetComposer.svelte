<script>
  import Check from "phosphor-svelte/lib/Check";
  import Copy from "phosphor-svelte/lib/Copy";
  import SlidersHorizontal from "phosphor-svelte/lib/SlidersHorizontal";
  import Sparkle from "phosphor-svelte/lib/Sparkle";
  import Checkbox from "$lib/Checkbox.svelte";
  import { buildPresetPrompt, parsePresetJson } from "$lib/stores/presets.svelte.js";
  import { tr } from "$lib/stores/settings.svelte.js";

  let {
    inline = false,
    name = $bindable(""),
    ext = $bindable(".mp4"),
    args = $bindable(""),
    saveAsPreset = $bindable(false),
    oncreate = () => {},
    oncancel = () => {},
  } = $props();

  let activeTab = $state("manual");
  let aiGoal = $state("");
  let aiResponse = $state("");
  let aiError = $state("");
  let copiedPrompt = $state(false);

  const generatedPrompt = $derived(buildPresetPrompt(aiGoal));

  async function copyAiPrompt() {
    try {
      await navigator.clipboard.writeText(generatedPrompt);
      copiedPrompt = true;
      setTimeout(() => (copiedPrompt = false), 1500);
    } catch {
      copiedPrompt = false;
    }
  }

  function handleManualCreate() {
    if (!name.trim() || !args.trim()) return;
    oncreate({
      name: name.trim(),
      ext: ext || ".mp4",
      args: args.trim(),
    });
  }

  function handleAiAction() {
    aiError = "";
    const result = parsePresetJson(aiResponse);
    if (!result.ok) {
      aiError = result.error;
      return;
    }
    if (inline) {
      name = result.data.name;
      ext = result.data.ext;
      args = result.data.args;
      activeTab = "manual";
    } else {
      oncreate(result.data);
    }
  }
</script>

<div class="composer" class:inline>
  <div class="composer-tabs">
    <button
      type="button"
      class="composer-tab"
      class:active={activeTab === "manual"}
      onclick={() => (activeTab = "manual")}
    >
      <SlidersHorizontal size={13} />
      <span>{tr("Manual", "Thủ công")}</span>
    </button>
    <button
      type="button"
      class="composer-tab"
      class:active={activeTab === "prompt"}
      onclick={() => (activeTab = "prompt")}
    >
      <Sparkle size={13} />
      <span>Prompt</span>
    </button>
  </div>

  {#if activeTab === "manual"}
    <div class="form-grid" class:compact={inline}>
      {#if !inline || saveAsPreset}
        <label class="field">
          <span class="field-label">{tr("Preset Name", "Tên Preset")}</span>
          <input
            class="field-input"
            placeholder="e.g. YouTube 1080p60"
            bind:value={name}
          />
        </label>
      {/if}

      <label class="field">
        <span class="field-label">{tr("Output Extension", "Đuôi file xuất")}</span>
        <input class="field-input mono" placeholder=".mp4" bind:value={ext} />
      </label>

      <label class="field">
        <span class="field-label">{tr("FFmpeg Arguments", "Tham số FFmpeg")}</span>
        <textarea
          class="field-textarea mono"
          rows={inline ? 3 : 4}
          placeholder="-c:v libx264 -crf 18 -c:a aac"
          bind:value={args}
        ></textarea>
      </label>

      {#if inline}
        <Checkbox bind:checked={saveAsPreset} label={tr("Save as reusable preset", "Lưu làm preset dùng lại")} />
      {/if}
    </div>

    {#if !inline}
      <div class="composer-footer">
        <button type="button" class="btn" onclick={oncancel}>{tr("Cancel", "Hủy")}</button>
        <button
          type="button"
          class="btn primary"
          disabled={!name.trim() || !args.trim()}
          onclick={handleManualCreate}
        >
          {tr("Create Preset", "Tạo Preset")}
        </button>
      </div>
    {/if}
  {:else}
    <div class="form-grid" class:compact={inline}>
      <label class="field">
        <div class="field-head">
          <span class="field-label">{tr("1. Describe what you want", "1. Mô tả điều bạn muốn")}</span>
          <button class="copy-prompt-btn" type="button" onclick={copyAiPrompt}>
            {#if copiedPrompt}
              <Check size={12} class="icon-ok" />
              <span>{tr("Copied Prompt", "Đã chép Prompt")}</span>
            {:else}
              <Copy size={12} />
              <span>{tr("Copy Prompt", "Chép Prompt")}</span>
            {/if}
          </button>
        </div>
        <textarea
          class="field-textarea"
          rows={inline ? 2 : 3}
          placeholder="e.g. Compress 4K screen recording to 1080p MP4 with small file size and clear text"
          bind:value={aiGoal}
        ></textarea>
      </label>

      <label class="field">
        <span class="field-label">{tr("2. Paste AI JSON output", "2. Dán JSON kết quả từ AI")}</span>
        <textarea
          class="field-textarea mono"
          rows={inline ? 4 : 5}
          placeholder={'{"name": "...", "ext": ".mp4", "args": "..."}'}
          bind:value={aiResponse}
        ></textarea>
      </label>

      {#if aiError}
        <div class="form-error">{aiError}</div>
      {/if}

      {#if inline}
        <div class="inline-ai-actions">
          <button type="button" class="btn primary inline-parse-btn" onclick={handleAiAction}>
            {tr("Parse & Fill Manual", "Bóc tách & Điền")}
          </button>
        </div>
      {/if}
    </div>

    {#if !inline}
      <div class="composer-footer">
        <button type="button" class="btn" onclick={oncancel}>{tr("Cancel", "Hủy")}</button>
        <button type="button" class="btn primary" onclick={handleAiAction}>
          {tr("Create from JSON", "Tạo từ JSON")}
        </button>
      </div>
    {/if}
  {/if}
</div>

<style>
  .composer-tabs {
    height: 36px;
    display: grid;
    grid-template-columns: 1fr 1fr;
    border-bottom: 1px solid var(--border);
    background: var(--bg-surface);
  }

  .composer-tab {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-muted);
    border-right: 1px solid var(--border);
    border-bottom: 2px solid transparent;
    transition: background-color 500ms ease-out, color 500ms ease-out;
  }

  .composer-tab:last-child {
    border-right: 0;
  }

  .composer-tab:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
    transition-duration: 0s;
  }

  .composer-tab.active {
    background: var(--bg-panel);
    color: var(--text-primary);
    border-bottom-color: var(--accent);
  }

  .form-grid {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .form-grid.compact {
    padding: 12px;
    gap: 10px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .field-label {
    font-size: 11px;
    font-weight: 500;
    color: var(--text-muted);
  }

  .copy-prompt-btn {
    height: 24px;
    padding: 0 8px;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--text-secondary);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    transition: background-color 500ms ease-out, color 500ms ease-out;
  }

  .copy-prompt-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
    border-color: var(--border-strong);
    transition-duration: 0s;
  }

  :global(.icon-ok) {
    color: var(--success);
  }

  .form-error {
    padding: 8px 10px;
    font-size: 12px;
    color: var(--danger);
    background: rgba(239, 68, 68, 0.08);
    border: 1px solid rgba(239, 68, 68, 0.35);
  }

  .inline-ai-actions {
    display: flex;
    justify-content: flex-end;
  }

  .inline-parse-btn {
    height: 30px;
    border: 1px solid var(--border);
  }

  .composer-footer {
    height: 40px;
    display: flex;
    justify-content: flex-end;
    border-top: 1px solid var(--border);
    background: var(--bg-surface);
  }

  .composer-footer .btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
</style>
