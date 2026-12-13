<script lang="ts">
  // Executors of the current page along the bottom of every view, so the show can always be grabbed.
  // With a controller (Menu > Controllers): its strips as slim labels, each
  // with its knobs and pads; without one: executors 1-10.
  import { engine } from '../lib/engine.svelte';
  import { execView, pageExecutors } from '../lib/executors';
  import { pickController, playbackModel } from '../lib/controllers';
  import { stripLabels } from '../lib/stripLabels';
  import PlaybackLabels from '../windows/PlaybackLabels.svelte';
  import ExecutorStrip from './ExecutorStrip.svelte';
  import PageSelector from './PageSelector.svelte';

  const page = $derived(engine.snap?.state.page ?? 1);
  const ctl = $derived(pickController(engine.show, 'first'));
  // With a controller: one label per strip, its knobs and pads on top (as on the hardware).
  const labels = $derived.by(() => {
    const show = engine.show;
    if (!show || !ctl) return null;
    const m = playbackModel(ctl);
    return stripLabels(show, engine.snap, page, m, m.cols.map((c) => execView(show, engine.snap, page, c.slot)));
  });
  const execs = $derived(engine.show && !ctl ? pageExecutors(engine.show, engine.snap, page, 10).slice(0, 10) : []);
</script>

<section class="pbar" aria-label="Playback bar">
  <div class="pg"><PageSelector size="tile" /></div>
  {#if labels}<div class="lb"><PlaybackLabels cols={labels} bar /></div>
  {:else}{#each execs as x (x.slot)}<ExecutorStrip {x} {page} compact />{/each}{/if}
  <button type="button" class="tile c bo" class:on={engine.snap?.state.blackout} onclick={() => engine.fire({ cmd: 'blackout', on: !engine.snap?.state.blackout })}>B.O.</button>
</section>

<style>
  .pbar { height: 64px; flex: none; display: flex; gap: 2px; }
  .pg { width: 84px; flex: none; }
  .lb { flex: 1; min-width: 0; }
  .bo { width: 84px; flex: none; color: var(--warn); border-color: #4a2626; }
  .bo.on { background: #4a1818; color: #fff; }
</style>
