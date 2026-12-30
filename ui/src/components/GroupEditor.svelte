<script lang="ts">
  // Group editor (Edit Group n), branch only. Left: the group's fixtures in
  // their order, which fans and phasers follow. Right: every fixture; a tap
  // adds it or takes it out. The programmer and the selection stay untouched.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { cmpFid, mainOf } from '../lib/fixtureId';
  import type { FixtureId, Group } from '../lib/types';

  let { id }: { id: number } = $props();
  const show = $derived(engine.show);
  const g = $derived(show?.groups.find((x) => x.id === id));
  const nameOf = (f: FixtureId) => show?.fixtures.find((x) => x.id === mainOf(f))?.name ?? '';
  const inside = $derived(new Set(g?.fixtures ?? []));
  const types = $derived((show?.fixture_types ?? []).map((t) => ({ t, list: (show?.fixtures ?? []).filter((f) => f.fixture_type === t.id) })).filter((x) => x.list.length));
  let held = $state<number | null>(null); // the place picked up on the left
  const slim = innerWidth < 860;
  let part = $state<'in' | 'all'>('in');

  type Cell = NonNullable<Group['grid']>[number];
  /** Writes the fixtures; each keeps its selection grid cell, new ones go to the end of the first row. */
  function put(fixtures: FixtureId[], keepGrid = true) {
    if (!g) return;
    const old = new Map(g.fixtures.map((f, i) => [f, g.grid?.[i]] as const));
    let end = Math.max(-1, ...(g.grid ?? []).map((c) => c[0]));
    const grid = keepGrid && g.grid?.length ? fixtures.map((f) => old.get(f) ?? ([++end, 0] as Cell)) : [];
    held = null;
    engine.send({ cmd: 'edit', op: 'put_group', group: { ...$state.snapshot(g), fixtures, grid } } as never).catch((e: Error) => (ui.echo = { text: e.message, error: true }));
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
        </div>
      </section>{/if}
      {#if !slim || part === 'all'}<section class="all">
        {#if !slim}<h3>All fixtures</h3>{/if}
        <div class="scroll">
          {#each types as { t, list } (t.id)}
            <div class="ty"><span>{t.name}</span><button type="button" onclick={() => all(list)}>All {list.length}</button></div>
            <div class="grid">
              {#each list as f (f.id)}<button type="button" class="t" class:on={inside.has(f.id)} aria-pressed={inside.has(f.id)} onclick={() => toggle(f.id)}><b>{f.id}</b><span class="l">{f.name}</span></button>{/each}
            </div>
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
  .t { position: relative; border: 0; border-radius: 0; background: #363636; color: var(--bright); text-align: left; padding: 6px 8px; display: flex; flex-direction: column; justify-content: space-between; font: inherit; }
  .t.e { background: #141414; }
  .t b { font-size: 16px; line-height: 1; }
  .t .n { position: absolute; right: 7px; top: 6px; font: 10px var(--mono); color: #a0a0a0; }
  .t .l { font-size: 11px; color: #bdbdbd; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .t.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 2px var(--sel); }
  .t.on .l { color: var(--sel); }
</style>
