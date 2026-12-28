<script lang="ts">
  // Shapes pool (MA3 2.4, board 20A/20B): tap = call the shape
  // (pe.callShape) and pick it in the Shape editor. A curve shows as a line
  // in the corner; a shape with its own values shows what it does.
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
  const tiles = $derived<Tile[]>(shapes.map((s) => ({ id: s.id, label: s.name || `Shape ${s.id}`, state: linked === s.id ? 'sel' : '', ...(s.lock ? { locked: true } : {}), cls: shapeEdit.id === s.id && linked !== s.id ? 'ed' : '' })));
  const byId = $derived(new Map(shapes.map((s) => [s.id, s])));

  const swipe = (t: Tile, empty: boolean): SwipeTarget => ({ words: `Shape ${t.id}`, name: t.label, empty, edit: true, settings: empty ? undefined : () => (ui.poolSettings = { pool: 'shape', id: t.id }) });

  function tap(id: number, empty: boolean) {
    if (!empty) shapeEdit.choose(id);
    ui.poolTap('shape', id, empty, async () => {
      const sh = byId.get(id);
      if (sh && !(await pe.callShape(sh))) ui.echo = { text: 'Select fixtures first: a shape starts a phaser on the selection', error: true };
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
  {#if s && !hasValues(s)}<svg class="curve" width="21" height="13" viewBox="0 0 21 13" aria-hidden="true"><path d={shapePath(s, 21, 13, 1.5, 19.5)} /></svg>{/if}
{/snippet}

<Pool title="Shapes" bare {head} {tiles} columns={0} minSlots={12} onTap={tap} {swipe} extra={curve} {picture} />

<style>
  path { fill: none; stroke: var(--phaser, #b79be8); stroke-width: 1.5; }
  :global(.tile.ed) { border-color: var(--phaser, #b79be8) !important; }
  /* The padlock stands left of the curve, not on it. */
  :global(.tile:has(> .ex > .curve) > .ph) { right: 26px; }
</style>
