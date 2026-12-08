<script>
  import Check from "phosphor-svelte/lib/Check";

  let {
    checked = $bindable(false),
    label = "",
    disabled = false,
    onchange = undefined,
  } = $props();
</script>

<label class="checkbox-wrap" class:disabled>
  <input
    class="sr-only"
    type="checkbox"
    bind:checked
    {disabled}
    onchange={(e) => onchange?.(e.currentTarget.checked)}
  />
  <span class="checkbox-box" class:checked>
    {#if checked}
      <Check size={11} weight="bold" />
    {/if}
  </span>
  {#if label}
    <span class="checkbox-label">{label}</span>
  {/if}
</label>

<style>
  .checkbox-wrap {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    user-select: none;
  }

  .checkbox-wrap.disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  .checkbox-box {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-input);
    border: 1px solid var(--border-strong);
    color: #fff;
    transition: border-color 500ms ease-out;
  }

  .checkbox-wrap:hover .checkbox-box:not(.checked) {
    border-color: var(--text-muted);
    background: var(--bg-hover);
    transition-duration: 0s;
  }

  .sr-only:focus-visible + .checkbox-box {
    border-color: var(--accent);
    outline: 1px solid var(--accent);
    outline-offset: 1px;
  }

  .checkbox-box.checked {
    background: var(--accent);
    border-color: var(--accent);
  }

  .checkbox-label {
    font-size: 12px;
    color: var(--text-secondary);
    transition: color 500ms ease-out;
  }

  .checkbox-wrap:hover .checkbox-label {
    color: var(--text-primary);
    transition-duration: 0s;
  }
</style>
