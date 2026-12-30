<script lang="ts">
  // MA3 MAtricks window (board v1 on the thread canvas): controls only, the
  // result shows in the Selection grid's MAtricks view. Sections Grid /
  // Layers / Shuffle as on MA3's title bar, one column per axis (X red, Y
  // blue, Z green). Active off keeps the settings but the selection acts
  // plain. The X step is the programmer's Next / Prev.
  // With `source` (Edit MAtricks n) the same controls change a pool object:
  // no steps, line counts or Next / Prev, those belong to a selection.
  import { calc, type CalcKey } from '../lib/calc.svelte';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { engine } from '../lib/engine.svelte';
  import { matricks, type MatricksSource } from '../lib/matricksState.svelte';
  import { axisUsed, ALIGNS, AXIS_COLOUR, AXIS_IDS, LAYERS, places, type AxisId } from '../lib/matricks';
  import type { Align, MatricksAxis, MatricksLayer } from '../lib/types';
  import PickDropdown from '../components/PickDropdown.svelte';
  import Icon from '../components/Icon.svelte';

  // plain: Layers first, only X until another axis is used (a preset's settings).
  // turns: it has an Align (how an encoder turn spreads); a preset has no use for one.
  let { source, plain = false, title, turns = true }: { source?: MatricksSource; plain?: boolean; title?: string; turns?: boolean } = $props();
  const src = $derived<MatricksSource>(source ?? matricks);
  const m = $derived(src.m);
  const prog = $derived(engine.snap?.state.programmer);
  const sel = $derived(prog?.selection ?? []);
  const align = $derived<Align>(m.align);
  const cells = $derived<[number, number, number][]>(engine.snap?.selection?.grid?.map(([, x, y, z]) => [x, y, z ?? 0] as [number, number, number]) ?? sel.map((_, k) => [k, 0, 0] as [number, number, number]));
  const ps = $derived(places(m, cells));
  const K = { x: 0, y: 1, z: 2 } as const;
  const unitsOf = (a: AxisId) => (ps[0]?.[K[a]].units ?? 0);
  const stepOf = (a: AxisId): number | null => (a === 'x' ? (prog?.step ?? null) : (m[a].step ?? null));

  type Sec = 'grid' | 'layers' | 'shuffle';
  const SECS: { id: Sec; name: string }[] = [{ id: 'grid', name: 'Grid' }, { id: 'layers', name: 'Layers' }, { id: 'shuffle', name: 'Shuffle' }];
  // svelte-ignore state_referenced_locally
  const stored = !!source; // a pool object: shows everything it holds
  let open = $state<Record<Sec, boolean>>({ grid: true, layers: true, shuffle: stored });
  // Large shows two sections at once, three when the window is tall; opening one more closes the oldest.
  let order = $state<Sec[]>(stored ? ['grid', 'layers', 'shuffle'] : ['grid', 'layers']);
  // svelte-ignore state_referenced_locally
  let tab = $state<Sec>(plain ? 'layers' : 'grid');
  let shown = $state<Record<AxisId, boolean>>(plain ? { x: true, y: axisUsed(src.m.y), z: axisUsed(src.m.z) } : { x: true, y: true, z: stored });
  let axisTab = $state<AxisId>('x');

  let rawW = $state(0), rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  // Large: every open section stacked; medium: one section at a time (the
  // section keys act as tabs); small: one section and one axis at a time.
  const size = $derived(W >= 640 && H >= 420 ? 'large' : W >= 440 && H >= 240 ? 'medium' : 'small');
  const maxOpen = $derived(stored || H >= 560 ? 3 : 2);
  const secOn = (s: Sec) => (size === 'large' ? open[s] : tab === s);
  const axes = $derived(size === 'small' ? [axisTab] : AXIS_IDS.filter((a) => shown[a]));
  function secKey(s: Sec) {
    if (size !== 'large') { tab = s; return; }
    if (open[s]) { open[s] = false; order = order.filter((x) => x !== s); return; }
    order = [...order, s];
    while (order.length > maxOpen) { open[order[0]] = false; order = order.slice(1); }
    open[s] = true;
  }

  const ROWS: { key: 'block' | 'group' | 'wings' | 'width'; name: string; info: string }[] = [
    { key: 'block', name: 'Block', info: 'neighbours act as one' },
    { key: 'group', name: 'Group', info: 'fan restarts every n' },
    { key: 'wings', name: 'Wings', info: 'fan mirrors n times' },
    { key: 'width', name: 'Width', info: 'fold into rows of n' },
  ];
  const setAxis = (a: AxisId, p: Partial<MatricksAxis>) => src.set({ ...m, [a]: { ...m[a], ...p } });
  const num = (v: number) => (v > 1 ? String(v) : '–');
  function bump(a: AxisId, k: 'block' | 'group' | 'wings' | 'width', d: number) {
    const v = Math.max(1, Math.min(99, (m[a][k] <= 1 ? 1 : m[a][k]) + d));
    setAxis(a, { [k]: v <= 1 ? 0 : v });
  }
  type TypeOpts = { min?: number; max?: number; integer?: boolean; none?: () => void; ready?: CalcKey[]; thru?: boolean; thruApply?: (v: number, thru?: number) => void; unit?: string };
  function typeIn(e: MouseEvent, title: string, value: number, apply: (v: number) => void, opts: TypeOpts = {}) {
    calc.open({ title, value, min: opts.min ?? 0, max: opts.max ?? 99, integer: opts.integer ?? true, unit: opts.unit, thru: opts.thru, anchor: (e.currentTarget as Element).getBoundingClientRect(),
      specials: [...(opts.ready ?? []), ...(opts.none ? [{ label: 'None', sub: 'off', run: opts.none }] : [])],
      apply: (v, thru) => (opts.thruApply ? opts.thruApply(v, thru) : apply(v)) });
  }
  // Ready values beside the pad (MA3 Specials), per field.
  const keys = (vs: [string, () => void, string?][]): CalcKey[] => vs.map(([label, run, sub]) => ({ label, sub, run }));
  const GRID_READY: Record<'block' | 'group' | 'wings' | 'width', [number, string?][]> = {
    block: [[2, 'pairs'], [3], [4], [6]],
    group: [[2], [3], [4], [5], [6], [8]],
    wings: [[2, 'mirror once'], [3], [4], [6]],
    width: [[2, 'odd / even'], [3], [4], [5], [6], [8]],
  };
  const gridReady = (a: AxisId, k: keyof typeof GRID_READY) => keys(GRID_READY[k].map(([v, sub]) => [String(v), () => setAxis(a, { [k]: v }), sub]));
  /** A whole wave stops one line short (MA3's 360: the last line does not land on the first one's phase). */
  const short = (a: AxisId, span: number) => { if (stored) return span; const n = Math.max(1, unitsOf(a)); return (span * (n - 1)) / n; };
  function layerReady(a: AxisId, l: MatricksLayer): CalcKey[] {
    const set = (from: number, to: number) => () => setLayer(a, l, [from, to]);
    switch (l) {
      case 'phase': return keys([
        ['0 Thru 360', set(0, short(a, 360)), 'even, a full wave'], ['0 Thru 180', set(0, 180), 'half wave'], ['0 Thru 90', set(0, 90), 'quarter'],
        ['360 Thru 0', set(360, 360 - short(a, 360)), 'reversed'], ['0 Thru 720', set(0, short(a, 720)), 'two waves'], ['180', set(180, 180), 'all, half off'],
      ]);
      case 'speed': return keys([['60 Thru 120', set(60, 120), 'faster along'], ['120 Thru 60', set(120, 60)], ['60 BPM', set(60, 60)], ['120 BPM', set(120, 120)], ['30 Thru 240', set(30, 240)]]);
      default: return keys([['0 Thru 1', set(0, 1)], ['0 Thru 2', set(0, 2)], ['0 Thru 5', set(0, 5)], ['2 Thru 0', set(2, 0), 'reversed'], ['0 Thru 2 Thru 0', () => setAxis(a, { wings: 2, [l]: [0, 2] }), 'Wings 2: out from the middle']]);
    }
  }
  // Next / Prev along one axis: none = all, then 1..n, then all again.
  // X is the programmer's step (Next / Prev keys), Y and Z live here.
  function setStep(a: AxisId, step: number | null) {
    if (a === 'x') engine.fire(step === null ? { cmd: 'select_all' } : { cmd: 'select_step', step });
    else setAxis(a, { step });
  }
  function stepBy(a: AxisId, d: number) {
    const n = unitsOf(a), s = stepOf(a);
    if (!n) return;
    const next = s === null ? (d > 0 ? 0 : n - 1) : s + d;
    setStep(a, next < 0 || next >= n ? null : next);
  }
  const anyStep = $derived(AXIS_IDS.some((a) => stepOf(a) !== null));
  function allSteps() {
    if (prog?.step != null) engine.fire({ cmd: 'select_all' });
    if (m.y.step != null || m.z.step != null) src.set({ ...m, y: { ...m.y, step: null }, z: { ...m.z, step: null } });
  }

  const setLayer = (a: AxisId, l: MatricksLayer, r: [number, number] | null) => setAxis(a, { [l]: r });
  function layerIn(e: MouseEvent, a: AxisId, l: (typeof LAYERS)[number], end: 0 | 1) {
    const r = m[a][l.id];
    typeIn(e, `${l.name} ${end ? 'To' : 'From'} ${a.toUpperCase()}`, r?.[end] ?? 0, (v) => {
      const n: [number, number] = r ? [r[0], r[1]] : [0, 0];
      n[end] = v;
      setLayer(a, l.id, n);
    }, { max: l.max, integer: false, unit: l.unit, none: () => setLayer(a, l.id, null), ready: layerReady(a, l.id), thru: true,
      thruApply: (v, thru) => { if (thru !== undefined) { setLayer(a, l.id, [v, thru]); return; } const n: [number, number] = r ? [r[0], r[1]] : [0, 0]; n[end] = v; setLayer(a, l.id, n); } });
  }
  const fmt = (v: number, l: MatricksLayer) => (l === 'phase' ? `${Math.round(v)}°` : l === 'speed' ? String(Math.round(v)) : `${+v.toFixed(2)}`);
  const seed = () => 1 + Math.floor(Math.random() * 32766);
  // A new seed on every axis that already shuffles (X when none does).
  const reshuffle = () => { const on = AXIS_IDS.filter((a) => m[a].shuffle); const next = { ...m }; for (const a of on.length ? on : (['x'] as AxisId[])) next[a] = { ...m[a], shuffle: seed() }; src.set(next); };
  const setAlign = (a: Align) => src.set({ ...m, align: a });
  let alignAt = $state<DOMRect | null>(null);
</script>

{#snippet aligner()}
    <span class="alw">
      <button type="button" class="tile c al" class:sel={align !== 'off'} aria-haspopup="listbox" onclick={(e) => (alignAt = e.currentTarget.getBoundingClientRect())}
        oncontextmenu={(e) => { e.preventDefault(); alignAt = e.currentTarget.getBoundingClientRect(); }}>Align <b class="m">{ALIGNS.find((x) => x.id === align)?.sym}</b></button>
      {#if alignAt}
        <PickDropdown at={alignAt} onclose={() => (alignAt = null)} spec={() => ({ title: 'Align', choices: ALIGNS.map((x) => ({ words: x.id, no: x.sym, name: x.name, on: align === x.id })),
          onpick: (w) => w && setAlign(w as Align) })} />
      {/if}
    </span>
{/snippet}
<div class="mx {size}" class:off={!m.active} bind:clientWidth={rawW} bind:clientHeight={rawH}>
  <div class="bar" class:big={title !== undefined}>
    {#if title}<b class:s={size === 'small'}>{title}</b>{/if}
    <button type="button" class="tile c act" class:on={m.active} onclick={() => src.set({ ...m, active: !m.active })} aria-pressed={m.active}>{m.active ? 'Active' : 'Inactive'}</button>
    {#if size === 'small'}
      <button type="button" class="tile c sk sel" onclick={() => (tab = SECS[(SECS.findIndex((x) => x.id === tab) + 1) % SECS.length].id)} aria-label="Next section"><span class="iw">{SECS.find((x) => x.id === tab)?.name} <Icon n="right" /></span></button>
      <span class="sp"></span>
      {#each AXIS_IDS as a}
        <button type="button" class="tile c ax" class:on={axisTab === a} style="--ac:{AXIS_COLOUR[a]}" onclick={() => (axisTab = a)}>{a.toUpperCase()}</button>
      {/each}
    {:else}
    {#each SECS as s}
      <button type="button" class="tile c sk" class:sel={secOn(s.id)} onclick={() => secKey(s.id)}>{s.name}</button>
    {/each}
    <span class="sp"></span>
    {/if}
    {#if size !== 'small'}
      {#each AXIS_IDS as a}
        <button type="button" class="tile c ax" class:on={shown[a]} style="--ac:{AXIS_COLOUR[a]}" onclick={() => (shown[a] = !shown[a])} aria-pressed={shown[a]}>{a.toUpperCase()}</button>
      {/each}
    {/if}
    {#if stored && turns && size !== 'small'}{@render aligner()}{/if}
    {#if size !== 'small'}<button type="button" class="tile c rs" onclick={() => src.reset()}>Reset</button>{/if}
  </div>

  <div class="tbl" style="--n:{axes.length}">
    <div class="hd"><span></span>{#each axes as a}<span class="ah" style="--ac:{AXIS_COLOUR[a]}">{a.toUpperCase()}{#if size === 'large' && !stored}<i>{unitsOf(a)} {unitsOf(a) === 1 ? 'line' : 'lines'}</i>{/if}</span>{/each}</div>
    {#if secOn('grid')}
      {#if size !== 'small' && !stored}
      <div class="r step">
        <span class="lab">Step<i>Next / Prev</i></span>
        {#each axes as a}
          <span class="cell">
            <button type="button" class="k" onclick={() => stepBy(a, -1)} aria-label="Prev {a}">−</button>
            <button type="button" class="tile c v" class:sel={stepOf(a) !== null} onclick={(e) => typeIn(e, `Step ${a.toUpperCase()}`, (stepOf(a) ?? -1) + 1, (v) => setStep(a, v < 1 ? null : Math.min(v, unitsOf(a)) - 1), { max: 99, ready: keys([['All', () => setStep(a, null), 'every line'], ['1', () => setStep(a, 0), 'first'], ['Last', () => setStep(a, Math.max(0, unitsOf(a) - 1))]]) })}>{stepOf(a) === null ? 'All' : `${stepOf(a)! + 1}/${unitsOf(a)}`}</button>
            <button type="button" class="k" onclick={() => stepBy(a, 1)} aria-label="Next {a}">+</button>
          </span>
        {/each}
      </div>
      {/if}
      {#each ROWS as r}
        <div class="r">
          <span class="lab">{r.name}<i>{r.info}</i></span>
          {#each axes as a}
            <span class="cell">
              <button type="button" class="k" onclick={() => bump(a, r.key, -1)} aria-label="Less {r.name} {a}">−</button>
              <button type="button" class="tile c v" class:sel={m[a][r.key] > 1} onclick={(e) => typeIn(e, `${a.toUpperCase()}${r.name}`, m[a][r.key], (v) => setAxis(a, { [r.key]: v <= 1 ? 0 : v }), { none: () => setAxis(a, { [r.key]: 0 }), ready: gridReady(a, r.key) })}>{num(m[a][r.key])}</button>
              <button type="button" class="k" onclick={() => bump(a, r.key, 1)} aria-label="More {r.name} {a}">+</button>
            </span>
          {/each}
        </div>
      {/each}
    {/if}
    {#if secOn('layers')}
      {#if size === 'large' && secOn('grid')}<div class="sub">Layers · spread From → To along the axis</div>{/if}
      {#each LAYERS as l}
        <div class="r">
          <span class="lab">{l.name}<i>{l.unit === '°' ? 'degrees' : l.unit === 's' ? 'seconds' : l.unit}</i></span>
          {#each axes as a}
            {@const r = m[a][l.id]}
            <span class="cell ly">
              <button type="button" class="tile c v" class:sel={!!r} onclick={(e) => layerIn(e, a, l, 0)}>{r ? fmt(r[0], l.id) : '–'}</button>
              <button type="button" class="sw" disabled={!r} onclick={() => r && setLayer(a, l.id, [r[1], r[0]])} aria-label="Swap From and To"><Icon n="swap" /></button>
              <button type="button" class="tile c v" class:sel={!!r} onclick={(e) => layerIn(e, a, l, 1)}>{r ? fmt(r[1], l.id) : '–'}</button>
            </span>
          {/each}
        </div>
      {/each}
    {/if}
    {#if secOn('shuffle')}
      {#if size === 'large' && (secOn('grid') || secOn('layers'))}<div class="sub">Shuffle, Shift</div>{/if}
      <div class="r">
        <span class="lab">Shuffle<i>seed, same order every time</i></span>
        {#each axes as a}
          <span class="cell">
            <button type="button" class="tile c v wide" class:sel={m[a].shuffle > 0} onclick={(e) => typeIn(e, `${a.toUpperCase()}Shuffle`, m[a].shuffle, (v) => setAxis(a, { shuffle: v }), { max: 32767, none: () => setAxis(a, { shuffle: 0 }), ready: keys([['New seed', () => setAxis(a, { shuffle: seed() }), 'another order']]) })}>{m[a].shuffle || '–'}</button>
            <button type="button" class="k" onclick={() => setAxis(a, { shuffle: seed() })} aria-label="New seed {a}"><Icon n="refresh" /></button>
          </span>
        {/each}
      </div>
      <div class="r">
        <span class="lab">Shift<i>move along the axis</i></span>
        {#each axes as a}
          <span class="cell">
            <button type="button" class="k" onclick={() => setAxis(a, { shift: m[a].shift - 1 })} aria-label="Shift {a} back">−</button>
            <button type="button" class="tile c v" class:sel={m[a].shift !== 0} onclick={(e) => typeIn(e, `${a.toUpperCase()}Shift`, m[a].shift, (v) => setAxis(a, { shift: v }), { min: -99, none: () => setAxis(a, { shift: 0 }), ready: keys([['+1', () => setAxis(a, { shift: 1 })], ['-1', () => setAxis(a, { shift: -1 })], ['+2', () => setAxis(a, { shift: 2 })], ...(stored ? [] : [['Half', () => setAxis(a, { shift: Math.floor(unitsOf(a) / 2) }), 'start in the middle'] as [string, () => void, string]])]) })}>{m[a].shift || '–'}</button>
            <button type="button" class="k" onclick={() => setAxis(a, { shift: m[a].shift + 1 })} aria-label="Shift {a} on">+</button>
          </span>
        {/each}
      </div>
    {/if}
  </div>

  <!-- A pool object or preset has no steps: its keys are all above, the rows get the height. -->
  {#if !plain && (!stored || size === 'small')}
  <div class="foot">
    {#if !stored}<button type="button" class="k f" onclick={() => stepBy(axes[0] ?? 'x', -1)}>Prev</button>
    <button type="button" class="k f" class:go={!anyStep} onclick={allSteps}>All</button>
    <button type="button" class="k f" onclick={() => stepBy(axes[0] ?? 'x', 1)}>Next</button>{/if}
    <span class="sp"></span>
    {#if size !== 'small'}<button type="button" class="tile c shf" onclick={reshuffle}>Shuffle</button>
{@render aligner()}{:else}<button type="button" class="tile c rs" onclick={() => src.reset()}>Reset</button>{/if}
  </div>
  {/if}
</div>

<style>
  .mx { height: 100%; display: flex; flex-direction: column; gap: 3px; padding: 3px; min-height: 0; overflow: hidden; }
  .mx.off .tbl { opacity: .45; }
  .bar, .foot { display: flex; gap: 2px; flex: none; }
  .bar > .tile { height: 34px; padding: 0 10px; font-size: 12px; }
  .sp { flex: 1; }
  .act.on { border-color: var(--run-line); color: var(--run); }
  .act:not(.on) { color: var(--warn); }
  .sk { min-width: 62px; }
  .ax { width: 34px; padding: 0 !important; color: var(--dim); font-weight: 700; }
  .ax.on { background: color-mix(in srgb, var(--ac) 30%, #1a1a1a); border-color: var(--ac); color: #fff; }
  .tbl { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 2px; }
  .hd, .r { display: grid; grid-template-columns: minmax(64px, 1.1fr) repeat(var(--n), minmax(0, 1fr)); gap: 2px; }
  .hd { flex: none; }
  .ah { background: color-mix(in srgb, var(--ac) 35%, #141414); border-top: 2px solid var(--ac); color: #fff; font-weight: 700; font-size: 12px; text-align: center; padding: 3px 0; display: flex; justify-content: center; gap: 8px; align-items: baseline; }
  .ah i { font-style: normal; font-weight: 400; font-size: 10px; color: #d0d0d0; }
  .r { flex: 1 1 0; min-height: 28px; max-height: 40px; }
  .lab { display: flex; flex-direction: column; justify-content: center; padding: 0 6px; font-size: 12px; color: var(--text); background: #161616; border: 1px solid #262626; min-width: 0; overflow: hidden; white-space: nowrap; }
  .lab i { font-style: normal; font-size: 10px; color: var(--dim); overflow: hidden; text-overflow: ellipsis; }
  .cell { display: flex; gap: 2px; min-width: 0; }
  .cell > * { height: auto; }
  .v { flex: 1; min-width: 0; font-size: 14px; font-family: var(--mono); padding: 0 2px; }
  .k { width: 34px; flex: none; background: #1b1b1b; border: 1px solid #333; color: #d6d6d6; border-radius: 2px; font-size: 15px; padding: 0; }
  .k.go { border-color: var(--sel-line); color: var(--sel); }
  .sw { width: 22px; flex: none; background: none; border: 0; color: var(--dim); font-size: 13px; padding: 0; }
  .sw:disabled { opacity: .3; }
  .sub { font-size: 10px; color: var(--dim); text-transform: uppercase; letter-spacing: .04em; padding: 5px 4px 1px; flex: none; }
  .foot { height: 40px; }
  .f { width: auto; min-width: 58px; padding: 0 10px; font-size: 13px; }
  .shf, .al { padding: 0 12px; font-size: 12px; height: 100%; }
  .al b { margin-left: 6px; font-size: 14px; }
  .alw { position: relative; display: flex; }
  /* Medium: no descriptions, slimmer keys. */
  .mx:not(.large) .lab i { display: none; }
  .mx:not(.large) .k { width: 28px; }
  /* Small: one axis, section labels shortened. */
  .small .bar > .tile { padding: 0 6px; }
  .small .sk { min-width: 0; flex: 1; }
  .small .hd { display: none; }
  .small .foot { height: 32px; }
  .small .bar > .tile { height: 30px; }
  .small .ax { width: 30px; }
  .small .r { min-height: 20px; }
  .small .k { width: 26px; }
  .small .v { font-size: 13px; }
  .small .lab { font-size: 11px; padding: 0 4px; }
  .small .f { min-width: 0; flex: 1; padding: 0 4px; }
  .small .sk { flex: none; padding: 0 10px; }
  .small .foot .rs { padding: 0 8px; font-size: 12px; }
  /* In an editor: the section's header line, keys at full touch height. */
  .mx .bar.big { height: 51px; margin: -3px -3px 0; background: #1e1e1e; border-top: 3px solid #6a5a2c; }
  .bar.big b { box-sizing: border-box; flex: 1 1 214px; align-self: center; padding: 0 10px 0 14px; font-size: 15px; font-weight: 700; color: #fff; }
  .mx .bar.big > .tile { height: 48px; border-radius: 0; font-size: 13px; font-weight: 600; }
  .bar.big b.s { flex-basis: 148px; }
  .mx .bar.big > .ax { width: 48px; }
  .bar.big .al { height: 48px; white-space: nowrap; border-radius: 0; font-size: 13px; font-weight: 600; }
</style>
