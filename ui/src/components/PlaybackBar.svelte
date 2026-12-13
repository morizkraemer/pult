<script lang="ts">
  // Executors of the current page along the bottom of every view, so the show can always be grabbed.
  // With a controller (Menu > Controllers): its strips, then the executors
  // of its knob banks / pad grids; without one: executors 1-10.
  import { engine } from '../lib/engine.svelte';
  import { execView, pageExecutors } from '../lib/executors';
  import { pickController, playbackModel } from '../lib/controllers';
  import ExecutorStrip from './ExecutorStrip.svelte';
  import PageSelector from './PageSelector.svelte';

  const page = $derived(engine.snap?.state.page ?? 1);
  const ctl = $derived(pickController(engine.show, 'first'));
  const groups = $derived.by(() => {
    const show = engine.show;
    if (!show) return [];
    if (!ctl) return [pageExecutors(show, engine.snap, page, 10).slice(0, 10)];
    const m = playbackModel(ctl);
    const strips = m.cols.map((c) => c.slot);
    const own = [...m.cols.flatMap((c) => [...c.above, ...c.below]).flatMap((k) => (k.kind === 'fn' ? [] : [k.slot])), ...m.bank.map((b) => b.slot)];
    const more = [...new Set(own)].filter((x) => !strips.includes(x)).sort((a, b) => a - b);
    return [strips, more].filter((g) => g.length).map((g) => g.map((slot) => execView(show, engine.snap, page, slot)));
  });
</script>

<section class="pbar" aria-label="Playback bar">
  <div class="pg"><PageSelector size="tile" /></div>
  {#each groups as g, i}
    {#if i}<span class="gap"></span>{/if}
    {#each g as x (x.slot)}<ExecutorStrip {x} {page} compact />{/each}
  {/each}
  <button type="button" class="tile c bo" class:on={engine.snap?.state.blackout} onclick={() => engine.fire({ cmd: 'blackout', on: !engine.snap?.state.blackout })}>B.O.</button>
</section>

<style>
  .pbar { height: 64px; flex: none; display: flex; gap: 2px; }
  .pg { width: 84px; flex: none; }
  .gap { width: 6px; flex: none; }
  .bo { width: 84px; flex: none; color: var(--warn); border-color: #4a2626; }
  .bo.on { background: #4a1818; color: #fff; }
</style>
