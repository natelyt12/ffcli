<script>
  import { onMount } from "svelte";
  import { settingsStore } from "$lib/stores/settings.svelte.js";

  let { active = false } = $props();
  let canvasEl = $state(null);

  onMount(() => {
    if (!canvasEl) return;
    const ctx = canvasEl.getContext("2d");
    if (!ctx) return;

    let rafId = 0;
    let width = 220;
    let height = 40;
    let dpr = window.devicePixelRatio || 1;
    let lastTs = performance.now();
    let t = 0;

    const resize = () => {
      const rect = canvasEl.getBoundingClientRect();
      width = Math.max(1, Math.floor(rect.width));
      height = Math.max(1, Math.floor(rect.height));
      dpr = window.devicePixelRatio || 1;
      canvasEl.width = width * dpr;
      canvasEl.height = height * dpr;
    };

    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(canvasEl);

    const draw = (now) => {
      const dt = Math.min(0.05, (now - lastTs) / 1000);
      lastTs = now;
      const speedMult = active ? 1.55 : 1.0;
      t += dt * speedMult;

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, width, height);

      const spacing = 8;
      const slant = 28;
      const count = Math.ceil((width + slant) / spacing) + 5;

      ctx.lineWidth = 1;

      // Forward diagonals (/) with a long, sweeping sine wavelength
      for (let i = -2; i < count; i += 1) {
        const baseX = i * spacing - slant * 0.5;
        const phase = t * 0.95 + i * 0.14;
        const stagger =
          Math.sin(phase) * 9 +
          Math.sin(t * 0.42 - i * 0.08) * 4;
        const x = baseX + stagger;

        const isLight = settingsStore.theme === "light";
        const isAccent = ((i % 5) + 5) % 5 === 0;
        const waveAlpha = (isLight ? 0.045 : 0.03) + (isLight ? 0.05 : 0.035) * (0.5 + 0.5 * Math.sin(phase));
        ctx.strokeStyle = isAccent
          ? `rgba(${isLight ? "37, 99, 235" : "59, 130, 246"}, ${(active ? 0.22 : 0.12) + waveAlpha * 0.5})`
          : `rgba(${isLight ? "24, 24, 27" : "228, 228, 231"}, ${waveAlpha})`;

        ctx.beginPath();
        ctx.moveTo(x, height + 2);
        ctx.lineTo(x + slant, -2);
        ctx.stroke();
      }

      rafId = requestAnimationFrame(draw);
    };

    rafId = requestAnimationFrame(draw);
    return () => {
      cancelAnimationFrame(rafId);
      observer.disconnect();
    };
  });
</script>

<canvas bind:this={canvasEl} class="brand-canvas" aria-hidden="true"></canvas>

<style>
  .brand-canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    z-index: 0;
  }
</style>
