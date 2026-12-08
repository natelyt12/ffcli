<script>
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import FolderSimple from "phosphor-svelte/lib/FolderSimple";
  import GearSix from "phosphor-svelte/lib/GearSix";
  import Queue from "phosphor-svelte/lib/Queue";
  import SlidersHorizontal from "phosphor-svelte/lib/SlidersHorizontal";
  import BrandHeaderCanvas from "$lib/BrandHeaderCanvas.svelte";
  import MissingFfmpegScreen from "$lib/MissingFfmpegScreen.svelte";
  import ExplorerTab from "$lib/tabs/ExplorerTab.svelte";
  import PresetTab from "$lib/tabs/PresetTab.svelte";
  import QueueTab from "$lib/tabs/QueueTab.svelte";
  import SettingsTab from "$lib/tabs/SettingsTab.svelte";
  import { queueStore } from "$lib/stores/queue.svelte.js";
  import { settingsStore, tr } from "$lib/stores/settings.svelte.js";

  let ffmpegOk = $state(true);
  let ffprobeOk = $state(true);
  let checkingFfmpeg = $state(false);
  let previewMissingFfmpeg = $state(false);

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
    void settingsStore.applyZoom();
    void verifyFfmpeg();
    if (typeof window !== "undefined") {
      const params = new URLSearchParams(window.location.search);
      if (params.get("missing_ffmpeg") === "1") {
        previewMissingFfmpeg = true;
      }
    }
  });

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
        <span class="brand-version mono">v0.1</span>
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
    background: rgba(22, 22, 26, 0.88);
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
    transition: background-color 500ms ease-out, color 500ms ease-out;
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
</style>
