<script lang="ts">
  // MAtricks pool (MA3 Data Pools > MAtricks): tap = MAtricks n (call the
  // stored settings), empty tile = Store MAtricks n (the current settings).
  import type { PoolHead, WindowSettings } from '../lib/layout';
  import type { Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';
  import { matricks } from '../lib/matricksState.svelte';
  import { ui } from '../lib/ui.svelte';

  let { settings = {}, head }: { settings?: WindowSettings; head?: PoolHead } = $props();
  const tiles = $derived<Tile[]>(matricks.pool.map((p) => ({ id: p.id, label: p.name, state: matricks.from === p.id ? 'sel' : '' })));
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));
  const tap = (id: number, empty: boolean) => ui.run(empty ? `Store MAtricks ${id}` : `MAtricks ${id}`);
</script>

<Pool title="MAtricks" bare {head} {tiles} {columns} minSlots={10} showEmpty={settings.empty !== false} onTap={tap} />
