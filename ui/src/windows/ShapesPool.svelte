<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // Shapes pool (MA3 2.4, board 20A/20B): tap = link the edited phaser to the
  // shape (and pick it in the Shape editor). Large tiles show the curve.
  import { engine } from '../lib/engine.svelte';
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { shapeEdit } from '../lib/shapeEdit.svelte';
  import { shapePath } from '../lib/shapeCurve';
  import { ui } from '../lib/ui.svelte';

  let W = $state(0);
  const shapes = $derived(engine.show?.shapes ?? []);
  const big = $derived(W >= 360);
  const linked = $derived(pe.phaser?.shape ?? null);
  const hasSel = $derived((engine.snap?.state.programmer.selection.length ?? 0) > 0);
  async function tap(id: number) {
    shapeEdit.choose(id);
    ui.object(`Shape ${id}`, async () => {
      if (!pe.phaser && hasSel) await pe.startNew();
      if (pe.phaser) pe.linkShape(id);
    });
  }
</script>

<div class="pool" use:scrollbar class:big bind:clientWidth={W}>
  {#each shapes as s (s.id)}
    <button type="button" class="tile" class:sel={linked === s.id} class:ed={shapeEdit.id === s.id && linked !== s.id} onclick={() => tap(s.id)}>
      <span class="top"><span class="n">{s.id}</span>
        {#if big}<svg width="54" height="22" viewBox="0 0 54 22" aria-hidden="true"><path d={shapePath(s, 54, 22, 3, 40)} /></svg>{/if}
      </span>
      <span class="l">{s.name}</span>
    </button>
  {/each}
  {#if !shapes.length}<div class="dim note">No shapes. Store Shape 1 stores the edited phaser's curves as one.</div>{/if}
</div>

<style>
  .pool { height: 100%; overflow: auto; display: grid; grid-template-columns: repeat(auto-fill, minmax(78px, 1fr)); grid-auto-rows: 32px; gap: 2px; padding: 3px; align-content: start; }
  .pool.big { grid-template-columns: repeat(auto-fill, minmax(110px, 1fr)); grid-auto-rows: 50px; }
  .top { display: flex; justify-content: space-between; align-items: flex-start; }
  path { fill: none; stroke: var(--phaser, #b79be8); stroke-width: 1.5; }
  .tile.ed { border-color: var(--phaser, #b79be8); }
  .note { grid-column: 1 / -1; font-size: 11px; padding: 4px; }
</style>
