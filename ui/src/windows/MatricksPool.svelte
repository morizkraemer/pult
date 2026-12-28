<script lang="ts">
  // MAtricks pool (MA3 Data Pools > MAtricks): tap = MAtricks n (call the
  // stored settings). An empty tile does nothing on its own, as in the other
  // pools (MA3); Store, then the tile, stores the current settings there.
  import { findLook } from '../lib/appearance';
  import { engine } from '../lib/engine.svelte';
  import type { PoolHead, WindowSettings } from '../lib/layout';
  import type { Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';
  import { matricks } from '../lib/matricksState.svelte';
  import { ui } from '../lib/ui.svelte';
  import type { SwipeTarget } from '../lib/swipey.svelte';

  let { settings = {}, head }: { settings?: WindowSettings; head?: PoolHead } = $props();
  const tiles = $derived<Tile[]>(matricks.pool.map((p) => ({ id: p.id, label: p.name, look: findLook(engine.show, engine.show?.matricks?.find((x) => x.id === p.id)?.appearance), state: matricks.from === p.id ? 'sel' : '' })));
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));
  // A tap goes through ui.object, so an armed recipe-line box can take it.
  const tap = (id: number, empty: boolean) => ui.poolTap('matricks', id, empty);
  const swipe = (t: Tile, empty: boolean): SwipeTarget => ({ words: `MAtricks ${t.id}`, name: t.label, empty });
</script>

<Pool title="MAtricks" bare {head} {tiles} {columns} minSlots={10} showEmpty={settings.empty !== false} onTap={tap} {swipe} />
