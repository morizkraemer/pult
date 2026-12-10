<script lang="ts">
  // MA3 MAtricks on the selection (board "10 MAtricks and Align"): Blocks,
  // Groups, Wings, Interleave, Shuffle, Align, Prev/All/Next, and a preview
  // of the selection with each fixture's Next step and fan weight.
  import { engine } from '../lib/engine.svelte';
  import { ALIGNS, AXES, activeOf, positionsOf, stepOfUnit, units, weight } from '../lib/matricks';
  import { calc } from '../lib/calc.svelte';
  import { focus, stepper } from '../lib/focus.svelte';
  import { NO_MATRICKS, type Align, type Axis, type Matricks } from '../lib/types';

  const prog = $derived(engine.snap?.state.programmer);
  const m = $derived<Matricks>({ ...NO_MATRICKS, ...(prog?.matricks ?? {}) });
  const sel = $derived(prog?.selection ?? []);
  const step = $derived(prog?.step ?? null);
  const steps = $derived(engine.snap?.selection?.steps ?? sel.length);

  type Key = 'blocks' | 'groups' | 'wings' | 'interleave';
  const ROWS: { key: Key; name: string; info: string }[] = [
    { key: 'blocks', name: 'Blocks', info: 'neighbours that act as one' },
    { key: 'groups', name: 'Groups', info: 'the fan restarts every n' },
    { key: 'wings', name: 'Wings', info: 'mirror the fan n times' },
    { key: 'interleave', name: 'Interleave', info: 'Next takes every n-th' },
  ];
  const set = (patch: Partial<Matricks>) => engine.fire({ cmd: 'set_matricks', matricks: { ...m, ...patch } });
  const bump = (k: Key, d: number) => { const v = Math.max(0, Math.min(99, (m[k] <= 1 ? 1 : m[k]) + d)); set({ [k]: v <= 1 ? 0 : v }); };
  // Tap the number: type it (MA3 calculator); None / Off = 0.
  const typeIn = (r: { key: Key; name: string }, e: MouseEvent) => {
    const steps = stepper(0.02);
    focus.set({ id: `mx:${r.key}`, label: r.name, text: () => (m[r.key] > 1 ? String(m[r.key]) : 'Off'),
      turn: (d) => { const n = steps(d); if (n) bump(r.key, n); }, calc: () => openMx(r, at) });
    const at = (e.currentTarget as Element).getBoundingClientRect();
    openMx(r, at);
  };
  const openMx = (r: { key: Key; name: string }, at: DOMRect) => calc.open({
    title: `MAtricks ${r.name}`, value: m[r.key] > 1 ? m[r.key] : 0, min: 0, max: 99, integer: true,
    anchor: at,
    specials: [{ label: 'None', sub: 'off', run: () => set({ [r.key]: 0 }) }],
    apply: (v) => set({ [r.key]: v <= 1 ? 0 : v }),
  });
  const seed = () => 1 + Math.floor(Math.random() * 0x7ffffffe);

  // Preview: the selection in MAtricks order (grid lines, Shuffle), the
  // step each fixture is in, and its fan weight among the active ones.
  const cells = $derived<[number, number][]>(engine.snap?.selection?.grid?.map(([, x, y]) => [x, y] as [number, number]) ?? sel.map((_, k) => [k, 0] as [number, number]));
  // MAtricks count grid lines, not fixtures: say so when that differs (a
  // 2-column grid gives Blocks only 2 things to group).
  const lines = $derived.by(() => {
    const c = ([x, y]: [number, number]) => (m.axis === 'y' ? y : m.axis === 'xy' ? x + y : x);
    return new Set(cells.map(c)).size;
  });
  const lineName = $derived(m.axis === 'y' ? 'rows (Y)' : m.axis === 'xy' ? 'diagonals (X+Y)' : 'columns (X)');
  const preview = $derived.by(() => {
    const us = units(m, cells);
    const all = activeOf(m, us, null);
    const act = activeOf(m, us, step);
    const pos = positionsOf(m, act.map((i) => us[i]));
    const t = new Map(act.map((i, j) => [i, pos[j]]));
    return all.map((i) => ({ id: sel[i], step: stepOfUnit(m, us[i]), on: t.has(i), w: t.has(i) ? (m.align === 'off' ? t.get(i)! : weight(m.align, t.get(i)!)) : 0 }));
  });

  // Sizes (boards 15A-C rules): large as board 10; medium has lower rows and
  // no descriptions; small shows one section at a time behind tabs and drops
  // the preview (the fixture sheet and stage show the result).
  let W = $state(0), H = $state(0);
  // Controls must fit without scrolling (MA3 scrolls lists, not control
  // windows), so the size classes here go by the height the layouts need.
  const size = $derived(W >= 760 && H >= 560 ? 'large' : W >= 470 && H >= 420 ? 'medium' : 'small');
  type Sec = 'mx' | 'grid' | 'align' | 'step';
  let sec = $state<Sec>('mx');
  const SECS: { id: Sec; name: string }[] = [{ id: 'mx', name: 'MAtricks' }, { id: 'grid', name: 'Grid' }, { id: 'align', name: 'Align' }, { id: 'step', name: 'Step' }];
  const shows = (x: Sec) => size !== 'small' || sec === x;
</script>

<div class="mx {size}" bind:clientWidth={W} bind:clientHeight={H}>
  {#if size === 'small'}
    <div class="tabs" role="tablist">
      {#each SECS as t}
        <button type="button" role="tab" class="tab" class:on={sec === t.id} aria-selected={sec === t.id} onclick={() => (sec = t.id)}>{t.name}</button>
      {/each}
    </div>
  {/if}
  <div class="ctl">
    {#if shows('mx')}
    {#if sel.length > 1 && lines < sel.length && size !== 'medium'}
      <div class="hint" title="MAtricks count lines of the selection grid. Change the direction in Grid.">Counting {lines} {lineName}, not {sel.length} fixtures{size === 'small' ? '' : ' · change in Grid'}</div>
    {/if}
    {#each ROWS as r}
      <div class="row">
        <div class="tile lab">{#if size === 'large'}<span class="n">{r.name.toUpperCase()}</span><span class="l">{r.info}</span>{:else}<span class="l">{r.name}</span>{/if}</div>
        <button type="button" class="k" onclick={() => bump(r.key, -1)} aria-label="Less {r.name}">−</button>
        <button type="button" class="tile c m val" class:sel={m[r.key] > 1} onclick={(e) => typeIn(r, e)} aria-label="Type {r.name}">{m[r.key] > 1 ? m[r.key] : 'Off'}</button>
        <button type="button" class="k" onclick={() => bump(r.key, 1)} aria-label="More {r.name}">+</button>
      </div>
    {/each}
    <div class="row3">
      <button type="button" class="tile c" class:sel={m.shuffle !== 0} onclick={() => set({ shuffle: m.shuffle ? 0 : seed() })}>{m.shuffle ? 'Shuffle on' : 'Shuffle'}</button>
      <button type="button" class="tile c" disabled={!m.shuffle} onclick={() => set({ shuffle: seed() })}>Reshuffle</button>
      <button type="button" class="tile c" onclick={() => set({ ...NO_MATRICKS })}>Reset</button>
    </div>
    {/if}
    {#if shows('grid')}
    <div class="lbl">Count along the selection grid{#if size === 'medium' && sel.length > 1 && lines < sel.length}<span class="hint-in"> · counting {lines} {lineName}, not {sel.length} fixtures</span>{/if}</div>
    <div class="row3">
      {#each AXES as a}
        <button type="button" class="tile c" class:sel={m.axis === a.id} onclick={() => set({ axis: a.id as Axis })}>{a.name}</button>
      {/each}
    </div>
    {/if}
    {#if shows('align')}
    <div class="lbl">{size === 'large' ? 'Align: how far each fixture moves when you turn an encoder' : 'Align'}</div>
    <div class="row6">
      {#each ALIGNS as a}
        <button type="button" class="tile c al" class:sel={m.align === a.id} onclick={() => set({ align: a.id as Align })}><span class="m sym">{a.sym}</span><span class="an">{a.name}</span></button>
      {/each}
    </div>
    {/if}
    {#if shows('step')}
    <div class="lbl">Step through {#if steps}<span class="dim">· {step === null ? 'all' : `step ${step + 1} of ${steps}`}</span>{/if}</div>
    <div class="row3">
      <button type="button" class="k" onclick={() => engine.fire({ cmd: 'select_prev' })}>Prev</button>
      <button type="button" class="k" class:go={step === null} onclick={() => engine.fire({ cmd: 'select_all' })}>All</button>
      <button type="button" class="k" onclick={() => engine.fire({ cmd: 'select_next' })}>Next</button>
    </div>
    {/if}
  </div>
  {#if size !== 'small'}
  <div class="pv">
    <div class="lbl">Selection preview · bar = fan weight{m.align === 'off' ? ' (At x Thru y)' : ' (Align)'}, number below = Next step</div>
    {#if !sel.length}<div class="dim empty">Select fixtures to see how MAtricks split them.</div>{/if}
    <div class="bars">
      {#each preview as f, k (k)}
        <div class="fx" class:off={!f.on}>
          <div class="bar"><div class="fill" class:neg={f.w < 0} style="height:{Math.round(Math.abs(f.w) * 100)}%"></div></div>
          <div class="m id">{f.id}</div>
          <div class="m dim st">{f.step + 1}</div>
        </div>
      {/each}
    </div>
  </div>
  {/if}
</div>

<style>
  .mx { height: 100%; display: flex; gap: 2px; min-height: 0; overflow: auto; flex-wrap: wrap; align-content: flex-start; }
  .ctl { flex: 1 1 330px; max-width: 460px; display: flex; flex-direction: column; gap: 2px; padding: 3px; }
  .row { display: flex; gap: 2px; }
  .lab { flex: 1; height: 50px; min-width: 0; }
  .val { width: 56px; height: 50px; font-size: 16px; }
  .k { width: 50px; height: 50px; background: #1b1b1b; border: 1px solid #333; color: #d6d6d6; border-radius: 2px; font-size: 16px; }
  .k.go { border-color: var(--sel-line); color: var(--sel); }
  .row3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 2px; }
  .row3 > * { height: 50px; width: auto; }
  .row5 { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 2px; }
  .row6 { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 2px; }
  .al { height: 52px; flex-direction: column; justify-content: center; gap: 2px; }
  .sym { font-size: 15px; }
  .an { font-size: 10px; }
  .hint-in { color: var(--sel); text-transform: none; letter-spacing: 0; }
  .hint { font-size: 11px; color: var(--sel); padding: 2px 4px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; flex: none; }
  .lbl { font-size: 10px; color: var(--dim); text-transform: uppercase; letter-spacing: .04em; padding: 8px 4px 2px; }
  .pv { flex: 1 1 220px; min-width: 0; padding: 3px 8px; }
  .bars { display: grid; grid-template-columns: repeat(auto-fill, minmax(34px, 1fr)); gap: 4px; }
  .fx { display: flex; flex-direction: column; gap: 2px; }
  .bar { height: 64px; background: #161616; border: 1px solid #2a2a2a; position: relative; }
  .fill { position: absolute; left: 0; right: 0; bottom: 0; background: #e58b7f; }
  /* Align / : this fixture moves the other way. */
  .fill.neg { background: #7fa8e5; }
  .id { font-size: 11px; text-align: center; color: var(--sel); }
  .st { font-size: 10px; text-align: center; }
  .fx.off .id { color: #5a5a5a; }
  .fx.off .fill { background: #333; }
  .empty { padding: 10px 4px; }
  .tabs { flex: 1 0 100%; display: flex; gap: 2px; padding: 3px 3px 0; }
  .tab { flex: 1; min-width: 0; height: 30px; border: 1px solid var(--tile-line); border-bottom: 0; background: #151515; color: var(--dim);
    font-size: 11px; border-radius: 2px 2px 0 0; white-space: nowrap; }
  .tab.on { background: #1c1c1c; color: var(--sel); border-color: #4a4a4a; }
  .mx:not(.large) .lab, .mx:not(.large) .val, .mx:not(.large) .k, .mx:not(.large) .row3 > * { height: 38px; }
  .mx:not(.large) .lab { justify-content: center; }
  .mx:not(.large) .al { height: 44px; }
  .mx:not(.large) .lbl { padding-top: 5px; }
  /* Small: one section fills the window; its rows share the height. */
  .small { flex-wrap: nowrap; flex-direction: column; overflow: hidden; }
  .small .tabs { flex: none; }
  .small .ctl { max-width: none; flex: 1; min-height: 0; }
  .small .row, .small .row3, .small .row6 { flex: 1 1 0; min-height: 26px; max-height: 54px; }
  .small .row > *, .small .row3 > *, .small .row6 > * { height: auto; }
  .small .lbl { display: none; }
  .small .k { width: 44px; }
</style>
