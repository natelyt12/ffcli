<script>
  import ArrowCounterClockwise from "phosphor-svelte/lib/ArrowCounterClockwise";
  import Check from "phosphor-svelte/lib/Check";
  import Copy from "phosphor-svelte/lib/Copy";
  import Cpu from "phosphor-svelte/lib/Cpu";
  import DownloadSimple from "phosphor-svelte/lib/DownloadSimple";
  import GearSix from "phosphor-svelte/lib/GearSix";
  import MagnifyingGlassPlus from "phosphor-svelte/lib/MagnifyingGlassPlus";
  import Minus from "phosphor-svelte/lib/Minus";
  import Plus from "phosphor-svelte/lib/Plus";
  import SlidersHorizontal from "phosphor-svelte/lib/SlidersHorizontal";
  import UploadSimple from "phosphor-svelte/lib/UploadSimple";
  import Checkbox from "$lib/Checkbox.svelte";
  import Popup from "$lib/Popup.svelte";
  import { presetsStore } from "$lib/stores/presets.svelte.js";
  import { queueStore } from "$lib/stores/queue.svelte.js";
  import { settingsStore, tr } from "$lib/stores/settings.svelte.js";
  import { updaterStore } from "$lib/stores/updater.svelte.js";

  let jsonPopupMode = $state(null);
  let importText = $state("");
  let importError = $state("");
  let importSuccess = $state("");
  let exportedJson = $state("");
  let copiedExport = $state(false);
  let fileInputEl = $state(null);

  function changeWorkers(next) {
    settingsStore.setWorkers(next);
    if (queueStore.isRunning) {
      queueStore.pump();
    }
  }

  function openImportPopup() {
    importText = "";
    importError = "";
    jsonPopupMode = "import";
  }

  function openExportPopup() {
    exportedJson = presetsStore.exportJson();
    copiedExport = false;
    jsonPopupMode = "export";
  }

  function handleImport(close) {
    importError = "";
    const res = presetsStore.importJson(importText);
    if (!res.ok) {
      importError = res.error;
      return;
    }
    importSuccess = `Imported ${res.count} preset${res.count > 1 ? "s" : ""}`;
    setTimeout(() => (importSuccess = ""), 2500);
    close();
  }

  function handleFilePicked(event) {
    const file = event.currentTarget?.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      importText = String(reader.result ?? "");
      importError = "";
    };
    reader.readAsText(file);
    event.currentTarget.value = "";
  }

  async function copyExportJson() {
    try {
      await navigator.clipboard.writeText(exportedJson);
      copiedExport = true;
      setTimeout(() => (copiedExport = false), 1500);
    } catch {
      copiedExport = false;
    }
  }

  function downloadExportJson() {
    const blob = new Blob([exportedJson], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "ffcli-presets.json";
    a.click();
    URL.revokeObjectURL(url);
  }
</script>

<header class="topbar">
  <div class="topbar-title">
    <GearSix size={15} />
    <span>{tr("Settings", "Cài đặt")}</span>
  </div>
</header>

<div class="settings-pane">
  <div class="settings-section">
    <div class="section-title">
      <MagnifyingGlassPlus size={13} />
      <span>{tr("APPEARANCE", "GIAO DIỆN")}</span>
    </div>
    <div class="setting-row">
      <div class="setting-info">
        <span class="setting-name">{tr("Theme", "Chủ đề")}</span>
        <span class="setting-desc">{tr("Switch between Dark and Light mode", "Chuyển đổi giữa giao diện Tối và Sáng")}</span>
      </div>
      <div class="control-group">
        <div class="seg-group">
          <button
            type="button"
            class="seg-btn"
            class:active={settingsStore.theme === "dark"}
            onclick={() => settingsStore.setTheme("dark")}
          >
            {tr("Dark", "Tối")}
          </button>
          <button
            type="button"
            class="seg-btn"
            class:active={settingsStore.theme === "light"}
            onclick={() => settingsStore.setTheme("light")}
          >
            {tr("Light", "Sáng")}
          </button>
        </div>
      </div>
    </div>
    <div class="setting-row">
      <div class="setting-info">
        <span class="setting-name">{tr("Language", "Ngôn ngữ")}</span>
        <span class="setting-desc">{tr("Interface display language", "Ngôn ngữ hiển thị của ứng dụng")}</span>
      </div>
      <div class="control-group">
        <div class="seg-group">
          <button
            type="button"
            class="seg-btn"
            class:active={settingsStore.lang === "en"}
            onclick={() => settingsStore.setLang("en")}
          >
            English
          </button>
          <button
            type="button"
            class="seg-btn"
            class:active={settingsStore.lang === "vi"}
            onclick={() => settingsStore.setLang("vi")}
          >
            Tiếng Việt
          </button>
        </div>
      </div>
    </div>
    <div class="setting-row">
      <div class="setting-info">
        <span class="setting-name">{tr("App Zoom", "Thu phóng giao diện")}</span>
        <span class="setting-desc">{tr("Scale the interface size (70% – 150%)", "Tăng/giảm kích thước UI (70% – 150%)")}</span>
      </div>
      <div class="control-group">
        <div class="stepper">
          <button
            type="button"
            class="step-btn"
            disabled={settingsStore.zoom <= 70}
            onclick={() => settingsStore.setZoom(settingsStore.zoom - 10)}
            aria-label="Zoom out"
          >
            <Minus size={12} weight="bold" />
          </button>
          <span class="step-val mono tabular">{settingsStore.zoom}%</span>
          <button
            type="button"
            class="step-btn"
            disabled={settingsStore.zoom >= 150}
            onclick={() => settingsStore.setZoom(settingsStore.zoom + 10)}
            aria-label="Zoom in"
          >
            <Plus size={12} weight="bold" />
          </button>
        </div>
        <button
          type="button"
          class="action-btn"
          disabled={settingsStore.zoom === 100}
          onclick={() => settingsStore.setZoom(100)}
          title="Reset to 100%"
        >
          <ArrowCounterClockwise size={12} />
          <span>{tr("Reset", "Mặc định")}</span>
        </button>
      </div>
    </div>
    <div class="setting-row">
      <div class="setting-info">
        <span class="setting-name">{tr("Ambient Thumbnail Backdrop", "Nền thumbnail mờ")}</span>
        <span class="setting-desc">
          {tr("Display hovered media thumbnail softly in the app background", "Hiển thị mờ thumbnail media đang xem ở nền ứng dụng")}
        </span>
      </div>
      <div class="control-group">
        <Checkbox
          checked={settingsStore.ambientBackdrop}
          onchange={(val) => settingsStore.setAmbientBackdrop(val)}
        />
      </div>
    </div>
  </div>

  <div class="settings-section">
    <div class="section-title">
      <Cpu size={13} />
      <span>{tr("EXECUTION", "THỰC THI")}</span>
    </div>
    <div class="setting-row">
      <div class="setting-info">
        <span class="setting-name">{tr("Worker Threads", "Số luồng xử lý")}</span>
        <span class="setting-desc">
          {tr("Number of FFmpeg jobs running concurrently in Queue", "Số tiến trình FFmpeg chạy song song trong hàng đợi")}
        </span>
      </div>
      <div class="control-group">
        <div class="stepper">
          <button
            type="button"
            class="step-btn"
            disabled={settingsStore.workers <= 1}
            onclick={() => changeWorkers(settingsStore.workers - 1)}
            aria-label="Decrease workers"
          >
            <Minus size={12} weight="bold" />
          </button>
          <span class="step-val mono tabular">{settingsStore.workers}</span>
          <button
            type="button"
            class="step-btn"
            disabled={settingsStore.workers >= 16}
            onclick={() => changeWorkers(settingsStore.workers + 1)}
            aria-label="Increase workers"
          >
            <Plus size={12} weight="bold" />
          </button>
        </div>
      </div>
    </div>
  </div>

  <div class="settings-section">
    <div class="section-title">
      <SlidersHorizontal size={13} />
      <span>PRESETS</span>
    </div>
    <div class="setting-row">
      <div class="setting-info">
        <span class="setting-name">
          {tr("Backup & Restore", "Sao lưu & Khôi phục")}
          <span class="count-tag mono">{presetsStore.items.length} presets</span>
        </span>
        <span class="setting-desc">
          {#if importSuccess}
            <span class="ok-msg">{importSuccess}</span>
          {:else}
            {tr("Import or export all presets as JSON", "Nhập hoặc xuất toàn bộ preset dạng JSON")}
          {/if}
        </span>
      </div>
      <div class="control-group">
        <button type="button" class="action-btn" onclick={openImportPopup}>
          <UploadSimple size={13} />
          <span>{tr("Import JSON", "Nhập JSON")}</span>
        </button>
        <button type="button" class="action-btn" onclick={openExportPopup}>
          <DownloadSimple size={13} />
          <span>{tr("Export JSON", "Xuất JSON")}</span>
        </button>
      </div>
    </div>
  </div>

  <div class="settings-section">
    <div class="section-title">
      <DownloadSimple size={13} />
      <span>{tr("UPDATES", "CẬP NHẬT")}</span>
    </div>
    <div class="setting-row">
      <div class="setting-info">
        <span class="setting-name">
          {tr("Application Version", "Phiên bản ứng dụng")}
          <span class="count-tag mono">v0.2.1</span>
        </span>
        <span class="setting-desc">
          {#if updaterStore.error}
            <span class="err-msg">{updaterStore.error}</span>
          {:else if updaterStore.statusMsg === "up-to-date"}
            <span class="ok-msg">{tr("You are on the latest version.", "Bạn đang dùng phiên bản mới nhất.")}</span>
          {:else if updaterStore.available}
            <span class="ok-msg">
              {tr(`Update v${updaterStore.available.version} available`, `Có bản cập nhật v${updaterStore.available.version}`)}
            </span>
          {:else}
            {tr("Check GitHub Releases for OTA updates", "Kiểm tra bản cập nhật OTA từ GitHub Releases")}
          {/if}
        </span>
      </div>
      <div class="control-group">
        {#if updaterStore.available}
          <button
            type="button"
            class="action-btn"
            onclick={() => (updaterStore.popupOpen = true)}
          >
            <DownloadSimple size={13} />
            <span>{tr("Install Update", "Cài đặt cập nhật")}</span>
          </button>
        {:else}
          <button
            type="button"
            class="action-btn"
            disabled={updaterStore.checking}
            onclick={() => updaterStore.checkForUpdates({ silent: false })}
          >
            <ArrowCounterClockwise size={13} />
            <span>
              {updaterStore.checking
                ? tr("Checking...", "Đang kiểm tra...")
                : tr("Check for Updates", "Kiểm tra cập nhật")}
            </span>
          </button>
        {/if}
      </div>
    </div>
  </div>
</div>

<Popup
  open={jsonPopupMode !== null}
  title={jsonPopupMode === "import"
    ? tr("Import Presets JSON", "Nhập Preset JSON")
    : tr("Export Presets JSON", "Xuất Preset JSON")}
  width="520px"
  onclose={() => (jsonPopupMode = null)}
>
  {#snippet children({ close })}
    {#if jsonPopupMode === "import"}
      <div class="popup-body">
        <div class="popup-head">
          <span class="field-label">{tr("Paste JSON or load a .json file", "Dán JSON hoặc chọn file .json")}</span>
          <input
            bind:this={fileInputEl}
            class="hidden-file"
            type="file"
            accept=".json,application/json"
            onchange={handleFilePicked}
          />
          <button type="button" class="mini-btn" onclick={() => fileInputEl?.click()}>
            <UploadSimple size={12} />
            <span>{tr("Load .json File", "Chọn file .json")}</span>
          </button>
        </div>
        <textarea
          class="field-textarea mono"
          rows="8"
          placeholder={'[{"name": "...", "ext": ".mp4", "args": "..."}]'}
          bind:value={importText}
        ></textarea>
        {#if importError}
          <div class="form-error">{importError}</div>
        {/if}
      </div>
      <div class="popup-footer">
        <button type="button" class="btn" onclick={close}>{tr("Cancel", "Hủy")}</button>
        <button type="button" class="btn primary" onclick={() => handleImport(close)}>
          {tr("Import Presets", "Nhập Preset")}
        </button>
      </div>
    {:else}
      <div class="popup-body">
        <div class="popup-head">
          <span class="field-label">{tr("Presets JSON", "Preset JSON")} ({presetsStore.items.length})</span>
          <button type="button" class="mini-btn" onclick={copyExportJson}>
            {#if copiedExport}
              <Check size={12} class="icon-ok" />
              <span>{tr("Copied", "Đã chép")}</span>
            {:else}
              <Copy size={12} />
              <span>{tr("Copy JSON", "Chép JSON")}</span>
            {/if}
          </button>
        </div>
        <textarea class="field-textarea mono" rows="10" readonly value={exportedJson}></textarea>
      </div>
      <div class="popup-footer">
        <button type="button" class="btn" onclick={close}>{tr("Close", "Đóng")}</button>
        <button type="button" class="btn primary" onclick={downloadExportJson}>
          <DownloadSimple size={14} />
          <span>{tr("Download .json", "Tải file .json")}</span>
        </button>
      </div>
    {/if}
  {/snippet}
</Popup>

<style>
  .settings-pane {
    flex: 1;
    overflow-y: auto;
  }

  .settings-section {
    border-bottom: 1px solid var(--border);
  }

  .section-title {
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

  .setting-row {
    padding: 12px 14px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    border-bottom: 1px solid var(--border);
  }

  .setting-row:last-child {
    border-bottom: 0;
  }

  .setting-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .setting-name {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-primary);
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .count-tag {
    padding: 1px 6px;
    font-size: 11px;
    font-weight: 400;
    color: var(--text-muted);
    background: var(--bg-surface);
    border: 1px solid var(--border);
  }

  .setting-desc {
    font-size: 11px;
    color: var(--text-muted);
  }

  .ok-msg {
    color: var(--success);
  }

  .err-msg {
    color: var(--danger);
  }

  .control-group {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .seg-group {
    display: inline-flex;
    border: 1px solid var(--border);
    background: var(--bg-panel);
  }

  .seg-btn {
    height: 30px;
    padding: 0 12px;
    font-size: 12px;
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

  .stepper {
    display: inline-flex;
    align-items: center;
    border: 1px solid var(--border);
    background: var(--bg-input);
  }

  .step-btn {
    width: 30px;
    height: 30px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-secondary);
    background: var(--bg-surface);
    transition: background-color 300ms ease-out, color 300ms ease-out;
  }

  .step-btn:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
    transition-duration: 0s;
  }

  .step-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .step-val {
    min-width: 56px;
    padding: 0 10px;
    text-align: center;
    font-size: 12px;
    color: var(--text-primary);
    border-left: 1px solid var(--border);
    border-right: 1px solid var(--border);
  }

  .action-btn {
    height: 32px;
    padding: 0 10px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text-secondary);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    transition: background-color 300ms ease-out, color 300ms ease-out;
  }

  .action-btn:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
    border-color: var(--border-strong);
    transition-duration: 0s;
  }

  .action-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .popup-body {
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .popup-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .field-label {
    font-size: 11px;
    color: var(--text-muted);
  }

  .hidden-file {
    display: none;
  }

  .mini-btn {
    height: 24px;
    padding: 0 8px;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--text-secondary);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    transition: background-color 300ms ease-out, color 300ms ease-out;
  }

  .mini-btn:hover {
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

  .popup-footer {
    height: 38px;
    display: flex;
    justify-content: flex-end;
    border-top: 1px solid var(--border);
    background: var(--bg-surface);
  }
</style>
