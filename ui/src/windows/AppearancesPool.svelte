<script lang="ts">
  // MA3 Appearances pool: every tile shows its own look. Tap = Appearance n
  // on the command line (Assign, then tap the object), or opens the editor when
  // nothing is typed; an empty slot opens the editor to make one.
  import type { PoolHead, WindowSettings } from '../lib/layout';
  import type { Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { screens } from '../lib/screen.svelte';
  import type { SwipeTarget } from '../lib/swipey.svelte';

  let { settings = {}, head }: { settings?: WindowSettings; head?: PoolHead } = $props();
  const tiles = $derived<Tile[]>((engine.show?.appearances ?? []).map((a) => ({ id: a.id, label: a.name, look: a, cols: [a.image?.replace('symbol:', '') ?? '', a.color ?? 'transparent'] })));
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));
  const tap = (id: number, empty: boolean) => (empty && !ui.line.trim() ? (screens.popup = { kind: 'appearance', id }) : ui.object(`Appearance ${id}`));
  const swipe = (t: Tile, empty: boolean): SwipeTarget => ({ words: `Appearance ${t.id}`, name: t.label, empty, assignable: true,
    edit: () => (screens.popup = { kind: 'appearance', id: t.id }) });
</script>

<Pool title="Appearances" bare {head} {tiles} {columns} minSlots={10} showEmpty={settings.empty !== false} onTap={tap} {swipe} colNames={['Image', 'Colour']} />
