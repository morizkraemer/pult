<script lang="ts">
  // PROTOTYPE (knob executors mockup C): knob executors in their own window.
  // One column per fader column (knob 301 sits over fader 201 …), so a
  // Knobs window placed over a Playbacks window of the same width lines up
  // with its faders (it keeps the grand master's width free on the right).
  // Rows: 401 row on top, then 301 (MA3 order).
  import { engine } from '../lib/engine.svelte';
  import { execView } from '../lib/executors';
  import KnobExec from '../components/KnobExec.svelte';
  import type { WindowSettings } from '../lib/layout';

  let { settings = {} }: { settings?: WindowSettings } = $props();
  const snap = $derived(engine.snap);
  const page = $derived(snap?.state.page ?? 1);
  const look = $derived(settings.look === 'tile' ? 'tile' : 'dial');
  const rowsWanted = $derived(typeof settings.rows === 'number' ? settings.rows : 2);
  const cols = 10;
  let W = $state(0);
  let H = $state(0);
  const gmW = $derived(settings.align === false ? 0 : W < 560 ? 64 : 100);
  const avail = $derived(Math.max(0, W - gmW - 8));
  const fit = $derived(Math.max(1, Math.min(cols, Math.floor((avail + 2) / 46))));
  let first = $state(0);
  const start = $derived(Math.min(first, cols - fit));
  const per = $derived((avail - 2 * (fit - 1)) / fit);
  const minRow = $derived(look === 'dial' ? 64 : 46);
  const rows = $derived(Math.max(1, Math.min(rowsWanted, Math.floor((H - 6) / (minRow + 2)))));
  const size = $derived(per < 70 ? 'S' : per < 110 ? 'M' : 'L');
</script>

<div class="kw" bind:clientWidth={W} bind:clientHeight={H}>
  {#each [400, 300].slice(2 - rows) as row}
    <div class="row">
      {#each Array.from({ length: fit }, (_, i) => start + i + 1) as c (c)}
        {#if engine.show}<KnobExec x={execView(engine.show, snap, page, row + c)} {page} {look} {size} />{/if}
      {/each}
      {#if gmW}<div class="gm" style="width:{gmW}px">
        {#if fit < cols && row === 400}
          <button type="button" class="tile c" disabled={start === 0} onclick={() => (first = Math.max(0, start - fit))}>◀</button>
          <button type="button" class="tile c" disabled={start + fit >= cols} onclick={() => (first = start + fit)}>▶</button>
        {/if}
      </div>{/if}
    </div>
  {/each}
</div>

<style>
  .kw { height: 100%; display: flex; flex-direction: column; gap: 2px; padding: 3px; }
  .row { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .gm { flex: none; display: grid; grid-template-columns: 1fr 1fr; gap: 2px; align-content: start; }
  .gm .tile { height: 34px; }
  .gm .tile:disabled { opacity: .3; }
</style>
