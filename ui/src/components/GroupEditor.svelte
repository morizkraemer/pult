<script lang="ts">
  // Group editor (Edit Group n), branch only. Left: the group's fixtures in
  // their order, which fans and phasers follow. Right: every fixture; a tap
  // adds it or takes it out. The programmer and the selection stay untouched.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { cmpFid, mainOf } from '../lib/fixtureId';
  import type { FixtureId, Group } from '../lib/types';
  import type { Cell3 } from '../lib/gridTools';
  import GroupGrid from './GroupGrid.svelte';

  let { id }: { id: number } = $props();
  const show = $derived(engine.show);
  const g = $derived(show?.groups.find((x) => x.id === id));
  const nameOf = (f: FixtureId) => show?.fixtures.find((x) => x.id === mainOf(f))?.name ?? '';
  const inside = $derived(new Set(g?.fixtures ?? []));
  const types = $derived((show?.fixture_types ?? []).map((t) => ({ t, list: (show?.fixtures ?? []).filter((f) => f.fixture_type === t.id) })).filter((x) => x.list.length));
  let held = $state<number | null>(null); // the place picked up on the left
  const slim = innerWidth < 860;
  let part = $state<'in' | 'all'>('in');

  let how = $state<'order' | 'grid'>('order'); // left: the order, or the group's selection grid
  let rows = $state(false); // right: tiles or a list
  const cells = $derived<Cell3[]>((g?.fixtures ?? []).map((f, i) => { const c = g?.grid?.[i]; return [f, c?.[0] ?? i, c?.[1] ?? 0, c?.[2] ?? 0]; }));
  function putGrid(c: Cell3[]) { const at = new Map(c.map((x) => [x[0], x])); send({ grid: g!.fixtures.map((f) => { const x = at.get(f)!; return (x[3] ? [x[1], x[2], x[3]] : [x[1], x[2]]) as Cell; }) }); }
  const send = (f: Partial<Group>) => void engine.send({ cmd: 'edit', op: 'put_group', group: { ...$state.snapshot(g), ...f } } as never).catch((e: Error) => (ui.echo = { text: e.message, error: true }));

  type Cell = NonNullable<Group['grid']>[number];
  /** Writes the fixtures; each keeps its selection grid cell, new ones go to the end of the first row. */
  function put(fixtures: FixtureId[], keepGrid = true) {
    if (!g) return;
    const old = new Map(g.fixtures.map((f, i) => [f, g.grid?.[i]] as const));
    let end = Math.max(-1, ...(g.grid ?? []).map((c) => c[0]));
    const grid = keepGrid && g.grid?.length ? fixtures.map((f) => old.get(f) ?? ([++end, 0] as Cell)) : [];
    held = null;
    send({ fixtures, grid });
  }
  const toggle = (f: FixtureId) => put(inside.has(f) ? g!.fixtures.filter((x) => x !== f) : [...g!.fixtures, f]);
  function place(i: number) {
    if (held === null) { held = i; return; }
    if (held === i) { held = null; return; }
    const l = [...g!.fixtures], [x] = l.splice(held, 1);
    l.splice(i, 0, x); put(l, false);
  }
  const all = (list: { id: number }[]) => { const ids = list.map((f) => f.id as FixtureId), on = ids.every((f) => inside.has(f)); put(on ? g!.fixtures.filter((f) => !ids.includes(f)) : [...g!.fixtures, ...ids.filter((f) => !inside.has(f))]); };
</script>

{#if g}
  <div class="ge">
    {#if slim}<div class="keys two"><button type="button" class:on={part === 'in'} onclick={() => (part = 'in')}>In the group · {g.fixtures.length}</button><button type="button" class:on={part === 'all'} onclick={() => (part = 'all')}>All fixtures</button></div>{/if}
    <div class="body" class:slim>
      {#if !slim || part === 'in'}<section>
        {#if !slim}<h3>In the group<span>{g.fixtures.length}</span></h3>{/if}
        <div class="keys two"><button type="button" class:on={how === 'order'} onclick={() => (how = 'order')}>Order</button><button type="button" class:on={how === 'grid'} onclick={() => { how = 'grid'; held = null; }}>Selection grid</button></div>
        {#if how === 'grid'}<GroupGrid {cells} name={nameOf} set={putGrid} />{:else}
        <div class="keys">
          <button type="button" onclick={() => put([...g.fixtures].reverse(), false)}>Reverse</button>
          <button type="button" onclick={() => put([...g.fixtures].sort(cmpFid), false)}>By number</button>
          <button type="button" class="red" disabled={held === null} onclick={() => held !== null && put(g.fixtures.filter((_, i) => i !== held))}>Take out</button>
        </div>
        <div class="grid">
          {#each g.fixtures as f, i (f)}
            <button type="button" class="t" class:on={held === i} onclick={() => place(i)}><span class="n">{i + 1}</span><b>{f}</b><span class="l">{nameOf(f)}</span></button>
          {/each}
          {#each Array(80) as _}<span class="t e"></span>{/each}
        </div>{/if}
      </section>{/if}
      {#if !slim || part === 'all'}<section class="all">
        {#if !slim}<h3>All fixtures</h3>{/if}
        <div class="keys two"><button type="button" class:on={!rows} onclick={() => (rows = false)}>Tiles</button><button type="button" class:on={rows} onclick={() => (rows = true)}>List</button></div>
        <div class="scroll">
          {#each types as { t, list } (t.id)}
            <div class="ty"><span>{t.name}</span><button type="button" onclick={() => all(list)}>All {list.length}</button></div>
            {#if rows}{#each list as f (f.id)}<button type="button" class="r" class:on={inside.has(f.id)} aria-pressed={inside.has(f.id)} onclick={() => toggle(f.id)}><b>{f.id}</b><span>{f.name}</span><span class="m">{f.patch ? `${f.patch.universe}.${String(f.patch.address).padStart(3, '0')}` : 'not patched'}</span><span class="m p">{inside.has(f.id) ? g.fixtures.indexOf(f.id) + 1 : ''}</span></button>{/each}
            {:else}<div class="grid">
              {#each list as f (f.id)}<button type="button" class="t" class:on={inside.has(f.id)} aria-pressed={inside.has(f.id)} onclick={() => toggle(f.id)}><b>{f.id}</b><span class="l">{f.name}</span></button>{/each}
            </div>{/if}
          {/each}
        </div>
      </section>{/if}
    </div>
  </div>
{/if}

<style>
  .ge { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; background: #000; }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr 1.3fr; gap: 6px; }
  .body.slim { grid-template-columns: 1fr; }
  section { min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 2px; background: #0b0b0b; }
  h3 { margin: 0; flex: none; height: 36px; display: flex; align-items: center; padding: 0 14px; background: #1e1e1e; border-top: 3px solid #2b5278; font-size: 15px; font-weight: 700; color: #fff; }
  h3 span { margin-left: auto; color: var(--sel); }
  .keys { flex: none; display: grid; grid-template-columns: repeat(3, 1fr); gap: 2px; }
  .keys.two { grid-template-columns: 1fr 1fr; }
  .keys button { height: 48px; border: 0; background: #2a2a2a; color: var(--bright); font: inherit; font-size: 14px; font-weight: 600; border-radius: 0; }
  .keys button.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 1px var(--sel-line); }
  .keys .red { color: #f0a49a; }
  .keys button:disabled { color: #6a6a6a; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(84px, 1fr)); grid-auto-rows: 58px; gap: 2px; }
  section:not(.all) .grid { flex: 1; min-height: 0; overflow: hidden; align-content: start; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; }
  .ty { display: flex; align-items: center; justify-content: space-between; height: 38px; padding: 0 0 0 14px; font-size: 12px; color: #b8b8b8; }
  .ty button { height: 34px; min-width: 84px; border: 0; background: #2a2a2a; color: var(--bright); font: inherit; font-size: 12px; border-radius: 0; }
  .r { width: 100%; height: 44px; display: grid; grid-template-columns: 70px 1fr 100px 50px; align-items: center; border: 0; border-bottom: 1px solid #0b0b0b; border-radius: 0; background: #232323; color: var(--bright); font: inherit; font-size: 14px; text-align: left; padding: 0 14px; }
  .r .m { font: 13px var(--mono); color: #a8a8a8; } .r .p { text-align: right; color: var(--sel); }
  .r.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 3px 0 0 var(--sel); }
  .t { position: relative; border: 0; border-radius: 0; background: #363636; color: var(--bright); text-align: left; padding: 6px 8px; display: flex; flex-direction: column; justify-content: space-between; font: inherit; }
  .t.e { background: #141414; }
  .t b { font-size: 16px; line-height: 1; }
  .t .n { position: absolute; right: 7px; top: 6px; font: 10px var(--mono); color: #a0a0a0; }
  .t .l { font-size: 11px; color: #bdbdbd; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .t.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 2px var(--sel); }
  .t.on .l { color: var(--sel); }
</style>
