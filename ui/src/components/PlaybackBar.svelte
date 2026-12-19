<script lang="ts">
  // The playback bar along the bottom of a screen: the page selector, the
  // surface chosen for this screen (Screen settings: Playback bar surface,
  // Display, Height in rows) and B.O. Auto shows faders, dials and keys
  // when the bar is tall enough for them, else slim labels.
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { fitDisplay, pickSurface, surfaceGrid } from '../lib/controllers';
  import PageSelector from './PageSelector.svelte';
  import SurfaceView from './SurfaceView.svelte';
  import ExecSetupToggle from './ExecSetupToggle.svelte';

  let { fill = false }: { fill?: boolean } = $props();
  const bars = $derived(screens.screen.bars);
  let fillH = $state(0);
  const surface = $derived(pickSurface(engine.show, bars.playbackSurface));
  const rows = $derived(bars.playbackRows ?? 1);
  const height = $derived(fill ? fillH : rows * 64 + (bars.pageKeys === 'top' ? 42 : 0));
  // Controls (or Auto) when they fit, else labels (lib/controllers fitDisplay).
  // Page keys on top take a 40 px strip from the surface's height.
  const surfH = $derived((fill ? fillH : height) - (bars.pageKeys === 'top' ? 42 : 0));
  const display = $derived(fitDisplay(bars.playbackDisplay, surface ? surfaceGrid(surface) : null, surfH));
</script>

{#snippet surf()}
  {#if surface}<SurfaceView {surface} {display} narrow />
  {:else}<span class="dim none">No surface: build one in Menu, Surfaces, and pick it in this screen's settings.</span>{/if}
{/snippet}
{#snippet bo()}<button type="button" class="tile c bo" class:on={engine.snap?.state.blackout} onclick={() => engine.fire({ cmd: 'blackout', on: !engine.snap?.state.blackout })}>B.O.</button>{/snippet}

<section class="pbar" class:fill class:top={bars.pageKeys === 'top'} aria-label="Playback bar" style={fill ? '' : `height:${height}px`} bind:clientHeight={fillH}>
  {#if bars.pageKeys === 'off'}
    <!-- Page keys Off: Setup and the page sit beside the Menu key (App). -->
    <div class="lb">{@render surf()}</div>
    {#if bars.grandMaster !== false}<div class="rt">{@render bo()}</div>{/if}
  {:else if bars.pageKeys === 'top'}
    <!-- Page keys as a strip over the surface (Configure display: Page keys Top). -->
    <div class="strip">
      <div class="gs"><ExecSetupToggle size="fill" /></div>
      <div class="pw"><PageSelector size="fill" /></div>
      <span class="sp"></span>
      {#if bars.grandMaster !== false}{@render bo()}{/if}
    </div>
    <div class="lb">{@render surf()}</div>
  {:else}
  <!-- Setup sits over the page column (Moriz, 17 Dec); the right column is only for B.O. -->
  <div class="pg" class:short={height < 100}><div class="gs"><ExecSetupToggle size="fill" /></div><div class="ps"><PageSelector size="tile" /></div></div>
  <div class="lb">{@render surf()}</div>
  {#if bars.grandMaster !== false}<div class="rt">{@render bo()}</div>{/if}
  {/if}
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
  .pbar.top { flex-direction: column; }
  .strip { height: 40px; flex: none; display: flex; gap: 2px; }
  .strip .gs { width: 84px; height: auto; }
  .strip .pw { width: clamp(220px, 30%, 360px); flex: none; display: flex; }
  .strip .pw > :global(*) { flex: 1; padding: 0; }
  .strip .sp { flex: 1; }
  .strip .bo { width: 84px; flex: none; }
  .bo.on { background: #4a1818; color: #fff; }
</style>
