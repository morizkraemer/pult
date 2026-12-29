<script lang="ts">
  // The Command keys pop-up (canvas https://claude.ai/artifact/HwRGxo5oyZnLMoZ1c1ypQt,
  // boards K1-K3). Opens from Keys on the command line. Not modal.
  // Number pad fixed on the right; left side = Keys or Options page, keys in
  // sections (objects, functions, modes) so they are found by place.
  import CmdKey from './CmdKey.svelte';
  import { keysPopup as kp, POPUP_PAGES, POPUP_PAD, LONG, type Section } from '../lib/keysPopup.svelte';
  import Icon from './Icon.svelte';

  let vw = $state(1440), vh = $state(900);
  // L: full names; M: shorter keys; S (phone): Numbers / Keys / Options pages.
  const size = $derived(vw >= 1100 && vh >= 700 ? 'L' : vw >= 640 ? 'M' : 'S');
  const DIM = { L: { w: 760, h: 340 }, M: { w: 580, h: 300 }, S: { w: 0, h: 320 } } as const;
  const w = $derived(size === 'S' ? vw - 8 : Math.min(DIM[size].w, vw - 12));
  // A short window gets a shorter pop-up that still fits above the command line
  // (keys shrink with it), down to 220 px; never off the top of the screen.
  let anchor = $state(0); // px from the window bottom to just above the command line
  const docked = $derived(kp.x === null || kp.y === null || size === 'S');
  const h = $derived(Math.min(DIM[size].h, vh - 8, Math.max(220, docked ? vh - anchor - 4 : vh)));
  // A phone shows the pad as a page, opening on it; elsewhere it's always there.
  $effect(() => {
    if (size === 'S' && kp.page === 'keys' && !seenS) { kp.page = 'num'; seenS = true; }
    if (size !== 'S' && kp.page === 'num') kp.page = 'keys';
  });
  let seenS = false;
  const tabs = $derived(size === 'S'
    ? [['num', 'Numbers'], ['keys', 'Keys'], ['options', 'Options']] as const
    : [['keys', 'Keys'], ['options', 'Options']] as const);
  const sections = $derived<Section[]>(kp.page === 'options' ? POPUP_PAGES.options : POPUP_PAGES.keys);
  const name = (l: string) => (size !== 'M' ? LONG[l] ?? l : l); // M keys are too narrow for long names

  // Docked: right edge, just above the command line (or the bottom bars).
  $effect(() => {
    if (!kp.open) return;
    const place = () => {
      // Our own marker: a bare .cl also matches the Selection grid's centre lines,
      // which put the pop-up at the top of the screen (Moriz, 10 Dec).
      const cl = document.querySelector('[data-cmdline-bar]') ?? document.querySelector('.app > :last-child');
      anchor = cl ? innerHeight - cl.getBoundingClientRect().top + 6 : 6;
    };
    place();
    const t = setInterval(place, 500); // bars come and go (keyboard dock, encoder bar)
    return () => clearInterval(t);
  });
  const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
  const pos = $derived(docked
    ? `right: ${size === 'S' ? 4 : 6}px; bottom: ${clamp(anchor, 4, vh - h - 4)}px;`
    : `left: ${clamp(kp.x ?? 0, 0, vw - w)}px; top: ${clamp(kp.y ?? 0, 0, vh - h)}px;`);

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

{#snippet pad()}
  <div class="grid pad">{#each POPUP_PAD as l}<CmdKey {l} cls={l === 'Please' ? 'wide' : ''} />{/each}</div>
{/snippet}
{#snippet left()}
  <div class="left">
    {#each sections as s (s.name)}
      <div class="grid" aria-label={s.name}>{#each s.keys as l}<CmdKey {l} text={name(l)} cls={s.name === 'Objects' ? 'obj' : ''} />{/each}</div>
    {/each}
  </div>
{/snippet}

{#if kp.open}
  <div class="kpop {size}" bind:this={el} style="{pos} width: {w}px; height: {h}px;" role="dialog" aria-label="Command keys">
    <div class="tb" role="toolbar" tabindex="-1" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
      {#if size !== 'S'}<span class="t">Command keys</span>{/if}
      <div class="tabs" role="tablist">
        {#each tabs as [id, label]}
          <button type="button" role="tab" class="tab" class:on={kp.page === id} aria-selected={kp.page === id} onclick={() => (kp.page = id)}>{label}</button>
        {/each}
      </div>
      <span style="flex:1"></span>
      {#if kp.x !== null && size !== 'S'}<button type="button" class="b" title="Back above the command line" onclick={() => kp.dock()}>Dock</button>{/if}
      <button type="button" class="b x" aria-label="Close" onclick={() => kp.close()}><Icon n="close" /></button>
    </div>
    <div class="body">
      {#if size === 'S'}
        {#if kp.page === 'num'}{@render pad()}{:else}{@render left()}{/if}
      {:else}
        {@render left()}{@render pad()}
      {/if}
    </div>
  </div>
{/if}

<style>
  .kpop { position: fixed; z-index: 38; display: flex; flex-direction: column; background: #0d0d0d; border: 1px solid #3a3a3a; border-radius: 4px;
    box-shadow: 0 10px 40px rgba(0, 0, 0, .7); overflow: hidden; }
  .tb { height: 34px; flex: none; display: flex; align-items: center; gap: 10px; padding: 0 3px 0 10px; background: #1a1a1a; border-bottom: 1px solid #2c2c2c;
    cursor: grab; touch-action: none; user-select: none; }
  .S .tb { cursor: default; padding-left: 3px; }
  .t { font-size: 13px; font-weight: 700; color: #fff; }
  .tabs { display: flex; gap: 2px; }
  .tab { height: 28px; min-width: 76px; padding: 0 12px; background: #151515; border: 1px solid #2e2e2e; border-radius: 2px; color: var(--dim); font-size: 12px; }
  .tab.on { color: var(--sel); border-color: #4a4a4a; background: #222; }
  .b { height: 28px; padding: 0 10px; background: #222; border: 1px solid #3a3a3a; border-radius: 2px; color: #bbb; font-size: 11px; }
  .x { width: 34px; padding: 0; font-size: 12px; }
  /* Every key is one sixth of the body's height (the pad's six rows), so
     both sides line up and sections are told apart by the 10 px gap. */
  .body { flex: 1; min-height: 0; display: flex; gap: 10px; padding: 4px; container-type: size; --kh: calc((100cqh - 8px - 10px) / 6); }
  .left { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 10px; }
  .grid { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); grid-auto-rows: var(--kh); gap: 2px; }
  .pad { flex: 1; min-width: 0; }
  .S .pad, .S .left { flex: 1; }
  .pad :global(.wide) { grid-column: span 5; }
  .M :global(.k:not(.num)) { font-size: 11px; padding: 0; }
</style>
