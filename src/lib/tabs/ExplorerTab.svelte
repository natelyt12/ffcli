<script>
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import ArrowRight from "phosphor-svelte/lib/ArrowRight";
  import CaretDown from "phosphor-svelte/lib/CaretDown";
  import CaretUp from "phosphor-svelte/lib/CaretUp";
  import Eye from "phosphor-svelte/lib/Eye";
  import FilmStrip from "phosphor-svelte/lib/FilmStrip";
  import FolderOpen from "phosphor-svelte/lib/FolderOpen";
  import Image from "phosphor-svelte/lib/Image";
  import MagnifyingGlass from "phosphor-svelte/lib/MagnifyingGlass";
  import MusicNote from "phosphor-svelte/lib/MusicNote";
  import Scissors from "phosphor-svelte/lib/Scissors";
  import SquaresFour from "phosphor-svelte/lib/SquaresFour";
  import CutPopup from "$lib/CutPopup.svelte";
  import NextStepPopup from "$lib/NextStepPopup.svelte";
  import { queueStore } from "$lib/stores/queue.svelte.js";
  import { scopeLabel, settingsStore, tr } from "$lib/stores/settings.svelte.js";

  let { active = true } = $props();

  const BATCH_SIZE = 50;

  const filterKinds = $derived([
    { id: "all", label: tr("All", "Tất cả"), icon: SquaresFour },
    { id: "video", label: "Video", icon: FilmStrip },
    { id: "audio", label: tr("Audio", "Âm thanh"), icon: MusicNote },
    { id: "image", label: tr("Image", "Hình ảnh"), icon: Image },
  ]);

  const columns = $derived([
    { id: "name", label: tr("Name", "Tên"), className: "col-name-head" },
    { id: "type", label: tr("Type", "Loại"), className: "col-type" },
    { id: "date", label: tr("Date", "Ngày"), className: "col-date" },
    { id: "size", label: tr("Size", "Dung lượng"), className: "col-size" },
  ]);

  let workspacePath = $state("");
  let files = $state([]);
  let loadingDir = $state(false);
  let dirError = $state("");
  let searchQuery = $state("");
  let typeFilter = $state("all");
  let lastHoveredFileId = $state(null);
  let selectedIds = $state([]);
  let nextStepOpen = $state(false);
  let cutFile = $state(null);
  let sortBy = $state(null);
  let sortDir = $state("asc");

  let probeMap = $state({});
  let thumbMap = $state({});
  let flashingMap = $state({});
  let loadedLimit = $state(BATCH_SIZE);
  let batchTotal = $state(0);
  let batchDone = $state(0);
  let batchVisible = $state(false);
  let batchFading = $state(false);
  let batchFadeTimer = null;
  let batchHideTimer = null;
  let scanGen = 0;
  let inFlight = new Set();
  let tableRowsEl = $state(null);
  let seenCompletedCount = 0;
  let dragSelecting = false;
  let dragFromEmpty = false;
  let dragStartIdx = -1;
  let dragMode = "add";
  let dragBaseIds = [];

  const batchPercent = $derived(
    batchTotal > 0 ? Math.min(100, Math.round((batchDone / batchTotal) * 100)) : 0
  );

  function clearBatchTimers() {
    if (batchFadeTimer) {
      clearTimeout(batchFadeTimer);
      batchFadeTimer = null;
    }
    if (batchHideTimer) {
      clearTimeout(batchHideTimer);
      batchHideTimer = null;
    }
  }

  $effect(() => {
    if (batchTotal > 0 && batchDone < batchTotal) {
      clearBatchTimers();
      batchVisible = true;
      batchFading = false;
    } else if (batchTotal > 0 && batchDone >= batchTotal && batchVisible && !batchFading) {
      clearBatchTimers();
      batchFadeTimer = setTimeout(() => {
        batchFading = true;
        batchHideTimer = setTimeout(() => {
          batchVisible = false;
          batchFading = false;
        }, 320);
      }, 120);
    }
  });

  function mediaIcon(type) {
    if (type === "video") return FilmStrip;
    if (type === "audio") return MusicNote;
    return Image;
  }

  function triggerFlash(fileId) {
    flashingMap = { ...flashingMap, [fileId]: true };
    setTimeout(() => {
      const next = { ...flashingMap };
      delete next[fileId];
      flashingMap = next;
    }, 620);
  }

  async function loadFileMeta(file, gen) {
    const needProbe = !(file.id in probeMap);
    const needThumb = !(file.id in thumbMap);
    if (!needProbe && !needThumb) return false;
    if (inFlight.has(file.id)) return false;

    inFlight.add(file.id);
    try {
      const [probeRes, thumbRes] = await Promise.allSettled([
        needProbe ? invoke("probe_media", { path: file.id }) : Promise.resolve(probeMap[file.id]),
        needThumb
          ? invoke("get_thumbnail", { path: file.id, mediaType: file.type })
          : Promise.resolve(thumbMap[file.id]),
      ]);

      if (gen !== scanGen) return false;

      if (needProbe) {
        const info =
          probeRes.status === "fulfilled"
            ? probeRes.value
            : {
                videoCodec: "-",
                audioCodec: "-",
                resolution: "-",
                duration: "-",
                fps: "-",
                bitrate: "-",
                sampleRate: "-",
                channels: "-",
              };
        probeMap = { ...probeMap, [file.id]: info };
      }

      if (needThumb) {
        const thumb = thumbRes.status === "fulfilled" ? thumbRes.value : null;
        thumbMap = { ...thumbMap, [file.id]: thumb };
      }

      triggerFlash(file.id);
      return true;
    } finally {
      inFlight.delete(file.id);
    }
  }

  async function batchLoadRange(entries, gen) {
    const pending = entries.filter(
      (f) => (!(f.id in probeMap) || !(f.id in thumbMap)) && !inFlight.has(f.id)
    );
    if (pending.length === 0) return;

    batchTotal += pending.length;
    let cursor = 0;
    const workers = Math.min(4, pending.length);

    async function worker() {
      while (gen === scanGen) {
        const idx = cursor++;
        if (idx >= pending.length) break;
        await loadFileMeta(pending[idx], gen);
        if (gen === scanGen) {
          batchDone += 1;
        }
      }
    }

    await Promise.all(Array.from({ length: workers }, () => worker()));
  }

  async function loadDirectory(targetPath) {
    if (!targetPath) return;
    const gen = ++scanGen;
    loadingDir = true;
    dirError = "";
    clearBatchTimers();
    batchTotal = 0;
    batchDone = 0;
    batchVisible = false;
    batchFading = false;
    loadedLimit = BATCH_SIZE;
    probeMap = {};
    thumbMap = {};
    flashingMap = {};
    inFlight.clear();

    try {
      await invoke("clear_caches");
      const entries = await invoke("scan_directory", { path: targetPath });
      if (gen !== scanGen) return;
      workspacePath = targetPath;
      files = entries;
      selectedIds = [];
      lastHoveredFileId = entries[0]?.id ?? null;
      loadingDir = false;
      void batchLoadRange(entries.slice(0, loadedLimit), gen);
    } catch (err) {
      if (gen !== scanGen) return;
      files = [];
      selectedIds = [];
      lastHoveredFileId = null;
      dirError = String(err);
      loadingDir = false;
    }
  }

  async function pickFolder() {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      defaultPath: workspacePath || undefined,
    });
    if (typeof selected === "string" && selected.length > 0) {
      await loadDirectory(selected);
    }
  }

  function handleRowHover(file) {
    lastHoveredFileId = file.id;
    queueStore.markOutputSeen(file.path);
    void loadFileMeta(file, scanGen);
  }

  async function openPreview(file) {
    if (!file) return;
    try {
      await invoke("open_with_default_app", { path: file.path });
    } catch {
      // ignore if opener fails
    }
  }

  function handleWindowKeydown(event) {
    if (!active) return;
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const tag = event.target?.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA" || event.target?.isContentEditable) return;
    if (event.key.toLowerCase() === "v" && inspectedFile && !nextStepOpen && !cutFile) {
      event.preventDefault();
      void openPreview(inspectedFile);
    }
  }

  function handleScroll(event) {
    const el = event.currentTarget;
    if (el.scrollTop + el.clientHeight >= el.scrollHeight - 120) {
      if (loadedLimit < filteredFiles.length) {
        const prevLimit = loadedLimit;
        loadedLimit = Math.min(filteredFiles.length, loadedLimit + BATCH_SIZE);
        void batchLoadRange(filteredFiles.slice(prevLimit, loadedLimit), scanGen);
      }
    }
  }

  function toggleSort(columnId) {
    if (sortBy !== columnId) {
      sortBy = columnId;
      sortDir = "asc";
    } else if (sortDir === "asc") {
      sortDir = "desc";
    } else {
      sortBy = null;
      sortDir = "asc";
    }
  }

  function toggleSingleRow(file) {
    if (queueStore.lockedPaths.has(file.path)) return;
    if (selectedIds.includes(file.id)) {
      selectedIds = selectedIds.filter((item) => item !== file.id);
    } else {
      selectedIds = [...selectedIds, file.id];
    }
  }

  function applyDragRange(currentIdx) {
    if (!dragSelecting || dragStartIdx < 0 || currentIdx < 0) return;
    const lo = Math.min(dragStartIdx, currentIdx);
    const hi = Math.max(dragStartIdx, currentIdx);
    const rangeIds = new Set();
    for (let i = lo; i <= hi; i += 1) {
      const item = visibleFiles[i];
      if (item && !queueStore.lockedPaths.has(item.path)) {
        rangeIds.add(item.id);
      }
    }
    if (dragMode === "add") {
      const next = new Set(dragBaseIds);
      for (const id of rangeIds) next.add(id);
      selectedIds = [...next];
    } else {
      selectedIds = dragBaseIds.filter((id) => !rangeIds.has(id));
    }
  }

  function startDragState() {
    dragSelecting = true;
    document.body.classList.add("dragging-select");
    window.getSelection()?.removeAllRanges();
  }

  function handleListMouseDown(event) {
    if (event.button !== 0 || visibleFiles.length === 0) return;
    if (event.target.closest(".table-row")) return;
    event.preventDefault();
    dragFromEmpty = true;
    dragStartIdx = visibleFiles.length - 1;
    dragBaseIds = [...selectedIds];
    dragMode = "add";
    startDragState();
  }

  function handleRowMouseDown(event, file, idx) {
    if (event.button !== 0 || queueStore.lockedPaths.has(file.path)) return;
    event.preventDefault();
    dragFromEmpty = false;
    dragStartIdx = idx;
    dragBaseIds = [...selectedIds];
    dragMode = selectedIds.includes(file.id) ? "remove" : "add";
    startDragState();
    applyDragRange(idx);
  }

  function handleWindowMouseMove(event) {
    if (!dragSelecting || !tableRowsEl || visibleFiles.length === 0) return;
    const rect = tableRowsEl.getBoundingClientRect();
    const relY = event.clientY - rect.top + tableRowsEl.scrollTop;
    const rawIdx = Math.floor(relY / 34);
    if (dragFromEmpty && rawIdx >= visibleFiles.length) {
      selectedIds = [...dragBaseIds];
      return;
    }
    const clampedIdx = Math.max(0, Math.min(visibleFiles.length - 1, rawIdx));
    applyDragRange(clampedIdx);
  }

  function endDragSelect() {
    if (!dragSelecting) return;
    dragSelecting = false;
    dragFromEmpty = false;
    dragStartIdx = -1;
    dragBaseIds = [];
    document.body.classList.remove("dragging-select");
  }

  function normDir(p) {
    return String(p ?? "").replace(/[\\/]+$/, "");
  }

  function parentDirOf(filePath) {
    const idx = Math.max(filePath.lastIndexOf("/"), filePath.lastIndexOf("\\"));
    return idx > 0 ? filePath.slice(0, idx) : "";
  }

  $effect(() => {
    const locked = queueStore.lockedPaths;
    if (locked.size > 0 && selectedIds.some((id) => locked.has(id))) {
      selectedIds = selectedIds.filter((id) => !locked.has(id));
    }
  });

  $effect(() => {
    const completed = queueStore.completedEntries;
    if (completed.length <= seenCompletedCount) return;
    const added = completed.slice(seenCompletedCount);
    seenCompletedCount = completed.length;

    const currentDir = normDir(workspacePath);
    if (!currentDir) return;

    const matching = added.filter((entry) => normDir(parentDirOf(entry.path)) === currentDir);
    if (matching.length === 0) return;

    let nextFiles = [...files];
    for (const entry of matching) {
      const idx = nextFiles.findIndex((f) => f.id === entry.id);
      if (idx >= 0) {
        nextFiles[idx] = entry;
      } else {
        nextFiles.push(entry);
      }
    }
    nextFiles.sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
    files = nextFiles;

    for (const entry of matching) {
      inFlight.delete(entry.id);
      void loadFileMeta(entry, scanGen);
    }
  });

  onMount(async () => {
    try {
      const initialDir = await invoke("get_initial_dir");
      await loadDirectory(initialDir);
    } catch (err) {
      dirError = String(err);
    }
  });

  const filteredFiles = $derived.by(() => {
    const list = files.filter((f) => {
      const matchesType = typeFilter === "all" || f.type === typeFilter;
      const matchesQuery = f.name.toLowerCase().includes(searchQuery.toLowerCase());
      return matchesType && matchesQuery;
    });

    if (!sortBy) return list;

    return [...list].sort((a, b) => {
      let cmp = 0;
      if (sortBy === "size") {
        cmp = a.sizeBytes - b.sizeBytes;
      } else if (sortBy === "date") {
        cmp = a.modifiedTs - b.modifiedTs;
      } else {
        cmp = a[sortBy].localeCompare(b[sortBy]);
      }
      return sortDir === "asc" ? cmp : -cmp;
    });
  });

  const visibleFiles = $derived(filteredFiles.slice(0, loadedLimit));
  const selectedFiles = $derived(files.filter((f) => selectedIds.includes(f.id)));

  $effect(() => {
    const slice = visibleFiles;
    if (slice.length > 0 && !loadingDir) {
      void batchLoadRange(slice, scanGen);
      tick().then(() => {
        if (
          tableRowsEl &&
          loadedLimit < filteredFiles.length &&
          tableRowsEl.scrollHeight <= tableRowsEl.clientHeight
        ) {
          loadedLimit = Math.min(filteredFiles.length, loadedLimit + BATCH_SIZE);
        }
      });
    }
  });

  const inspectedFile = $derived(
    files.find((f) => f.id === lastHoveredFileId) ?? null
  );
  const inspectedProbe = $derived(
    inspectedFile ? (probeMap[inspectedFile.id] ?? null) : null
  );
  const inspectedThumb = $derived(
    inspectedFile ? (thumbMap[inspectedFile.id] ?? null) : null
  );
  const canCut = $derived(
    Boolean(
      inspectedFile &&
        (inspectedFile.type === "video" || inspectedFile.type === "audio") &&
        !queueStore.lockedPaths.has(inspectedFile.path)
    )
  );

  async function handleCutComplete({ entry, overrideOriginal }) {
    if (!entry) return;
    if (!overrideOriginal) {
      const next = new Set(queueStore.newlyCreatedPaths);
      next.add(entry.path);
      queueStore.newlyCreatedPaths = next;
    }

    let nextFiles = [...files];
    const idx = nextFiles.findIndex((f) => f.id === entry.id);
    if (idx >= 0) {
      nextFiles[idx] = entry;
    } else {
      nextFiles.push(entry);
    }
    nextFiles.sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
    files = nextFiles;

    if (overrideOriginal) {
      await invoke("clear_caches").catch(() => {});
      const nextProbe = { ...probeMap };
      delete nextProbe[entry.id];
      probeMap = nextProbe;
      const nextThumb = { ...thumbMap };
      delete nextThumb[entry.id];
      thumbMap = nextThumb;
    }
    inFlight.delete(entry.id);
    void loadFileMeta(entry, scanGen);
  }

  $effect(() => {
    settingsStore.ambientThumb = inspectedThumb || "";
  });
  const SelectedIcon = $derived(
    inspectedFile ? mediaIcon(inspectedFile.type) : FilmStrip
  );

  const inspectorRows = $derived.by(() => {
    if (!inspectedFile) return [];
    const p = inspectedProbe;
    if (inspectedFile.type === "video") {
      return [
        { key: tr("File", "Tên file"), val: inspectedFile.name, mono: true },
        { key: "Video", val: p?.videoCodec ?? "...", mono: true },
        { key: tr("Audio", "Âm thanh"), val: p?.audioCodec ?? "...", mono: true },
        { key: tr("Resolution", "Độ phân giải"), val: p?.resolution ?? "...", mono: true },
        { key: tr("Frame Rate", "Khung hình/s"), val: p?.fps ?? "...", mono: true },
        { key: tr("Duration", "Thời lượng"), val: p?.duration ?? "...", mono: true },
        { key: "Bitrate", val: p?.bitrate ?? "...", mono: true },
      ];
    }
    if (inspectedFile.type === "audio") {
      return [
        { key: tr("File", "Tên file"), val: inspectedFile.name, mono: true },
        { key: "Codec", val: p?.audioCodec ?? "...", mono: true },
        { key: tr("Sample Rate", "Tần số mẫu"), val: p?.sampleRate ?? "...", mono: true },
        { key: tr("Channels", "Kênh"), val: p?.channels ?? "...", mono: true },
        { key: tr("Duration", "Thời lượng"), val: p?.duration ?? "...", mono: true },
        { key: "Bitrate", val: p?.bitrate ?? "...", mono: true },
      ];
    }
    return [
      { key: tr("File", "Tên file"), val: inspectedFile.name, mono: true },
      { key: tr("Format", "Định dạng"), val: p?.videoCodec ?? "...", mono: true },
      { key: tr("Dimensions", "Kích thước"), val: p?.resolution ?? "...", mono: true },
      { key: tr("Size", "Dung lượng"), val: inspectedFile.size, mono: true },
      { key: tr("Date", "Ngày"), val: inspectedFile.date, mono: true },
    ];
  });
</script>

<svelte:window
  onkeydown={handleWindowKeydown}
  onmousemove={handleWindowMouseMove}
  onmouseup={endDragSelect}
  onblur={endDragSelect}
/>

<header class="topbar">
  <div class="path-bar">
    <input
      class="path-input mono"
      bind:value={workspacePath}
      onkeydown={(e) => e.key === "Enter" && loadDirectory(workspacePath)}
    />
  </div>
  <div class="topbar-actions">
    <button class="btn" onclick={pickFolder}>
      <FolderOpen size={14} />
      <span>{tr("Open Folder", "Mở thư mục")}</span>
    </button>
    <div class="media-count mono" title={tr("Selected / Visible media", "Đã chọn / Tổng media")}>
      <span class="count-num" class:active={selectedIds.length > 0}>{selectedIds.length}</span>
      <span class="count-sep">/</span>
      <span>{filteredFiles.length}</span>
      <span class="count-label">media</span>
    </div>
    <button
      class="btn primary"
      disabled={selectedIds.length === 0}
      onclick={() => (nextStepOpen = true)}
    >
      <span>{tr("Next Step", "Tiếp tục")}</span>
      <ArrowRight size={14} />
    </button>
  </div>
</header>

<div class="toolbar">
  <div class="search-wrap">
    <MagnifyingGlass size={13} class="search-icon" />
    <input
      class="search-input"
      placeholder={tr("Search files...", "Tìm file...")}
      bind:value={searchQuery}
    />
  </div>
  <div class="filter-group">
    {#each filterKinds as kind}
      {@const Icon = kind.icon}
      <button
        class="filter-tab"
        class:active={typeFilter === kind.id}
        onclick={() => {
          typeFilter = kind.id;
          loadedLimit = BATCH_SIZE;
        }}
      >
        <Icon size={13} />
        <span>{kind.label}</span>
      </button>
    {/each}
  </div>
</div>

<div class="split-body">
  <div class="table-pane">
    <div class="table-header">
      {#each columns as col}
        <button
          class="th-btn {col.className}"
          class:sorted={sortBy === col.id}
          class:right={col.id === "size"}
          onclick={() => toggleSort(col.id)}
        >
          <span>{col.label}</span>
          {#if sortBy === col.id}
            {#if sortDir === "asc"}
              <CaretUp size={11} weight="bold" />
            {:else}
              <CaretDown size={11} weight="bold" />
            {/if}
          {/if}
        </button>
      {/each}
      {#if batchVisible}
        <div
          class="batch-progress"
          class:fading={batchFading}
          style:width={`${batchPercent}%`}
        ></div>
      {/if}
    </div>
    <div
      class="table-rows"
      bind:this={tableRowsEl}
      onscroll={handleScroll}
      onmousedown={handleListMouseDown}
      role="presentation"
    >
      {#if loadingDir}
        <div class="empty-state muted">{tr("Scanning directory...", "Đang quét thư mục...")}</div>
      {:else if dirError}
        <div class="empty-state error">{dirError}</div>
      {:else if filteredFiles.length === 0}
        <div class="empty-state muted">{tr("No media files found", "Không tìm thấy file media")}</div>
      {:else}
        {#each visibleFiles as file, idx}
          {@const FileIcon = mediaIcon(file.type)}
          {@const isLocked = queueStore.lockedPaths.has(file.path)}
          {@const isFresh = !isLocked && queueStore.newlyCreatedPaths.has(file.path)}
          {@const isSelected = !isLocked && selectedIds.includes(file.id)}
          {@const rowThumb = thumbMap[file.id]}
          <div
            class="table-row"
            class:selected={isSelected}
            class:locked={isLocked}
            class:fresh={isFresh}
            class:flash={Boolean(flashingMap[file.id])}
            title={isLocked ? tr("Queued or processing", "Đang chờ hoặc đang xử lý") : isFresh ? tr("Newly created output", "File vừa tạo") : undefined}
            onmousedown={(e) => handleRowMouseDown(e, file, idx)}
            onmouseenter={() => handleRowHover(file)}
            role="button"
            tabindex="0"
            onkeydown={(e) => e.key === "Enter" && toggleSingleRow(file)}
          >
            <div class="col-name mono">
              <span class="row-thumb">
                {#if rowThumb}
                  <img class="row-thumb-img" src={rowThumb} alt="" />
                {:else}
                  <FileIcon size={13} class="row-icon" />
                {/if}
              </span>
              <span class="truncate">{file.name}</span>
            </div>
            <div class="col-type">{scopeLabel(file.type)}</div>
            <div class="col-date mono tabular">{file.date}</div>
            <div class="col-size mono tabular">{file.size}</div>
          </div>
        {/each}
      {/if}
    </div>
  </div>

  <aside class="inspector">
    {#if inspectedFile}
      <div class="inspector-preview">
        {#if inspectedThumb}
          <img class="thumb-img" src={inspectedThumb} alt={inspectedFile.name} />
        {:else}
          <SelectedIcon size={24} class="muted" />
          <span class="muted mono">{inspectedFile.type.toUpperCase()}</span>
        {/if}
      </div>
      <div class="inspector-actions">
        <button class="inspector-btn preview-btn" onclick={() => openPreview(inspectedFile)}>
          <span class="btn-label">
            <Eye size={14} />
            <span>{tr("Preview", "Xem trước")}</span>
          </span>
          <kbd class="kbd mono">V</kbd>
        </button>
        <button
          class="inspector-btn"
          disabled={!canCut}
          title={canCut
            ? tr("Cut audio/video", "Cắt âm thanh / video")
            : tr("Cut supports video and audio files only", "Cắt chỉ hỗ trợ file video và âm thanh")}
          onclick={() => canCut && (cutFile = inspectedFile)}
        >
          <Scissors size={14} />
          <span>{tr("Cut", "Cắt")}</span>
        </button>
      </div>
      <div class="inspector-props">
        {#each inspectorRows as row}
          <div class="prop-row">
            <span class="prop-key">{row.key}</span>
            <span class="prop-val tabular" class:mono={row.mono}>{row.val}</span>
          </div>
        {/each}
      </div>
    {:else}
      <div class="inspector-preview"></div>
    {/if}
  </aside>
</div>

<NextStepPopup
  open={nextStepOpen}
  {selectedFiles}
  {thumbMap}
  defaultOutputDir={workspacePath}
  onclose={() => (nextStepOpen = false)}
  onqueued={() => (selectedIds = [])}
/>

<CutPopup
  open={cutFile !== null}
  file={cutFile}
  thumb={cutFile ? (thumbMap[cutFile.id] ?? null) : null}
  onclose={() => (cutFile = null)}
  oncut={handleCutComplete}
/>

<style>
  .path-bar {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: center;
  }

  .path-input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 14px;
    font-size: 12px;
    color: var(--text-primary);
  }

  .media-count {
    height: 100%;
    padding: 0 12px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border-left: 1px solid var(--border);
    font-size: 11px;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .count-num.active {
    font-weight: 600;
  }

  .count-sep {
    opacity: 0.6;
  }

  .count-label {
    margin-left: 2px;
  }

  .topbar-actions .btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .toolbar {
    height: 34px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    border-bottom: 1px solid var(--border);
    background: var(--bg-panel);
  }

  .search-wrap {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 8px;
    border-right: 1px solid var(--border);
    background: var(--bg-input);
  }

  :global(.search-icon) {
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .search-input {
    width: 100%;
    height: 100%;
    font-size: 12px;
  }

  .filter-group {
    height: 100%;
    flex-shrink: 0;
    display: flex;
  }

  .filter-tab {
    height: 100%;
    padding: 0 14px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 400;
    color: var(--text-muted);
    border-right: 1px solid var(--border);
    transition: background-color 500ms ease-out, color 500ms ease-out;
  }

  .filter-tab:last-child {
    border-right: 0;
  }

  .filter-tab:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
    transition-duration: 0s;
  }

  .filter-tab.active {
    background: var(--bg-active);
    color: var(--text-primary);
  }

  .split-body {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .table-pane {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .table-header,
  .table-row {
    display: grid;
    grid-template-columns: 1fr 76px 140px 86px;
    align-items: center;
    border-bottom: 1px solid var(--border);
    border-left: 2px solid transparent;
  }

  .table-header {
    position: relative;
    height: 30px;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
    background: var(--bg-panel);
  }

  .batch-progress {
    position: absolute;
    left: 0;
    bottom: -1px;
    height: 2px;
    background: var(--accent);
    opacity: 1;
    transition: width 120ms linear, opacity 300ms ease-out;
    pointer-events: none;
    z-index: 2;
  }

  .batch-progress.fading {
    opacity: 0;
  }

  .th-btn {
    height: 100%;
    padding: 0 12px;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    text-align: left;
    color: var(--text-muted);
    transition: background-color 500ms ease-out, color 500ms ease-out;
  }

  .th-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
    transition-duration: 0s;
  }

  .th-btn.sorted {
    color: var(--text-primary);
  }

  .th-btn.right {
    justify-content: flex-end;
  }

  .table-rows {
    flex: 1;
    overflow-y: auto;
    -webkit-user-select: none;
    user-select: none;
  }

  .empty-state {
    padding: 16px 14px;
    font-size: 12px;
  }

  .empty-state.error {
    color: var(--danger);
  }

  .table-row {
    height: 34px;
    cursor: pointer;
    -webkit-user-select: none;
    user-select: none;
    transition: background-color 500ms ease-out, color 500ms ease-out;
  }

  .table-row:hover {
    background: var(--bg-hover);
    transition-duration: 0s;
  }

  .table-row.selected {
    background: var(--accent-muted);
    border-left-color: var(--accent);
  }

  .table-row.selected:hover {
    background: rgba(59, 130, 246, 0.22);
    transition-duration: 0s;
  }

  .table-row.locked {
    background: rgba(245, 158, 11, 0.14);
    border-left-color: #f59e0b;
    cursor: not-allowed;
  }

  .table-row.locked:hover {
    background: rgba(245, 158, 11, 0.18);
    transition-duration: 0s;
  }

  .table-row.fresh {
    background: rgba(34, 197, 94, 0.14);
    border-left-color: var(--success);
  }

  @keyframes row-loaded-flash {
    0% {
      background-color: #2f2f36;
    }
    100% {
      background-color: transparent;
    }
  }

  @keyframes row-selected-flash {
    0% {
      background-color: rgba(59, 130, 246, 0.34);
    }
    100% {
      background-color: var(--accent-muted);
    }
  }

  .table-row.flash {
    animation: row-loaded-flash 600ms ease-out forwards;
  }

  .table-row.selected.flash {
    animation: row-selected-flash 600ms ease-out forwards;
  }

  .col-name,
  .col-type,
  .col-date,
  .col-size {
    padding: 0 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .col-name {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .row-thumb {
    width: 28px;
    height: 20px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-input);
    border: 1px solid var(--border);
    overflow: hidden;
  }

  .row-thumb-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .truncate {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  :global(.row-icon) {
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .col-type,
  .col-date,
  .col-size {
    color: var(--text-secondary);
    font-size: 12px;
  }

  .col-size {
    text-align: right;
  }

  .inspector {
    width: 280px;
    flex-shrink: 0;
    border-left: 1px solid var(--border);
    background: var(--bg-panel);
    display: flex;
    flex-direction: column;
  }

  .inspector-preview {
    height: 190px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: center;
    justify-content: center;
    background: var(--bg-input);
    border-bottom: 1px solid var(--border);
    font-size: 11px;
    overflow: hidden;
  }

  .thumb-img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
  }

  .inspector-actions {
    height: 34px;
    flex-shrink: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    border-bottom: 1px solid var(--border);
    background: var(--bg-panel);
  }

  .inspector-btn {
    height: 100%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
    border-right: 1px solid var(--border);
    transition: background-color 500ms ease-out, color 500ms ease-out;
  }

  .inspector-btn:last-child {
    border-right: 0;
  }

  .inspector-btn:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
    transition-duration: 0s;
  }

  .inspector-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .preview-btn {
    justify-content: space-between;
    padding: 0 12px;
  }

  .btn-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .kbd {
    padding: 0 5px;
    height: 17px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 10px;
    font-weight: 500;
    line-height: 1;
    color: var(--text-primary);
    background: rgba(255, 255, 255, 0.12);
    border: 0;
    border-radius: 3px !important;
  }

  .inspector-props {
    display: flex;
    flex-direction: column;
  }

  .prop-row {
    padding: 8px 12px;
    display: flex;
    justify-content: space-between;
    gap: 10px;
    border-bottom: 1px solid var(--border);
    font-size: 12px;
  }

  .prop-key {
    color: var(--text-muted);
  }

  .prop-val {
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
