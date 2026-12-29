<script>
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import FolderSimple from "phosphor-svelte/lib/FolderSimple";
  import GearSix from "phosphor-svelte/lib/GearSix";
  import Queue from "phosphor-svelte/lib/Queue";
  import SlidersHorizontal from "phosphor-svelte/lib/SlidersHorizontal";
  import BrandHeaderCanvas from "$lib/BrandHeaderCanvas.svelte";
  import MissingFfmpegScreen from "$lib/MissingFfmpegScreen.svelte";
  import Popup from "$lib/Popup.svelte";
  import ExplorerTab from "$lib/tabs/ExplorerTab.svelte";
  import PresetTab from "$lib/tabs/PresetTab.svelte";
  import QueueTab from "$lib/tabs/QueueTab.svelte";
  import SettingsTab from "$lib/tabs/SettingsTab.svelte";
  import { queueStore } from "$lib/stores/queue.svelte.js";
  import { settingsStore, tr } from "$lib/stores/settings.svelte.js";
  import { updaterStore } from "$lib/stores/updater.svelte.js";

  let ffmpegOk = $state(true);
  let ffprobeOk = $state(true);
  let checkingFfmpeg = $state(false);
  let previewMissingFfmpeg = $state(false);
  let closeConfirmOpen = $state(false);
  let exitingApp = $state(false);

  async function verifyFfmpeg() {
    checkingFfmpeg = true;
    try {
      const status = await invoke("check_ffmpeg");
      ffmpegOk = Boolean(status?.ffmpegOk);
      ffprobeOk = Boolean(status?.ffprobeOk);
    } catch {
      ffmpegOk = true;
      ffprobeOk = true;
    } finally {
      checkingFfmpeg = false;
    }
  }

  onMount(() => {
    settingsStore.applyTheme();
    void settingsStore.applyZoom();
    void verifyFfmpeg();
    void updaterStore.checkForUpdates({ silent: true });
    if (typeof window !== "undefined") {
      const params = new URLSearchParams(window.location.search);
      if (params.get("missing_ffmpeg") === "1") {
        previewMissingFfmpeg = true;
      }
    }

    let unlistenClose = null;
    void listen("app-close-requested", () => {
      closeConfirmOpen = true;
    })
      .then((fn) => {
        unlistenClose = fn;
      })
      .catch(() => {});

    return () => {
      unlistenClose?.();
    };
  });

  async function confirmExitApp() {
    if (exitingApp) return;
    exitingApp = true;
    queueStore.isRunning = false;
    try {
      await invoke("confirm_app_exit");
    } catch {
      exitingApp = false;
    }
  }

  function handleWindowKeydown(event) {
    if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "f") {
      event.preventDefault();
      previewMissingFfmpeg = !previewMissingFfmpeg;
    }
  }

  const tabs = $derived([
    { id: "explorer", label: tr("Explorer", "Thư mục"), icon: FolderSimple },
    { id: "preset", label: tr("Preset", "Preset"), icon: SlidersHorizontal },
    {
      id: "queue",
      label: tr("Queue", "Hàng đợi"),
      badge: queueStore.activeCount > 0 ? String(queueStore.activeCount) : "",
      icon: Queue,
    },
    { id: "settings", label: tr("Settings", "Cài đặt"), icon: GearSix },
  ]);

  let activeTab = $state("explorer");
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if !ffmpegOk || !ffprobeOk || previewMissingFfmpeg}
  <MissingFfmpegScreen
    checking={checkingFfmpeg}
    onrecheck={verifyFfmpeg}
  />
{/if}

<Popup
  open={updaterStore.popupOpen && Boolean(updaterStore.available)}
  title={tr("Update Available", "Có bản cập nhật mới")}
  width="440px"
  onclose={() => {
    if (!updaterStore.downloading) updaterStore.popupOpen = false;
  }}
>
  {#snippet children({ close })}
    <div class="exit-confirm">
      <p class="exit-msg">
        {tr(
          `A new version (v${updaterStore.available?.version}) is available. Download and restart to apply the update?`,
          `Đã có phiên bản mới (v${updaterStore.available?.version}). Tải về và khởi động lại để cập nhật?`
        )}
      </p>
      {#if updaterStore.downloading}
        <div class="update-progress-wrap">
          <div class="update-progress-track">
            <div class="update-progress-fill" style:width={`${updaterStore.progress}%`}></div>
          </div>
          <span class="update-progress-text mono tabular">{updaterStore.progress}%</span>
        </div>
      {/if}
      {#if updaterStore.error}
        <div class="update-err">{updaterStore.error}</div>
      {/if}
      <div class="exit-actions">
        <button class="btn" disabled={updaterStore.downloading} onclick={close}>
          {tr("Later", "Để sau")}
        </button>
        <button
          class="btn primary"
          disabled={updaterStore.downloading}
          onclick={() => updaterStore.downloadAndInstall()}
        >
          {updaterStore.downloading
            ? tr("Updating...", "Đang cập nhật...")
            : tr("Update & Restart", "Cập nhật & Khởi động lại")}
        </button>
      </div>
    </div>
  {/snippet}
</Popup>

<Popup
  open={closeConfirmOpen}
  title={tr("Exit Application", "Thoát ứng dụng")}
  width="420px"
  onclose={() => {
    if (!exitingApp) closeConfirmOpen = false;
  }}
>
  {#snippet children({ close })}
    <div class="exit-confirm">
      <p class="exit-msg">
        {tr(
          "Jobs are currently running in the queue. Exiting now will stop FFmpeg and delete unfinished output files.",
          "Hàng đợi đang có tác vụ chạy. Thoát lúc này sẽ dừng FFmpeg và xóa các file output đang xử lý dở."
        )}
      </p>
      <div class="exit-actions">
        <button class="btn" disabled={exitingApp} onclick={close}>
          {tr("Keep Running", "Tiếp tục chạy")}
        </button>
        <button class="btn danger" disabled={exitingApp} onclick={confirmExitApp}>
          {exitingApp ? tr("Exiting...", "Đang thoát...") : tr("Stop & Exit", "Dừng & Thoát")}
        </button>
      </div>
    </div>
  {/snippet}
</Popup>

<div class="viewport">
  {#if settingsStore.ambientBackdrop && settingsStore.ambientThumb}
    <div
      class="ambient-bg"
      style:background-image={`url("${settingsStore.ambientThumb}")`}
    ></div>
  {/if}
  <div class="shell">
    <aside class="sidebar">
      <div class="brand">
        <BrandHeaderCanvas active={queueStore.isRunning} />
        <span class="brand-name">ffcli</span>
        <span class="brand-version mono">v0.2</span>
      </div>

      <nav class="nav-list">
        {#each tabs as tab}
          {@const Icon = tab.icon}
          <button
            class="nav-item"
            class:active={activeTab === tab.id}
            onclick={() => (activeTab = tab.id)}
          >
            <span class="nav-left">
              <Icon size={15} weight={activeTab === tab.id ? "fill" : "regular"} />
              <span class="nav-label">{tab.label}</span>
            </span>
            {#if tab.badge}
              <span class="nav-badge tabular">{tab.badge}</span>
            {/if}
          </button>
        {/each}
      </nav>
    </aside>

    <main class="content">
      <div class="tab-panel" class:hidden={activeTab !== "explorer"}>
        <ExplorerTab active={activeTab === "explorer"} />
      </div>
      <div class="tab-panel" class:hidden={activeTab !== "preset"}>
        <PresetTab />
      </div>
      <div class="tab-panel" class:hidden={activeTab !== "queue"}>
        <QueueTab />
      </div>
      <div class="tab-panel" class:hidden={activeTab !== "settings"}>
        <SettingsTab />
      </div>
    </main>
  </div>
</div>

<style>
  .viewport {
    position: relative;
    overflow: hidden;
    width: 100vw;
    height: 100vh;
    background: var(--bg-backdrop);
  }

  .ambient-bg {
    position: absolute;
    inset: 0;
    z-index: 0;
    background-size: cover;
    background-position: center;
    opacity: 0.1;
    pointer-events: none;
  }

  .shell {
    position: relative;
    z-index: 1;
    max-width: 1280px;
    height: 100%;
    margin: 0 auto;
    display: flex;
    gap: 0;
    background: var(--bg-shell);
    border-left: 1px solid var(--border);
    border-right: 1px solid var(--border);
  }

  .sidebar {
    width: 220px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    background: transparent;
    border-right: 1px solid var(--border);
  }

  .brand {
    position: relative;
    overflow: hidden;
    height: 40px;
    padding: 0 14px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-bottom: 1px solid var(--border);
  }

  .brand-name {
    position: relative;
    z-index: 1;
    font-weight: 600;
    letter-spacing: 0.02em;
  }

  .brand-version {
    position: relative;
    z-index: 1;
    font-size: 11px;
    color: var(--text-muted);
  }

  .nav-list {
    display: flex;
    flex-direction: column;
    gap: 0;
  }

  .nav-item {
    width: 100%;
    height: 34px;
    padding: 0 14px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    text-align: left;
    color: var(--text-secondary);
    border-left: 2px solid transparent;
    transition: background-color 300ms ease-out, color 300ms ease-out;
  }

  .nav-left {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .nav-item:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
    transition-duration: 0s;
  }

  .nav-item.active {
    background: var(--bg-active);
    color: var(--text-primary);
    border-left-color: var(--accent);
  }

  .nav-badge {
    padding: 1px 5px;
    font-size: 11px;
    background: var(--accent-muted);
    color: var(--accent);
  }

  .content {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg-surface);
  }

  .tab-panel {
    display: contents;
  }

  .tab-panel.hidden {
    display: none;
  }

  .exit-confirm {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .exit-msg {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-secondary);
  }

  .exit-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .btn.danger {
    background: var(--danger-muted);
    color: var(--danger);
  }

  .btn.danger:hover:not(:disabled) {
    background: var(--danger);
    color: #fff;
    transition-duration: 0s;
  }

  .update-progress-wrap {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .update-progress-track {
    flex: 1;
    height: 4px;
    background: var(--bg-input);
    border: 1px solid var(--border);
    overflow: hidden;
  }

  .update-progress-fill {
    height: 100%;
    background: var(--accent);
    transition: width 120ms linear;
  }

  .update-progress-text {
    font-size: 11px;
    color: var(--text-secondary);
    min-width: 36px;
    text-align: right;
  }

  .update-err {
    font-size: 12px;
    color: var(--danger);
    word-break: break-word;
  }
</style>
