<script lang="ts">
  // Shapes pool (MA3 2.4, board 20A/20B): tap = call the shape
  // (pe.callShape) and pick it in the Shape editor. The disc
  // shows its curve, or the path of a shape with its own movement.
  import { engine } from '../lib/engine.svelte';
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { shapeEdit } from '../lib/shapeEdit.svelte';
  import { shapePicture } from '../lib/shapeCurve';
  import { ui } from '../lib/ui.svelte';
  import type { SwipeTarget } from '../lib/swipey.svelte';
  import type { PoolHead } from '../lib/layout';
  import type { Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';

  let { head }: { head?: PoolHead } = $props();

  const shapes = $derived(engine.show?.shapes ?? []);
  const linked = $derived(pe.phaser?.shape ?? null);
  const tiles = $derived<Tile[]>(shapes.map((s) => ({ id: s.id, label: s.name || `Shape ${s.id}`, state: linked === s.id ? 'sel' : '', ...(s.lock ? { locked: true } : {}), cls: shapeEdit.id === s.id && linked !== s.id ? 'ed' : '' })));
  const byId = $derived(new Map(shapes.map((s) => [s.id, s])));
  const pics = $derived(new Map(shapes.map((s) => [s.id, shapePicture(s)])));
  const picture = (id: number) => pics.get(id);

  const swipe = (t: Tile, empty: boolean): SwipeTarget => ({ words: `Shape ${t.id}`, name: t.label, empty, edit: true, settings: empty ? undefined : () => (ui.poolSettings = { pool: 'shape', id: t.id }) });

  function tap(id: number, empty: boolean) {
    if (!empty) shapeEdit.choose(id);
    ui.poolTap('shape', id, empty, async () => {
      const sh = byId.get(id);
      if (sh && !(await pe.callShape(sh))) ui.echo = { text: 'Select fixtures first: a shape starts a phaser on the selection', error: true };
    });
  }
</script>

<Pool title="Shapes" bare {head} {tiles} columns={0} minSlots={12} onTap={tap} {swipe} {picture} />

<style>
  :global(.tile.ed) { border-color: var(--phaser, #b79be8) !important; }
</style>
