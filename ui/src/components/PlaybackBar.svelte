<script lang="ts">
  // Executors of the current page along the bottom of every view, so the show can always be grabbed.
  import { engine } from '../lib/engine.svelte';
  import { pageExecutors } from '../lib/executors';
  import ExecutorStrip from './ExecutorStrip.svelte';
  import PageSelector from './PageSelector.svelte';

  const page = $derived(engine.snap?.state.page ?? 1);
  const execs = $derived(engine.show ? pageExecutors(engine.show, engine.snap, page, 10).slice(0, 10) : []);
</script>

<section class="pbar" aria-label="Playback bar">
  <div class="pg"><PageSelector size="tile" /></div>
  {#each execs as x (x.slot)}<ExecutorStrip {x} {page} compact />{/each}
  <button type="button" class="tile c bo" class:on={engine.snap?.state.blackout} onclick={() => engine.fire({ cmd: 'blackout', on: !engine.snap?.state.blackout })}>B.O.</button>
</section>

<style>
  .pbar { height: 64px; flex: none; display: flex; gap: 2px; }
  .pg { width: 84px; flex: none; }
  .bo { width: 84px; flex: none; color: var(--warn); border-color: #4a2626; }
  .bo.on { background: #4a1818; color: #fff; }
</style>
