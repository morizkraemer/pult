<script lang="ts">
  // Shapes pool (MA3 2.4, board 20A/20B): tap = link the edited phaser to the
  // shape (and pick it in the Shape editor). Each tile shows the curve.
  import { engine } from '../lib/engine.svelte';
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { shapeEdit } from '../lib/shapeEdit.svelte';
  import { shapePath, shapePicture } from '../lib/shapeCurve';
  import { ui } from '../lib/ui.svelte';
  import { hasValues } from '../lib/shapes';
  import type { SwipeTarget } from '../lib/swipey.svelte';
  import type { PoolHead } from '../lib/layout';
  import type { Tile } from '../lib/types';
  import PresetPicture from '../components/PresetPicture.svelte';
  import Pool from '../components/Pool.svelte';

  let { head }: { head?: PoolHead } = $props();

  const shapes = $derived(engine.show?.shapes ?? []);
  const linked = $derived(pe.phaser?.shape ?? null);
  const hasSel = $derived((engine.snap?.state.programmer.selection.length ?? 0) > 0);
  const tiles = $derived<Tile[]>(shapes.map((s) => ({ id: s.id, label: s.name || `Shape ${s.id}`, state: linked === s.id ? 'sel' : '', cls: shapeEdit.id === s.id && linked !== s.id ? 'ed' : '' })));
  const byId = $derived(new Map(shapes.map((s) => [s.id, s])));

  const swipe = (t: Tile, empty: boolean): SwipeTarget => ({ words: `Shape ${t.id}`, name: t.label, empty, edit: true });

  function tap(id: number, empty: boolean) {
    if (!empty) shapeEdit.choose(id);
    ui.poolTap('shape', id, empty, async () => {
      const sh = byId.get(id);
      if (sh && hasSel && (!pe.phaser || !pe.hasFeaturePhaser)) { await pe.startShape(sh); return; }
      if (pe.phaser) pe.linkShape(id);
    });
  }
</script>

{#snippet picture(t: Tile)}
  {@const s = byId.get(t.id)}
  {#if s && hasValues(s)}
    {@const pic = shapePicture(s)}
    <PresetPicture {pic} uid="sh{t.id}" fill={head?.list} />
  {:else if head?.list}
    {@render curve(t)}
  {/if}
{/snippet}

{#snippet curve(t: Tile)}
  {@const s = byId.get(t.id)}
  {#if s && !hasValues(s)}<svg width="34" height="16" viewBox="0 0 34 16" aria-hidden="true"><path d={shapePath(s, 34, 16, 2, 32)} /></svg>{/if}
{/snippet}

<Pool title="Shapes" bare {head} {tiles} columns={0} minSlots={12} onTap={tap} {swipe} extra={curve} {picture} />

<style>
  path { fill: none; stroke: var(--phaser, #b79be8); stroke-width: 1.5; }
  :global(.tile.ed) { border-color: var(--phaser, #b79be8) !important; }
</style>
