<script>
  import X from "phosphor-svelte/lib/X";

  let {
    open = false,
    title = "",
    width = "440px",
    height = "",
    onclose = () => {},
    children,
  } = $props();

  let backdropDown = false;

  function close() {
    onclose();
  }

  function handleKeydown(event) {
    if (open && event.key === "Escape") {
      close();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if open}
  <div
    class="backdrop"
    role="presentation"
    onmousedown={(e) => (backdropDown = e.target === e.currentTarget)}
    onclick={(e) => {
      if (backdropDown && e.target === e.currentTarget) close();
      backdropDown = false;
    }}
  >
    <div
      class="dialog"
      style:width={width}
      style:height={height || undefined}
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <div class="dialog-header">
        <span class="dialog-title">{title}</span>
        <button class="close-btn" onclick={close} aria-label="Close">
          <X size={14} />
        </button>
      </div>
      <div class="dialog-body">
        {@render children?.({ close })}
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 100;
    background: rgba(0, 0, 0, 0.65);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }

  .dialog {
    max-width: 100%;
    max-height: calc(100vh - 32px);
    display: flex;
    flex-direction: column;
    background: var(--bg-panel);
    border: 1px solid var(--border-strong);
  }

  .dialog-header {
    height: 36px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-bottom: 1px solid var(--border);
    background: var(--bg-surface);
  }

  .dialog-title {
    padding: 0 12px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .close-btn {
    width: 36px;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-secondary);
    border-left: 1px solid var(--border);
    transition: background-color 500ms ease-out, color 500ms ease-out;
  }

  .close-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
    transition-duration: 0s;
  }

  .dialog-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow-y: auto;
  }
</style>
