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

  const bars = $derived(screens.screen.bars);
  const surface = $derived(pickSurface(engine.show, bars.playbackSurface));
  const rows = $derived(bars.playbackRows ?? 1);
  const height = $derived(rows * 64);
  const NEED = { fader: 170, knob: 72, key: 36 } as const;
  const needs = $derived(surface ? surfaceGrid(surface).rowKind.reduce((n, k) => n + NEED[k], 6) : 0);
  const display = $derived(bars.playbackDisplay && bars.playbackDisplay !== 'auto' ? bars.playbackDisplay : height >= needs ? 'controls' : 'labels');
</script>

<section class="pbar" aria-label="Playback bar" style="height:{height}px">
  <div class="pg"><PageSelector size="tile" /></div>
  <div class="lb">
    {#if surface}<SurfaceView {surface} {display} narrow />
    {:else}<span class="dim none">No surface: build one in Menu, Controllers, and pick it in this screen's settings.</span>{/if}
  </div>
  <button type="button" class="tile c bo" class:on={engine.snap?.state.blackout} onclick={() => engine.fire({ cmd: 'blackout', on: !engine.snap?.state.blackout })}>B.O.</button>
</section>

<style>
  .pbar { flex: none; display: flex; gap: 2px; }
  .pg { width: 84px; flex: none; }
  .lb { flex: 1; min-width: 0; min-height: 0; }
  .lb :global(.sv) { padding: 0; }
  .none { display: block; padding: 8px; font-size: 11px; }
  .bo { width: 84px; flex: none; color: var(--warn); border-color: #4a2626; }
  .bo.on { background: #4a1818; color: #fff; }
</style>
