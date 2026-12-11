<script lang="ts">
  // MAtricks pool (MA3 Data Pools > MAtricks; prototype): tap = Call
  // MAtricks n, empty tile = Store MAtricks n (the current settings).
  import type { PoolHead, WindowSettings } from '../lib/layout';
  import type { Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';
  import { mxp } from '../lib/mxProto.svelte';

  let { settings = {}, head }: { settings?: WindowSettings; head?: PoolHead } = $props();
  const tiles = $derived<Tile[]>(mxp.pool.map((p) => ({ id: p.id, label: p.name, state: mxp.from === p.id ? 'sel' : '' })));
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));
  const tap = (id: number, empty: boolean) => (empty ? mxp.store(id) : mxp.call(id));
</script>

<Pool title="MAtricks" bare {head} {tiles} {columns} minSlots={10} showEmpty={settings.empty !== false} onTap={tap} />
