<script lang="ts">
  // The Command keys pop-up (canvas https://claude.ai/artifact/HwRGxo5oyZnLMoZ1c1ypQt): the same keys as the Command keys window, laid out like a
  // console command section. Opens from Keys on the command line. Not modal.
  import CommandKeys from './CommandKeys.svelte';
  import { keysPopup as kp } from '../lib/keysPopup.svelte';

  let vw = $state(1440), vh = $state(900);
  // L: commands 7 wide + number pad; M: 6 wide; S (phone): pages, full width.
  const size = $derived(vw >= 1100 && vh >= 700 ? 'L' : vw >= 640 ? 'M' : 'S');
  const DIM = { L: { w: 760, h: 340 }, M: { w: 580, h: 300 }, S: { w: 0, h: 320 } } as const;
  const w = $derived(size === 'S' ? vw - 8 : DIM[size].w);
  const h = $derived(DIM[size].h);

  // Docked: right edge, just above the command line (or the bottom bars).
  let anchor = $state(0);
  $effect(() => {
    if (!kp.open) return;
    const place = () => {
      const cl = document.querySelector('.cl') ?? document.querySelector('.app > :last-child');
      anchor = cl ? innerHeight - cl.getBoundingClientRect().top + 6 : 6;
    };
    place();
    const t = setInterval(place, 500); // bars come and go (keyboard dock, encoder bar)
    return () => clearInterval(t);
  });
  const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
  const pos = $derived(kp.x === null || kp.y === null || size === 'S'
    ? `right: ${size === 'S' ? 4 : 6}px; bottom: ${anchor}px;`
    : `left: ${clamp(kp.x, 0, vw - w)}px; top: ${clamp(kp.y, 0, vh - h)}px;`);

  // Drag by the title bar.
  let drag: { dx: number; dy: number } | null = null;
  let el = $state<HTMLElement>();
  function down(e: PointerEvent) {
    if (size === 'S' || (e.target as HTMLElement).closest('button')) return;
    const r = el!.getBoundingClientRect();
    drag = { dx: e.clientX - r.left, dy: e.clientY - r.top };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) { if (drag) kp.moveTo(e.clientX - drag.dx, e.clientY - drag.dy); }
  const up = () => (drag = null);
</script>

<svelte:window bind:innerWidth={vw} bind:innerHeight={vh} />

{#if kp.open}
  <div class="kpop {size}" bind:this={el} style="{pos} width: {w}px; height: {h}px;" role="dialog" aria-label="Command keys">
    <div class="tb" role="toolbar" tabindex="-1" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
      <span class="t">Command keys</span>
      <span style="flex:1"></span>
      {#if kp.x !== null && size !== 'S'}<button type="button" class="b" title="Back above the command line" onclick={() => kp.dock()}>Dock</button>{/if}
      <button type="button" class="b x" aria-label="Close" onclick={() => kp.close()}>✕</button>
    </div>
    <div class="body">
      {#if size === 'S'}<CommandKeys fill start="num" />{:else}<CommandKeys fill blocks cmdCols={size === 'L' ? 7 : 6} />{/if}
    </div>
  </div>
{/if}

<style>
  .kpop { position: fixed; z-index: 38; display: flex; flex-direction: column; background: #0d0d0d; border: 1px solid #3a3a3a; border-radius: 4px;
    box-shadow: 0 10px 40px rgba(0, 0, 0, .7); overflow: hidden; }
  .tb { height: 30px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 3px 0 10px; background: #1a1a1a; border-bottom: 1px solid #2c2c2c;
    cursor: grab; touch-action: none; user-select: none; }
  .S .tb { cursor: default; }
  .t { font-size: 13px; font-weight: 700; color: #fff; }
  .b { height: 24px; padding: 0 10px; background: #222; border: 1px solid #3a3a3a; border-radius: 2px; color: #bbb; font-size: 11px; }
  .x { width: 30px; padding: 0; font-size: 12px; }
  .body { flex: 1; min-height: 0; }
</style>
