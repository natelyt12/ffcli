<script>
  import ArrowClockwise from "phosphor-svelte/lib/ArrowClockwise";
  import WarningCircle from "phosphor-svelte/lib/WarningCircle";
  import { tr } from "$lib/stores/settings.svelte.js";

  let {
    checking = false,
    onrecheck = () => {},
  } = $props();
</script>

<div class="gate-screen">
  <div class="gate-content">
    <div class="gate-title-row">
      <WarningCircle size={20} class="icon-err" />
      <h1>{tr("FFmpeg not found", "Không tìm thấy FFmpeg")}</h1>
    </div>

    <p class="gate-desc">
      {tr(
        "ffcli requires FFmpeg and FFprobe in your system PATH to inspect, cut, and convert media files.",
        "ffcli cần có FFmpeg và FFprobe trong PATH hệ thống để đọc thông số, cắt và chuyển đổi media."
      )}
    </p>

    <div class="install-box">
      <div class="install-row">
        <span class="os-tag mono">Windows</span>
        <code class="cmd mono">winget install Gyan.FFmpeg</code>
      </div>
      <div class="install-row">
        <span class="os-tag mono">Fedora</span>
        <code class="cmd mono">sudo dnf install ffmpeg</code>
      </div>
      <div class="install-row">
        <span class="os-tag mono">Ubuntu / Debian</span>
        <code class="cmd mono">sudo apt install ffmpeg</code>
      </div>
    </div>

    <p class="path-note">
      {tr(
        'Windows manual install: extract FFmpeg, search "Environment Variables" in Start, add its bin folder (e.g. C:\\ffmpeg\\bin) to Path, then reopen ffcli.',
        'Nếu cài thủ công trên Windows: giải nén FFmpeg, mở "Environment Variables" từ Start, thêm thư mục bin (vd. C:\\ffmpeg\\bin) vào Path rồi mở lại ffcli.'
      )}
    </p>

    <div class="gate-actions">
      <button type="button" class="btn primary" disabled={checking} onclick={onrecheck}>
        <ArrowClockwise size={14} />
        <span>{checking ? tr("Checking...", "Đang kiểm tra...") : tr("Recheck PATH", "Kiểm tra lại")}</span>
      </button>
    </div>
  </div>
</div>

<style>
  .gate-screen {
    position: fixed;
    inset: 0;
    z-index: 200;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    background: var(--bg-backdrop);
  }

  .gate-content {
    width: 500px;
    max-width: 100%;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .gate-title-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .gate-title-row h1 {
    margin: 0;
    font-size: 17px;
    font-weight: 600;
    color: var(--text-primary);
  }

  :global(.icon-err) {
    color: var(--danger);
    flex-shrink: 0;
  }

  .gate-desc {
    margin: 0;
    font-size: 13px;
    line-height: 1.55;
    color: var(--text-secondary);
  }

  .install-box {
    border: 1px solid var(--border);
    background: var(--bg-panel);
    display: flex;
    flex-direction: column;
  }

  .install-row {
    padding: 9px 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    border-bottom: 1px solid var(--border);
  }

  .install-row:last-child {
    border-bottom: 0;
  }

  .os-tag {
    font-size: 11px;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .cmd {
    font-size: 12px;
    color: var(--text-primary);
    -webkit-user-select: text;
    user-select: text;
  }

  .path-note {
    margin: 0;
    font-size: 11px;
    line-height: 1.5;
    color: var(--text-muted);
  }

  .gate-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 2px;
  }

  .gate-actions .btn {
    height: 32px;
    border: 1px solid var(--border);
  }
</style>
