<script lang="ts">
  // Read-only for now: the engine's patch edits exist in the API, the editing screens come next.
  import { engine } from '../lib/engine.svelte';
  import Window from '../components/Window.svelte';

  const show = $derived(engine.show);
  let selected = $state<number | null>(null);
  let universe = $state(1);

  const rows = $derived((show?.fixtures ?? []).map((f) => {
    const t = show!.fixture_types.find((x) => x.id === f.fixture_type);
    const m = t?.modes.find((x) => x.name === f.mode);
    const groups = show!.groups.filter((g) => g.fixtures.includes(f.id)).map((g) => g.name).join(', ');
    return { f, type: t ? `${t.manufacturer} ${t.name}`.trim() : f.fixture_type, footprint: m?.footprint ?? 0, groups };
  }));
  const universes = $derived([...new Set([1, ...(show?.fixtures ?? []).flatMap((f) => (f.patch ? [f.patch.universe] : []))])].sort((a, b) => a - b));
  const PALETTE = ['#cdbf9a', '#9a86c2', '#6f8fd6', '#c49364', '#6aa9b0', '#7fb383', '#b56a6a', '#a8a8a8'];
  const cells = $derived.by(() => {
    const out: { color: string; title: string }[] = Array.from({ length: 512 }, () => ({ color: '#1d1d1d', title: '' }));
    const types = [...new Set(show?.fixtures.map((f) => f.fixture_type) ?? [])];
    for (const r of rows) {
      const p = r.f.patch;
      if (!p || p.universe !== universe) continue;
      const color = r.f.id === selected ? 'var(--sel)' : PALETTE[types.indexOf(r.f.fixture_type) % PALETTE.length];
      for (let i = 0; i < r.footprint && p.address - 1 + i < 512; i++) out[p.address - 1 + i] = { color, title: `${p.address + i}: ${r.f.id} ${r.f.name}` };
    }
    return out;
  });
  const used = $derived(cells.filter((c) => c.title).length);
</script>

<div class="patch">
  <Window title="Patch" info="{rows.length} fixtures · read only for now" style="flex:1">
    <table>
      <thead><tr><th>FID</th><th>Name</th><th>Type</th><th>Mode</th><th>Patch</th><th>Ch</th><th>Groups</th></tr></thead>
      <tbody>
        {#each rows as r (r.f.id)}
          <tr class={selected === r.f.id ? 'hl' : ''} onclick={() => (selected = selected === r.f.id ? null : r.f.id)}>
            <td class="m">{r.f.id}</td><td>{r.f.name}</td><td>{r.type}</td><td>{r.f.mode}</td>
            <td class="m">{r.f.patch ? `${r.f.patch.universe}.${String(r.f.patch.address).padStart(3, '0')}` : '–'}</td>
            <td class="m">{r.footprint}</td><td class="dim">{r.groups}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </Window>
  <div class="side">
    <Window title="Universe {universe}" info="{used} of 512 used">
      {#snippet right()}{#each universes as u}<button type="button" class="kind" class:on={u === universe} onclick={() => (universe = u)}>{u}</button>{/each}{/snippet}
      <div class="map">{#each cells as c, i}<span style="background:{c.color}" title={c.title || String(i + 1)}></span>{/each}</div>
    </Window>
    <Window title="Fixture types" info="{show?.fixture_types.length ?? 0} in this show" style="flex:1">
      <table>
        <thead><tr><th>Type</th><th>Modes</th></tr></thead>
        <tbody>
          {#each show?.fixture_types ?? [] as t}
            <tr><td>{t.manufacturer} {t.name}<div class="dim m" style="font-size:10px">{t.id}</div></td><td>{t.modes.map((m) => `${m.name} (${m.footprint})`).join(', ')}</td></tr>
          {/each}
        </tbody>
      </table>
    </Window>
  </div>
</div>

<style>
  .patch { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .side { width: 460px; flex: none; display: flex; flex-direction: column; gap: 2px; }
  tr { cursor: pointer; }
  .map { display: grid; grid-template-columns: repeat(32, minmax(0, 1fr)); gap: 1px; padding: 6px; }
  .map span { height: 11px; }
  .kind { height: 20px; padding: 0 7px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 10px; color: #a8a8a8; }
  .kind.on { border-color: var(--sel); color: var(--sel); }
</style>
