<script>
  import { convertFileSrc, invoke } from "@tauri-apps/api/core";
  import MusicNote from "phosphor-svelte/lib/MusicNote";
  import Pause from "phosphor-svelte/lib/Pause";
  import Play from "phosphor-svelte/lib/Play";
  import Scissors from "phosphor-svelte/lib/Scissors";
  import Checkbox from "$lib/Checkbox.svelte";
  import Popup from "$lib/Popup.svelte";
  import { settingsStore, tr } from "$lib/stores/settings.svelte.js";

  let {
    open = false,
    file = null,
    thumb = null,
    onclose = () => {},
    oncut = () => {},
  } = $props();

  let mediaEl = $state(null);
  let canvasEl = $state(null);
  let waveformWrapEl = $state(null);

  let duration = $state(0);
  let currentTime = $state(0);
  let isPlaying = $state(false);
  let playSelectionOnly = $state(false);

  let startTime = $state(0);
  let endTime = $state(0);
  let fadeIn = $state(0);
  let fadeOut = $state(0);
  let reencode = $state(false);
  let overrideOriginal = $state(false);

  let waveform = $state([]);
  let loadingWave = $state(false);
  let cutting = $state(false);
  let errorMsg = $state("");

  let dragTarget = null;
  let canvasWidth = $state(800);
  let canvasHeight = $state(92);

  const PAD_X = 12;

  const mediaUrl = $derived(open && file ? convertFileSrc(file.path) : "");
  const cutDuration = $derived(Math.max(0, endTime - startTime));
  const usesFade = $derived(Number(fadeIn) > 0 || Number(fadeOut) > 0);

  function formatTime(secs) {
    if (!Number.isFinite(secs) || secs < 0) return "00:00.0";
    const mins = Math.floor(secs / 60);
    const rem = secs - mins * 60;
    const whole = Math.floor(rem);
    const tenths = Math.floor((rem - whole) * 10);
    return `${String(mins).padStart(2, "0")}:${String(whole).padStart(2, "0")}.${tenths}`;
  }

  $effect(() => {
    if (!open || !file) return;
    duration = 0;
    currentTime = 0;
    isPlaying = false;
    playSelectionOnly = false;
    startTime = 0;
    endTime = 0;
    fadeIn = 0;
    fadeOut = 0;
    reencode = false;
    overrideOriginal = false;
    waveform = [];
    errorMsg = "";
    cutting = false;

    const targetPath = file.path;
    loadingWave = true;
    invoke("get_audio_waveform", { path: targetPath, samples: 420 })
      .then((peaks) => {
        if (file?.path === targetPath && open) {
          waveform = Array.isArray(peaks) ? peaks : [];
        }
      })
      .catch(() => {
        waveform = [];
      })
      .finally(() => {
        loadingWave = false;
      });
  });

  $effect(() => {
    if (!waveformWrapEl) return;
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        canvasWidth = Math.max(200, Math.floor(entry.contentRect.width));
        canvasHeight = Math.max(64, Math.floor(entry.contentRect.height));
      }
    });
    observer.observe(waveformWrapEl);
    return () => observer.disconnect();
  });

  $effect(() => {
    if (!canvasEl) return;
    const dpr = window.devicePixelRatio || 1;
    const w = canvasWidth;
    const h = canvasHeight;
    canvasEl.width = w * dpr;
    canvasEl.height = h * dpr;

    const ctx = canvasEl.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);

    const isLight = settingsStore.theme === "light";
    // Background
    ctx.fillStyle = isLight ? "#f4f4f7" : "#111114";
    ctx.fillRect(0, 0, w, h);

    const total = duration > 0 ? duration : 1;
    const innerW = Math.max(1, w - PAD_X * 2);
    const startX = PAD_X + (startTime / total) * innerW;
    const endX = PAD_X + (endTime / total) * innerW;
    const playX = PAD_X + (currentTime / total) * innerW;

    // Selected region tint
    ctx.fillStyle = isLight ? "rgba(37, 99, 235, 0.12)" : "rgba(59, 130, 246, 0.12)";
    ctx.fillRect(startX, 0, Math.max(0, endX - startX), h);

    // Waveform bars (thin)
    const midY = h / 2;
    const barCount = waveform.length;
    if (barCount > 0) {
      const step = innerW / barCount;
      const barW = Math.max(1, Math.min(1.4, step * 0.48));
      for (let i = 0; i < barCount; i += 1) {
        const x = PAD_X + i * step;
        const amp = Math.max(0.04, waveform[i]);
        const barH = amp * (h - 16);
        const inside = x >= startX && x <= endX;
        ctx.fillStyle = inside
          ? (isLight ? "#2563eb" : "#60a5fa")
          : (isLight ? "#c2c2cc" : "#3a3a44");
        ctx.fillRect(x, midY - barH / 2, barW, barH);
      }
    } else {
      ctx.strokeStyle = isLight ? "#d4d4dc" : "#2b2b33";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(PAD_X, midY);
      ctx.lineTo(w - PAD_X, midY);
      ctx.stroke();
    }

    // Fade-in / Fade-out visual ramps
    const selW = Math.max(0, endX - startX);
    if (Number(fadeIn) > 0 && selW > 0 && duration > 0) {
      const fiW = Math.min(selW, (Number(fadeIn) / total) * w);
      ctx.fillStyle = isLight ? "rgba(244, 244, 247, 0.65)" : "rgba(17, 17, 20, 0.55)";
      ctx.beginPath();
      ctx.moveTo(startX, 0);
      ctx.lineTo(startX + fiW, 0);
      ctx.lineTo(startX, h);
      ctx.closePath();
      ctx.fill();
    }
    if (Number(fadeOut) > 0 && selW > 0 && duration > 0) {
      const foW = Math.min(selW, (Number(fadeOut) / total) * w);
      ctx.fillStyle = isLight ? "rgba(244, 244, 247, 0.65)" : "rgba(17, 17, 20, 0.55)";
      ctx.beginPath();
      ctx.moveTo(endX, 0);
      ctx.lineTo(endX - foW, 0);
      ctx.lineTo(endX, h);
      ctx.closePath();
      ctx.fill();
    }

    // Start & End handles
    ctx.fillStyle = isLight ? "#2563eb" : "#3b82f6";
    ctx.fillRect(Math.max(0, startX - 1), 0, 2, h);
    ctx.fillRect(Math.min(w - 2, endX - 1), 0, 2, h);
    ctx.fillRect(Math.max(0, startX - 4), 0, 8, 10);
    ctx.fillRect(Math.min(w - 8, endX - 4), h - 10, 8, 10);

    // Playhead
    ctx.fillStyle = isLight ? "#18181b" : "#f4f4f5";
    ctx.fillRect(playX, 0, 1.5, h);
  });

  function handleLoadedMetadata() {
    if (!mediaEl) return;
    duration = Number.isFinite(mediaEl.duration) ? mediaEl.duration : 0;
    startTime = 0;
    endTime = duration;
  }

  function handleTimeUpdate() {
    if (!mediaEl) return;
    currentTime = mediaEl.currentTime;
    if (playSelectionOnly && currentTime >= endTime) {
      mediaEl.pause();
      playSelectionOnly = false;
    }
  }

  function seekTo(secs) {
    if (!mediaEl || duration <= 0) return;
    const clamped = Math.max(0, Math.min(duration, secs));
    mediaEl.currentTime = clamped;
    currentTime = clamped;
  }

  function togglePlay() {
    if (!mediaEl) return;
    playSelectionOnly = false;
    if (mediaEl.paused) {
      void mediaEl.play();
    } else {
      mediaEl.pause();
    }
  }

  function playSelection() {
    if (!mediaEl || duration <= 0) return;
    seekTo(startTime);
    playSelectionOnly = true;
    void mediaEl.play();
  }

  function timeFromClientX(clientX) {
    if (!canvasEl || duration <= 0) return 0;
    const rect = canvasEl.getBoundingClientRect();
    const innerW = Math.max(1, rect.width - PAD_X * 2);
    const ratio = Math.max(0, Math.min(1, (clientX - rect.left - PAD_X) / innerW));
    return ratio * duration;
  }

  function handleCanvasMouseDown(event) {
    if (event.button !== 0 || duration <= 0 || !canvasEl) return;
    event.preventDefault();
    const rect = canvasEl.getBoundingClientRect();
    const innerW = Math.max(1, rect.width - PAD_X * 2);
    const x = event.clientX - rect.left;
    const startX = PAD_X + (startTime / duration) * innerW;
    const endX = PAD_X + (endTime / duration) * innerW;

    if (Math.abs(x - startX) <= 10) {
      dragTarget = "start";
    } else if (Math.abs(x - endX) <= 10) {
      dragTarget = "end";
    } else {
      dragTarget = "playhead";
      seekTo(timeFromClientX(event.clientX));
    }
  }

  function handleWindowMouseMove(event) {
    if (!dragTarget || duration <= 0) return;
    const t = timeFromClientX(event.clientX);
    if (dragTarget === "start") {
      startTime = Math.max(0, Math.min(endTime - 0.1, t));
      seekTo(startTime);
    } else if (dragTarget === "end") {
      endTime = Math.min(duration, Math.max(startTime + 0.1, t));
      seekTo(endTime);
    } else if (dragTarget === "playhead") {
      seekTo(t);
    }
  }

  function handleWindowMouseUp() {
    dragTarget = null;
  }

  async function handleCut(close) {
    if (!file || cutting || cutDuration <= 0.05) return;
    cutting = true;
    errorMsg = "";
    if (mediaEl && !mediaEl.paused) {
      mediaEl.pause();
    }

    try {
      const res = await invoke("cut_media", {
        inputPath: file.path,
        startSecs: startTime,
        endSecs: endTime,
        fadeIn: Math.max(0, Number(fadeIn) || 0),
        fadeOut: Math.max(0, Number(fadeOut) || 0),
        reencode,
        overrideOriginal,
      });
      oncut({ ...res, overrideOriginal });
      close();
    } catch (err) {
      errorMsg = String(err);
    } finally {
      cutting = false;
    }
  }
</script>

<svelte:window onmousemove={handleWindowMouseMove} onmouseup={handleWindowMouseUp} />

<Popup
  {open}
  title={file ? `${tr("Cut", "Cắt")} — ${file.name}` : tr("Cut", "Cắt")}
  width="920px"
  height="84vh"
  onclose={() => !cutting && onclose()}
>
  {#snippet children({ close })}
    {#if file}
      <div class="cut-body">
        <div class="preview-stage">
          {#if file.type === "video"}
            <video
              bind:this={mediaEl}
              class="preview-video"
              src={mediaUrl}
              playsinline
              onloadedmetadata={handleLoadedMetadata}
              ontimeupdate={handleTimeUpdate}
              onplay={() => (isPlaying = true)}
              onpause={() => (isPlaying = false)}
            >
              <track kind="captions" />
            </video>
          {:else}
            <div class="audio-stage">
              <div class="audio-cover">
                {#if thumb}
                  <img src={thumb} alt={file.name} />
                {:else}
                  <MusicNote size={36} class="muted" />
                {/if}
              </div>
              <div class="audio-time mono tabular">
                {formatTime(currentTime)} <span class="muted">/ {formatTime(duration)}</span>
              </div>
              <audio
                bind:this={mediaEl}
                src={mediaUrl}
                onloadedmetadata={handleLoadedMetadata}
                ontimeupdate={handleTimeUpdate}
                onplay={() => (isPlaying = true)}
                onpause={() => (isPlaying = false)}
              ></audio>
            </div>
          {/if}
        </div>

        <div class="transport-bar">
          <div class="transport-left">
            <button type="button" class="tool-btn" onclick={togglePlay}>
              {#if isPlaying}
                <Pause size={13} weight="fill" />
                <span>{tr("Pause", "Tạm dừng")}</span>
              {:else}
                <Play size={13} weight="fill" />
                <span>{tr("Play", "Phát")}</span>
              {/if}
            </button>
            <button type="button" class="tool-btn" onclick={playSelection} disabled={duration <= 0}>
              <Play size={13} />
              <span>{tr("Play Selection", "Phát đoạn chọn")}</span>
            </button>
            <span class="time-readout mono tabular">
              {formatTime(currentTime)} / {formatTime(duration)}
            </span>
          </div>
          <div class="transport-right">
            <button
              type="button"
              class="tool-btn"
              disabled={duration <= 0}
              onclick={() => (startTime = Math.max(0, Math.min(endTime - 0.1, currentTime)))}
            >
              {tr("Set Start", "Đặt đầu")}
            </button>
            <button
              type="button"
              class="tool-btn"
              disabled={duration <= 0}
              onclick={() => (endTime = Math.min(duration, Math.max(startTime + 0.1, currentTime)))}
            >
              {tr("Set End", "Đặt cuối")}
            </button>
          </div>
        </div>

        <div class="waveform-wrap" bind:this={waveformWrapEl}>
          <canvas
            bind:this={canvasEl}
            class="waveform-canvas"
            onmousedown={handleCanvasMouseDown}
          ></canvas>
          {#if loadingWave}
            <span class="wave-badge mono">{tr("Loading waveform...", "Đang tải sóng âm...")}</span>
          {/if}
        </div>

        <div class="options-bar">
          <div class="range-readout mono tabular">
            <span>{tr("Start", "Đầu")}: <strong>{formatTime(startTime)}</strong></span>
            <span>{tr("End", "Cuối")}: <strong>{formatTime(endTime)}</strong></span>
            <span>{tr("Length", "Độ dài")}: <strong>{formatTime(cutDuration)}</strong></span>
          </div>

          <div class="fade-controls">
            <label class="fade-field">
              <span>Fade In (s)</span>
              <input
                class="field-input mono fade-input"
                type="number"
                min="0"
                max="30"
                step="0.5"
                bind:value={fadeIn}
              />
            </label>
            <label class="fade-field">
              <span>Fade Out (s)</span>
              <input
                class="field-input mono fade-input"
                type="number"
                min="0"
                max="30"
                step="0.5"
                bind:value={fadeOut}
              />
            </label>
            <Checkbox bind:checked={reencode} label={tr("Frame-accurate (re-encode)", "Cắt chính xác (re-encode)")} />
            <Checkbox bind:checked={overrideOriginal} label={tr("Override original file", "Ghi đè file gốc")} />
          </div>
        </div>

        <div class="cut-footer">
          <div class="footer-note">
            {#if errorMsg}
              <span class="err-text">{errorMsg}</span>
            {:else if reencode}
              <span class="muted">{tr("Frame-accurate cut (re-encoding video & audio).", "Cắt chính xác từng frame (re-encode hình & tiếng).")}</span>
            {:else if usesFade}
              <span class="muted">{tr("Audio fade active — video stream copied (keyframe-aligned), audio re-encoded.", "Đang bật fade âm thanh — copy luồng hình, re-encode âm thanh.")}</span>
            {:else}
              <span class="muted">{tr("Fast lossless cut (-c copy, snaps to nearest keyframe).", "Cắt nhanh giữ nguyên chất lượng (-c copy theo keyframe).")}</span>
            {/if}
          </div>
          <div class="footer-actions">
            <button type="button" class="btn" disabled={cutting} onclick={close}>{tr("Cancel", "Hủy")}</button>
            <button
              type="button"
              class="btn primary"
              disabled={cutting || duration <= 0 || cutDuration <= 0.05}
              onclick={() => handleCut(close)}
            >
              <Scissors size={14} />
              <span>{cutting ? tr("Cutting...", "Đang cắt...") : tr("Cut Media", "Cắt Media")}</span>
            </button>
          </div>
        </div>
      </div>
    {/if}
  {/snippet}
</Popup>

<style>
  .cut-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .preview-stage {
    flex: 1;
    min-height: 180px;
    background: var(--bg-stage);
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }

  .preview-video {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
  }

  .audio-stage {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    padding: 20px;
  }

  .audio-cover {
    width: 132px;
    height: 132px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    overflow: hidden;
  }

  .audio-cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .audio-time {
    font-size: 16px;
    color: var(--text-primary);
  }

  .transport-bar {
    height: 36px;
    padding: 0 12px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--bg-surface);
    border-top: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
  }

  .transport-left,
  .transport-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .tool-btn {
    height: 24px;
    padding: 0 9px;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--text-secondary);
    background: var(--bg-panel);
    border: 1px solid var(--border);
    transition: background-color 300ms ease-out, color 300ms ease-out;
  }

  .tool-btn:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
    border-color: var(--border-strong);
    transition-duration: 0s;
  }

  .tool-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .time-readout {
    margin-left: 6px;
    font-size: 11px;
    color: var(--text-secondary);
  }

  .waveform-wrap {
    position: relative;
    height: 92px;
    flex-shrink: 0;
    background: var(--bg-waveform);
    border-bottom: 1px solid var(--border);
  }

  .waveform-canvas {
    width: 100%;
    height: 100%;
    display: block;
    cursor: crosshair;
  }

  .wave-badge {
    position: absolute;
    right: 10px;
    top: 8px;
    padding: 2px 6px;
    font-size: 10px;
    color: var(--text-muted);
    background: var(--bg-wave-badge);
    border: 1px solid var(--border);
  }

  .options-bar {
    padding: 10px 14px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 12px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
  }

  .range-readout {
    display: flex;
    align-items: center;
    gap: 14px;
    font-size: 11px;
    color: var(--text-muted);
  }

  .range-readout strong {
    color: var(--text-primary);
    font-weight: 600;
  }

  .fade-controls {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .fade-field {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--text-muted);
  }

  .fade-input {
    width: 68px;
    padding: 4px 7px;
    font-size: 11px;
  }

  .cut-footer {
    height: 40px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--bg-panel);
  }

  .footer-note {
    padding: 0 14px;
    font-size: 11px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .footer-actions {
    height: 100%;
    display: flex;
  }

  .cut-footer .btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .err-text {
    color: var(--danger);
  }

  .muted {
    color: var(--text-muted);
  }
</style>
