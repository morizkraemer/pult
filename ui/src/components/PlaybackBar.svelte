<script lang="ts">
  // Executors of the current page along the bottom of every view, so the show can always be grabbed.
  import { engine } from '../lib/engine.svelte';
  import { pageExecutors } from '../lib/executors';
  import ExecutorStrip from './ExecutorStrip.svelte';

  const page = $derived(engine.snap?.state.page ?? 1);
  const execs = $derived(engine.show ? pageExecutors(engine.show, engine.snap, page, 10).slice(0, 10) : []);
  const setPage = (p: number) => engine.fire({ cmd: 'page', page: Math.max(1, p) });
</script>

<section class="pbar" aria-label="Playback bar">
  <div class="pg">
    <button type="button" class="tile c" onclick={() => setPage(page - 1)} aria-label="Previous page">◂</button>
    <div class="m">Page {page}</div>
    <button type="button" class="tile c" onclick={() => setPage(page + 1)} aria-label="Next page">▸</button>
  </div>
  {#each execs as x (x.slot)}<ExecutorStrip {x} {page} compact />{/each}
  <button type="button" class="tile c bo" class:on={engine.snap?.state.blackout} onclick={() => engine.fire({ cmd: 'blackout', on: !engine.snap?.state.blackout })}>B.O.</button>
</section>

<style>
  .pbar { height: 64px; flex: none; display: flex; gap: 2px; }
  .pg { width: 84px; flex: none; display: grid; grid-template-columns: 1fr 1fr; grid-template-rows: 1fr 28px; gap: 2px; }
  .pg .m { grid-column: 1 / -1; grid-row: 1; display: flex; align-items: center; justify-content: center; background: #161616; border: 1px solid var(--tile-line); font-size: 11px; }
  .pg .tile { grid-row: 2; }
  .bo { width: 84px; flex: none; color: var(--warn); border-color: #4a2626; }
  .bo.on { background: #4a1818; color: #fff; }
</style>
