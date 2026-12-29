<script>
  import ArrowClockwise from "phosphor-svelte/lib/ArrowClockwise";
  import CheckCircle from "phosphor-svelte/lib/CheckCircle";
  import Clock from "phosphor-svelte/lib/Clock";
  import Play from "phosphor-svelte/lib/Play";
  import Prohibit from "phosphor-svelte/lib/Prohibit";
  import Queue from "phosphor-svelte/lib/Queue";
  import SpinnerGap from "phosphor-svelte/lib/SpinnerGap";
  import Stop from "phosphor-svelte/lib/Stop";
  import Trash from "phosphor-svelte/lib/Trash";
  import WarningCircle from "phosphor-svelte/lib/WarningCircle";
  import X from "phosphor-svelte/lib/X";
  import { queueStore } from "$lib/stores/queue.svelte.js";
  import { settingsStore, tr } from "$lib/stores/settings.svelte.js";
</script>

<header class="topbar">
  <div class="topbar-title">
    <Queue size={15} />
    <span>{tr("Queue", "Hàng đợi")}</span>
    <span class="worker-pill mono">
      {queueStore.runningCount}/{settingsStore.workers} {tr("workers", "luồng")}
    </span>
  </div>
  <div class="topbar-actions">
    <button
      class="btn"
      disabled={!queueStore.hasFinished}
      onclick={() => queueStore.clearCompleted()}
    >
      <Trash size={14} />
      <span>{tr("Clear Finished", "Xóa đã xong")}</span>
    </button>
    {#if queueStore.activeCount > 0}
      <button class="btn danger" onclick={() => queueStore.cancelAll()}>
        <Prohibit size={14} />
        <span>{tr("Cancel All", "Hủy tất cả")}</span>
      </button>
    {/if}
    {#if queueStore.isRunning}
      <button class="btn" onclick={() => queueStore.stopAll()}>
        <Stop size={14} weight="fill" />
        <span>{tr("Pause", "Tạm dừng")}</span>
      </button>
    {:else}
      <button
        class="btn primary"
        disabled={queueStore.pendingCount === 0}
        onclick={() => queueStore.start()}
      >
        <Play size={14} weight="fill" />
        <span>{tr("Start Queue", "Chạy hàng đợi")}</span>
      </button>
    {/if}
  </div>
</header>

<div class="queue-list">
  <div class="queue-header">
    <div class="q-file">{tr("Source", "Nguồn")}</div>
    <div class="q-preset">Preset</div>
    <div class="q-status">{tr("Status", "Trạng thái")}</div>
    <div class="q-speed">{tr("Speed", "Tốc độ")}</div>
    <div class="q-eta">ETA</div>
    <div class="q-actions">{tr("Actions", "Thao tác")}</div>
  </div>

  <div class="queue-rows">
    {#if queueStore.jobs.length === 0}
      <div class="empty-state">
        {tr(
          "Queue is empty. Select media in Explorer and click Next Step to add jobs.",
          "Hàng đợi trống. Chọn media ở Explorer rồi bấm Tiếp tục để thêm tác vụ."
        )}
      </div>
    {:else}
      {#each queueStore.jobs as job (job.id)}
        <div class="queue-row" title={job.error || job.inputPath}>
          <div class="q-file mono" title={job.inputPath}>{job.fileName}</div>
          <div class="q-preset" title={job.args}>{job.presetName}</div>
          <div class="q-status mono tabular">
            {#if job.status === "running"}
              <SpinnerGap size={13} class="icon-accent spin" />
              <span>{tr(`RUNNING (${job.progress}%)`, `ĐANG CHẠY (${job.progress}%)`)}</span>
            {:else if job.status === "completed"}
              <CheckCircle size={13} weight="fill" class="icon-ok" />
              <span>{tr("DONE", "XONG")}</span>
            {:else if job.status === "interrupted"}
              <Prohibit size={13} class="icon-warn" />
              <span>{tr("INTERRUPTED", "ĐÃ DỪNG")}</span>
            {:else if job.status === "failed"}
              <WarningCircle size={13} weight="fill" class="icon-err" />
              <span class="err-text">{tr("FAILED", "LỖI")}</span>
            {:else}
              <Clock size={13} class="muted" />
              <span>{tr("PENDING", "CHỜ")}</span>
            {/if}
          </div>
          <div class="q-speed mono tabular">{job.speed}</div>
          <div class="q-eta mono tabular">{job.eta}</div>
          <div class="q-actions">
            {#if job.status === "running" || job.status === "pending"}
              <button
                class="row-btn warn"
                title={tr("Interrupt", "Dừng")}
                onclick={() => queueStore.interruptJob(job.id)}
              >
                <Stop size={13} weight="fill" />
              </button>
            {:else}
              {#if job.status === "failed" || job.status === "interrupted"}
                <button
                  class="row-btn"
                  title={tr("Retry", "Thử lại")}
                  onclick={() => queueStore.retryJob(job.id)}
                >
                  <ArrowClockwise size={13} />
                </button>
              {/if}
              <button
                class="row-btn"
                title={tr("Remove", "Xóa")}
                onclick={() => queueStore.removeJob(job.id)}
              >
                <X size={13} />
              </button>
            {/if}
          </div>
          {#if job.status === "running"}
            <div class="row-progress" style:width={`${job.progress}%`}></div>
          {/if}
        </div>
      {/each}
    {/if}
  </div>
</div>

<style>
  .worker-pill {
    margin-left: 6px;
    padding: 2px 7px;
    font-size: 11px;
    font-weight: 500;
    color: var(--text-muted);
    background: var(--bg-surface);
    border: 1px solid var(--border);
  }

  .topbar-actions .btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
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

  .queue-list {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .queue-header,
  .queue-row {
    display: grid;
    grid-template-columns: 1fr 190px 160px 76px 76px 76px;
    align-items: center;
    border-bottom: 1px solid var(--border);
  }

  .queue-header {
    height: 30px;
    flex-shrink: 0;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
    background: var(--bg-panel);
  }

  .queue-rows {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }

  .queue-row {
    position: relative;
    height: 36px;
    background: var(--bg-panel);
    transition: background-color 300ms ease-out, color 300ms ease-out;
  }

  .queue-row:hover {
    background: var(--bg-hover);
    transition-duration: 0s;
  }

  .queue-header > div,
  .queue-row > div:not(.row-progress) {
    padding: 0 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .q-preset {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .q-status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--text-secondary);
  }

  .q-speed,
  .q-eta {
    font-size: 12px;
    color: var(--text-muted);
    text-align: right;
  }

  .q-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
  }

  .row-btn {
    width: 24px;
    height: 24px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
    border: 1px solid var(--border);
    background: var(--bg-surface);
    transition: background-color 300ms ease-out, color 300ms ease-out;
  }

  .row-btn:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
    border-color: var(--border-strong);
    transition-duration: 0s;
  }

  .row-btn.warn:hover {
    color: var(--danger);
    border-color: var(--danger);
  }

  .row-progress {
    position: absolute;
    left: 0;
    bottom: -1px;
    height: 2px;
    background: var(--accent);
    transition: width 150ms linear;
    pointer-events: none;
  }

  .empty-state {
    padding: 28px 16px;
    font-size: 12px;
    color: var(--text-muted);
    text-align: center;
  }

  :global(.icon-accent) {
    color: var(--accent);
  }

  :global(.icon-ok) {
    color: var(--success);
  }

  :global(.icon-warn) {
    color: var(--warning-strong);
  }

  :global(.icon-err),
  .err-text {
    color: var(--danger);
  }

  :global(.spin) {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from {
      transform: rotate(0deg);
    }
    to {
      transform: rotate(360deg);
    }
  }

  :global(.muted) {
    color: var(--text-muted);
  }
</style>
