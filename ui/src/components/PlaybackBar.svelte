<script lang="ts">
  // The playback bar along the bottom of a screen: the page selector, the
  // surface chosen for this screen (Screen settings: Playback bar surface,
  // Display, Height in rows) and B.O. Auto shows faders, dials and keys
  // when the bar is tall enough for them, else slim labels.
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { pickSurface, surfaceGrid } from '../lib/controllers';
  import PageSelector from './PageSelector.svelte';
  import SurfaceView from './SurfaceView.svelte';
  import ExecSetupToggle from './ExecSetupToggle.svelte';

  let { fill = false }: { fill?: boolean } = $props();
  const bars = $derived(screens.screen.bars);
  let fillH = $state(0);
  const surface = $derived(pickSurface(engine.show, bars.playbackSurface));
  const rows = $derived(bars.playbackRows ?? 1);
  const height = $derived(fill ? fillH : rows * 64);
  const NEED = { fader: 170, knob: 72, key: 36 } as const;
  const needs = $derived(surface ? surfaceGrid(surface).rowKind.reduce((n, k) => n + NEED[k], 6) : 0);
  const display = $derived(bars.playbackDisplay && bars.playbackDisplay !== 'auto' ? bars.playbackDisplay : height >= needs ? 'controls' : 'labels');
</script>

<section class="pbar" class:fill aria-label="Playback bar" style={fill ? '' : `height:${height}px`} bind:clientHeight={fillH}>
  <!-- Setup sits over the page column (Moriz, 17 Dec); the right column is only for B.O. -->
  <div class="pg" class:short={height < 100}><div class="gs"><ExecSetupToggle size="fill" /></div><div class="ps"><PageSelector size="tile" /></div></div>
  <div class="lb">
    {#if surface}<SurfaceView {surface} {display} narrow />
    {:else}<span class="dim none">No surface: build one in Menu, Surfaces, and pick it in this screen's settings.</span>{/if}
  </div>
  {#if bars.grandMaster !== false}<div class="rt"><button type="button" class="tile c bo" class:on={engine.snap?.state.blackout} onclick={() => engine.fire({ cmd: 'blackout', on: !engine.snap?.state.blackout })}>B.O.</button></div>{/if}
</section>

<style>
  .pbar { flex: none; display: flex; gap: 2px; }
  .pbar.fill { flex: 1; min-height: 0; }
  .pg { width: 84px; flex: none; display: flex; flex-direction: column; gap: 2px; }
  .ps { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .ps > :global(*) { flex: 1; min-height: 0; }
  .gs > :global(*) { width: 100%; }
  /* Setup as tall as the page arrows (Moriz: too small at 24 px). */
  .pg .gs { height: clamp(28px, 30%, 48px); }
  /* One row: no room above the page tile, so Setup stands beside it. */
  .pg.short { width: 124px; flex-direction: row; }
  .pg.short .gs { width: 38px; height: auto; }
  .pg.short .ps { flex: 1; min-width: 0; }
  .lb { flex: 1; min-width: 0; min-height: 0; }
  .lb :global(.sv) { padding: 0; }
  .none { display: block; padding: 8px; font-size: 11px; }
  .rt { width: 84px; flex: none; display: flex; flex-direction: column; gap: 2px; }
  .gs { height: 24px; flex: none; }
  .gs:empty { display: none; }
  .bo { flex: 1; min-height: 0; color: var(--warn); border-color: #4a2626; }
  .bo.on { background: #4a1818; color: #fff; }
</style>
