<script lang="ts">
  // MA3 MAtricks window (prototype, thread "Bring MAtricks up to MA3"):
  // controls only, the result shows in the Selection grid's MAtricks view.
  // Sections Grid / Layers / Shuffle as on MA3's title bar, one column per
  // axis (X red, Y blue, Z green), Active keeps the settings while off.
  import { calc } from '../lib/calc.svelte';
  import { engine } from '../lib/engine.svelte';
  import { mxp } from '../lib/mxProto.svelte';
  import { AXIS_COLOUR, AXIS_IDS, LAYERS, place, type AxisId, type LayerId, type MxAxis } from '../lib/mx';
  import { ALIGNS } from '../lib/matricks';
  import { NO_MATRICKS, type Align } from '../lib/types';

  const m = $derived(mxp.mx);
  const prog = $derived(engine.snap?.state.programmer);
  const sel = $derived(prog?.selection ?? []);
  const align = $derived<Align>(({ ...NO_MATRICKS, ...(prog?.matricks ?? {}) }).align);
  const cells = $derived<[number, number, number][]>(engine.snap?.selection?.grid?.map(([, x, y]) => [x, y, 0] as [number, number, number]) ?? sel.map((_, k) => [k, 0, 0] as [number, number, number]));
  const places = $derived(place(m, cells));
  const unitsOf = (a: AxisId) => (places[0]?.[a].units ?? 0);

  type Sec = 'grid' | 'layers' | 'shuffle';
  const SECS: { id: Sec; name: string }[] = [{ id: 'grid', name: 'Grid' }, { id: 'layers', name: 'Layers' }, { id: 'shuffle', name: 'Shuffle' }];
  let open = $state<Record<Sec, boolean>>({ grid: true, layers: true, shuffle: false });
  // Large shows two sections at once, three when the window is tall; opening one more closes the oldest.
  let order = $state<Sec[]>(['grid', 'layers']);
  let tab = $state<Sec>('grid');
  let shown = $state<Record<AxisId, boolean>>({ x: true, y: true, z: false });
  let axisTab = $state<AxisId>('x');

  let W = $state(0), H = $state(0);
  // Large: every open section stacked; medium: one section at a time (the
  // section keys act as tabs); small: one section and one axis at a time.
  const size = $derived(W >= 640 && H >= 420 ? 'large' : W >= 440 && H >= 240 ? 'medium' : 'small');
  const maxOpen = $derived(H >= 560 ? 3 : 2);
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
  const setAxis = (a: AxisId, p: Partial<MxAxis>) => { mxp.mx.axes[a] = { ...mxp.mx.axes[a], ...p }; mxp.from = null; };
  const num = (v: number) => (v > 1 ? String(v) : '–');
  function bump(a: AxisId, k: 'block' | 'group' | 'wings' | 'width', d: number) {
    const v = Math.max(1, Math.min(99, (m.axes[a][k] <= 1 ? 1 : m.axes[a][k]) + d));
    setAxis(a, { [k]: v <= 1 ? 0 : v });
  }
  function typeIn(e: MouseEvent, title: string, value: number, apply: (v: number) => void, opts: { min?: number; max?: number; integer?: boolean; none?: () => void } = {}) {
    calc.open({ title, value, min: opts.min ?? 0, max: opts.max ?? 99, integer: opts.integer ?? true, anchor: (e.currentTarget as Element).getBoundingClientRect(),
      specials: opts.none ? [{ label: 'None', sub: 'off', run: opts.none }] : [], apply });
  }
  // Next / Prev along one axis: none = all, then 1..n, then all again.
  function stepBy(a: AxisId, d: number) {
    const n = unitsOf(a), s = m.axes[a].step;
    if (!n) return;
    const next = s === null ? (d > 0 ? 0 : n - 1) : s + d;
    setAxis(a, { step: next < 0 || next >= n ? null : next });
  }
  const anyStep = $derived(AXIS_IDS.some((a) => m.axes[a].step !== null));

  function setLayer(a: AxisId, l: LayerId, r: [number, number] | null) { mxp.mx.layers[a] = { ...mxp.mx.layers[a], [l]: r }; mxp.from = null; }
  function layerIn(e: MouseEvent, a: AxisId, l: (typeof LAYERS)[number], end: 0 | 1) {
    const r = m.layers[a][l.id];
    typeIn(e, `${l.name} ${end ? 'To' : 'From'} ${a.toUpperCase()}`, r?.[end] ?? 0, (v) => {
      const n: [number, number] = r ? [...r] : [0, 0];
      n[end] = v;
      setLayer(a, l.id, n);
    }, { max: l.max, integer: false, none: () => setLayer(a, l.id, null) });
  }
  const fmt = (v: number, l: LayerId) => (l === 'phase' ? `${Math.round(v)}°` : l === 'speed' ? String(Math.round(v)) : `${+v.toFixed(2)}`);
  const seed = () => 1 + Math.floor(Math.random() * 32766);
  const reshuffle = () => { for (const a of AXIS_IDS) if (cells.length) setAxis(a, { shuffle: seed() }); };
  const setAlign = (a: Align) => engine.fire({ cmd: 'set_matricks', matricks: { ...NO_MATRICKS, ...(prog?.matricks ?? {}), align: a } });
  let alignOpen = $state(false);
</script>

<div class="mx {size}" class:off={!m.active} bind:clientWidth={W} bind:clientHeight={H}>
  <div class="bar">
    <button type="button" class="tile c act" class:on={m.active} onclick={() => (mxp.mx.active = !m.active)} aria-pressed={m.active}>{m.active ? 'Active' : 'Inactive'}</button>
    {#if size === 'small'}
      <button type="button" class="tile c sk sel" onclick={() => (tab = SECS[(SECS.findIndex((x) => x.id === tab) + 1) % SECS.length].id)} aria-label="Next section">{SECS.find((x) => x.id === tab)?.name} ▸</button>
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
    {#if size !== 'small'}<button type="button" class="tile c rs" onclick={() => mxp.reset()}>Reset</button>{/if}
  </div>

  <div class="tbl" style="--n:{axes.length}">
    <div class="hd"><span></span>{#each axes as a}<span class="ah" style="--ac:{AXIS_COLOUR[a]}">{a.toUpperCase()}{#if size === 'large'}<i>{unitsOf(a)} {unitsOf(a) === 1 ? 'line' : 'lines'}</i>{/if}</span>{/each}</div>
    {#if secOn('grid')}
      {#if size !== 'small'}
      <div class="r step">
        <span class="lab">Step<i>Next / Prev</i></span>
        {#each axes as a}
          <span class="cell">
            <button type="button" class="k" onclick={() => stepBy(a, -1)} aria-label="Prev {a}">−</button>
            <button type="button" class="tile c v" class:sel={m.axes[a].step !== null} onclick={(e) => typeIn(e, `Step ${a.toUpperCase()}`, (m.axes[a].step ?? -1) + 1, (v) => setAxis(a, { step: v < 1 ? null : Math.min(v, unitsOf(a)) - 1 }), { max: 99, none: () => setAxis(a, { step: null }) })}>{m.axes[a].step === null ? 'All' : `${m.axes[a].step + 1}/${unitsOf(a)}`}</button>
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
              <button type="button" class="tile c v" class:sel={m.axes[a][r.key] > 1} onclick={(e) => typeIn(e, `${a.toUpperCase()}${r.name}`, m.axes[a][r.key], (v) => setAxis(a, { [r.key]: v <= 1 ? 0 : v }), { none: () => setAxis(a, { [r.key]: 0 }) })}>{num(m.axes[a][r.key])}</button>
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
            {@const r = m.layers[a][l.id]}
            <span class="cell ly">
              <button type="button" class="tile c v" class:sel={!!r} onclick={(e) => layerIn(e, a, l, 0)}>{r ? fmt(r[0], l.id) : '–'}</button>
              <button type="button" class="sw" disabled={!r} onclick={() => r && setLayer(a, l.id, [r[1], r[0]])} aria-label="Swap From and To">⇄</button>
              <button type="button" class="tile c v" class:sel={!!r} onclick={(e) => layerIn(e, a, l, 1)}>{r ? fmt(r[1], l.id) : '–'}</button>
            </span>
          {/each}
        </div>
      {/each}
    {/if}
    {#if secOn('shuffle')}
      {#if size === 'large' && (secOn('grid') || secOn('layers'))}<div class="sub">Shuffle, Shift, Invert</div>{/if}
      <div class="r">
        <span class="lab">Shuffle<i>seed, same order every time</i></span>
        {#each axes as a}
          <span class="cell">
            <button type="button" class="tile c v wide" class:sel={m.axes[a].shuffle > 0} onclick={(e) => typeIn(e, `${a.toUpperCase()}Shuffle`, m.axes[a].shuffle, (v) => setAxis(a, { shuffle: v }), { max: 32767, none: () => setAxis(a, { shuffle: 0 }) })}>{m.axes[a].shuffle || '–'}</button>
            <button type="button" class="k" onclick={() => setAxis(a, { shuffle: seed() })} aria-label="New seed {a}">⟳</button>
          </span>
        {/each}
      </div>
      <div class="r">
        <span class="lab">Shift<i>move along the axis</i></span>
        {#each axes as a}
          <span class="cell">
            <button type="button" class="k" onclick={() => setAxis(a, { shift: m.axes[a].shift - 1 })} aria-label="Shift {a} back">−</button>
            <button type="button" class="tile c v" class:sel={m.axes[a].shift !== 0} onclick={(e) => typeIn(e, `${a.toUpperCase()}Shift`, m.axes[a].shift, (v) => setAxis(a, { shift: v }), { min: -99, none: () => setAxis(a, { shift: 0 }) })}>{m.axes[a].shift || '–'}</button>
            <button type="button" class="k" onclick={() => setAxis(a, { shift: m.axes[a].shift + 1 })} aria-label="Shift {a} on">+</button>
          </span>
        {/each}
      </div>
      <div class="r">
        <span class="lab">Invert<i>{m.invertStyle === 'pantilt' ? 'Pan + Tilt' : m.invertStyle === 'all' ? 'all attributes' : m.invertStyle === 'pan' ? 'Pan' : 'Tilt'}</i></span>
        {#each axes as a}
          <span class="cell"><button type="button" class="tile c v wide2" class:sel={m.axes[a].invert} onclick={() => setAxis(a, { invert: !m.axes[a].invert })}>{m.axes[a].invert ? `Invert ${a.toUpperCase()}` : 'Off'}</button></span>
        {/each}
      </div>
      {#if size !== 'small'}
        <div class="opts">
          <span class="ol">Shuffle mode</span>
          {#each ['auto', 'linked', 'unlinked'] as const as s}<button type="button" class="tile c o" class:sel={m.shuffleMode === s} onclick={() => (mxp.mx.shuffleMode = s)}>{s[0].toUpperCase() + s.slice(1)}</button>{/each}
          <span class="ol">Invert style</span>
          {#each [['pan', 'Pan'], ['tilt', 'Tilt'], ['pantilt', 'P+T'], ['all', 'All']] as const as [s, n]}<button type="button" class="tile c o" class:sel={m.invertStyle === s} onclick={() => (mxp.mx.invertStyle = s)}>{n}</button>{/each}
          <span class="ol">Transform</span>
          <button type="button" class="tile c o" class:sel={m.transform === 'mirror'} onclick={() => (mxp.mx.transform = m.transform === 'mirror' ? 'none' : 'mirror')}>Mirror</button>
        </div>
      {/if}
    {/if}
  </div>

  <div class="foot">
    <button type="button" class="k f" onclick={() => stepBy(axes[0] ?? 'x', -1)}>Prev</button>
    <button type="button" class="k f" class:go={!anyStep} onclick={() => { for (const a of AXIS_IDS) setAxis(a, { step: null }); }}>All</button>
    <button type="button" class="k f" onclick={() => stepBy(axes[0] ?? 'x', 1)}>Next</button>
    <span class="sp"></span>
    {#if size !== 'small'}<button type="button" class="tile c shf" onclick={reshuffle}>Shuffle</button>
    <span class="alw">
      <button type="button" class="tile c al" class:sel={align !== 'off'} onclick={() => (alignOpen = !alignOpen)}>Align <b class="m">{ALIGNS.find((x) => x.id === align)?.sym}</b></button>
      {#if alignOpen}
        <span class="alpop">
          {#each ALIGNS as x}<button type="button" class="tile c" class:sel={align === x.id} onclick={() => { setAlign(x.id); alignOpen = false; }}><b class="m">{x.sym}</b><i>{x.name}</i></button>{/each}
        </span>
      {/if}
    </span>{:else}<button type="button" class="tile c rs" onclick={() => mxp.reset()}>Reset</button>{/if}
  </div>
</div>

<style>
  .mx { height: 100%; display: flex; flex-direction: column; gap: 3px; padding: 3px; min-height: 0; overflow: hidden; }
  .mx.off .tbl { opacity: .45; }
  .bar, .foot, .axtabs { display: flex; gap: 2px; flex: none; }
  .bar > .tile, .axtabs > .tile { height: 34px; padding: 0 10px; font-size: 12px; }
  .sp { flex: 1; }
  .act.on { border-color: var(--run-line); color: var(--run); }
  .act:not(.on) { color: var(--warn); }
  .sk { min-width: 62px; }
  .ax { width: 34px; padding: 0 !important; color: var(--dim); font-weight: 700; }
  .ax.on { background: color-mix(in srgb, var(--ac) 30%, #1a1a1a); border-color: var(--ac); color: #fff; }
  .axtabs .ax { flex: 1; }
  .tbl { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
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
  .v.wide2 { font-family: inherit; font-size: 12px; }
  .k { width: 34px; flex: none; background: #1b1b1b; border: 1px solid #333; color: #d6d6d6; border-radius: 2px; font-size: 15px; padding: 0; }
  .k.go { border-color: var(--sel-line); color: var(--sel); }
  .sw { width: 22px; flex: none; background: none; border: 0; color: var(--dim); font-size: 13px; padding: 0; }
  .sw:disabled { opacity: .3; }
  .sub { font-size: 10px; color: var(--dim); text-transform: uppercase; letter-spacing: .04em; padding: 5px 4px 1px; flex: none; }
  .opts { display: flex; gap: 2px; flex: none; align-items: stretch; height: 32px; }
  .ol { font-size: 10px; color: var(--dim); text-transform: uppercase; letter-spacing: .04em; align-self: center; padding: 0 4px 0 8px; white-space: nowrap; }
  .ol:first-child { padding-left: 4px; }
  .o { padding: 0 8px; font-size: 12px; }
  .foot { height: 40px; }
  .f { width: auto; min-width: 58px; padding: 0 10px; font-size: 13px; }
  .shf, .al { padding: 0 12px; font-size: 12px; height: 100%; }
  .al b { margin-left: 6px; font-size: 14px; }
  .alw { position: relative; display: flex; }
  .alpop { position: absolute; right: 0; bottom: 42px; display: grid; grid-template-columns: repeat(3, 84px); gap: 2px; background: #0d0d0d; border: 1px solid #3a3a3a; padding: 3px; z-index: 5; }
  .alpop .tile { height: 46px; flex-direction: column; gap: 2px; }
  .alpop i { font-style: normal; font-size: 10px; color: var(--dim); }
  /* Medium: no descriptions, slimmer keys. */
  .mx:not(.large) .lab i { display: none; }
  .mx:not(.large) .k { width: 28px; }
  .mx:not(.large) .opts .ol { display: none; }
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
</style>
