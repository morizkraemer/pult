<script lang="ts">
  // MA3 MAtricks window (prototype, thread "Bring MAtricks up to MA3"):
  // controls only, the result shows in the Selection grid's MAtricks view.
  // One compact table: a row per property, a column per axis (X red, Y blue,
  // Z green). Tap a value = calculator (and the focused encoder turns it),
  // drag it up / down = change. Sections Grid / Layers / Shuffle as on MA3.
  import { calc } from '../lib/calc.svelte';
  import { engine } from '../lib/engine.svelte';
  import { focus, stepper } from '../lib/focus.svelte';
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
  const SECS: { id: Sec; name: string; rows: number }[] = [{ id: 'grid', name: 'Grid', rows: 5 }, { id: 'layers', name: 'Layers', rows: 4 }, { id: 'shuffle', name: 'Shuffle', rows: 4 }];
  let open = $state<Record<Sec, boolean>>({ grid: true, layers: true, shuffle: true });
  let tab = $state<Sec>('grid');
  let shown = $state<Record<AxisId, boolean>>({ x: true, y: true, z: false });
  let axisTab = $state<AxisId>('x');

  // Rows are 26 px; the window shows every open section when they fit,
  // else one section at a time (the section keys act as tabs). Under 380 px
  // wide it also shows one axis at a time.
  let W = $state(0), H = $state(0);
  const ROW = 24, BAR = 34, HEAD = 22;
  const need = $derived(SECS.filter((s) => open[s.id]).reduce((n, s) => n + s.rows * (ROW + 2) + 4, BAR + HEAD + 4));
  const narrow0 = $derived(W > 0 && W < 380);
  const tabs = $derived(narrow0 || (H > 0 && H < need));
  const narrow = $derived(W > 0 && W < 380);
  const secOn = (s: Sec) => (tabs ? tab === s : open[s]);
  const axes = $derived(narrow ? [axisTab] : AXIS_IDS.filter((a) => shown[a]));
  function secKey(s: Sec) { if (tabs) tab = s; else open[s] = !open[s]; }

  const ROWS: { key: 'block' | 'group' | 'wings' | 'width'; name: string }[] = [
    { key: 'block', name: 'Block' }, { key: 'group', name: 'Group' }, { key: 'wings', name: 'Wings' }, { key: 'width', name: 'Width' },
  ];
  const setAxis = (a: AxisId, p: Partial<MxAxis>) => { mxp.mx.axes[a] = { ...mxp.mx.axes[a], ...p }; mxp.from = null; };
  const count = (v: number) => (v > 1 ? String(v) : '–');
  const clampCount = (v: number) => { const n = Math.max(0, Math.min(99, Math.round(v))); return n <= 1 ? 0 : n; };

  // One number field: tap = focus + calculator, vertical drag = change by `step` per 14 px.
  type Field = { id: string; label: string; get: () => number; set: (v: number) => void; text: () => string; step?: number; min?: number; max?: number; integer?: boolean };
  function openCalc(f: Field, at: DOMRect) {
    calc.open({ title: f.label, value: f.get(), min: f.min ?? 0, max: f.max ?? 99, integer: f.integer ?? true, anchor: at,
      specials: [{ label: 'None', sub: 'off', run: () => f.set(0) }], apply: (v) => f.set(v) });
  }
  function field(node: HTMLElement, f: () => Field) {
    let y0 = 0, acc = 0, moved = false, id = -1;
    const down = (e: PointerEvent) => { y0 = e.clientY; acc = 0; moved = false; id = e.pointerId; node.setPointerCapture(id); };
    const move = (e: PointerEvent) => {
      if (e.pointerId !== id) return;
      const n = Math.trunc((y0 - e.clientY) / 14);
      if (n !== acc) { const F = f(); F.set(F.get() + (n - acc) * (F.step ?? 1)); acc = n; moved = true; }
    };
    const up = (e: PointerEvent) => {
      if (e.pointerId !== id) return;
      id = -1;
      if (moved) return;
      const F = f(), steps = stepper(0.02);
      focus.set({ id: F.id, label: F.label, text: F.text, turn: (d) => { const n = steps(d); if (n) F.set(F.get() + n * (F.step ?? 1)); }, calc: () => openCalc(F, node.getBoundingClientRect()) });
      openCalc(F, node.getBoundingClientRect());
    };
    node.addEventListener('pointerdown', down);
    node.addEventListener('pointermove', move);
    node.addEventListener('pointerup', up);
    return { destroy() { node.removeEventListener('pointerdown', down); node.removeEventListener('pointermove', move); node.removeEventListener('pointerup', up); } };
  }
  const countField = (a: AxisId, k: 'block' | 'group' | 'wings' | 'width', name: string): Field => ({
    id: `mx:${a}${k}`, label: `${a.toUpperCase()}${name}`, get: () => Math.max(1, m.axes[a][k]), set: (v) => setAxis(a, { [k]: clampCount(v) }), text: () => count(m.axes[a][k]) });
  const shiftField = (a: AxisId): Field => ({ id: `mx:${a}shift`, label: `${a.toUpperCase()}Shift`, min: -99, get: () => m.axes[a].shift, set: (v) => setAxis(a, { shift: Math.round(v) }), text: () => String(m.axes[a].shift) });
  const shuffleField = (a: AxisId): Field => ({ id: `mx:${a}shuffle`, label: `${a.toUpperCase()}Shuffle`, max: 32767, get: () => m.axes[a].shuffle, set: (v) => setAxis(a, { shuffle: Math.max(0, Math.round(v)) }), text: () => String(m.axes[a].shuffle) });
  const stepField = (a: AxisId): Field => ({ id: `mx:${a}step`, label: `Step ${a.toUpperCase()}`, get: () => (m.axes[a].step ?? -1) + 1,
    set: (v) => { const n = unitsOf(a), s = Math.round(v); setAxis(a, { step: s < 1 || s > n ? null : s - 1 }); }, text: () => (m.axes[a].step === null ? 'All' : String(m.axes[a].step + 1)) });
  function layerField(a: AxisId, l: (typeof LAYERS)[number], end: 0 | 1): Field {
    const step = l.id === 'phase' ? 15 : l.id === 'speed' ? 1 : 0.1;
    return { id: `mx:${a}${l.id}${end}`, label: `${l.name} ${end ? 'To' : 'From'} ${a.toUpperCase()}`, max: l.max, integer: false, step,
      get: () => m.layers[a][l.id]?.[end] ?? 0,
      set: (v) => { const r = m.layers[a][l.id]; const n: [number, number] = r ? [...r] : [0, 0]; n[end] = Math.max(0, Math.min(l.max, +v.toFixed(3))); setLayer(a, l.id, n); },
      text: () => fmt(m.layers[a][l.id]?.[end] ?? 0, l.id) };
  }
  function setLayer(a: AxisId, l: LayerId, r: [number, number] | null) { mxp.mx.layers[a] = { ...mxp.mx.layers[a], [l]: r }; mxp.from = null; }
  const fmt = (v: number, l: LayerId) => (l === 'phase' ? `${Math.round(v)}°` : l === 'speed' ? String(Math.round(v)) : `${+v.toFixed(2)}s`);

  function stepBy(d: number) {
    const a = axes[0] ?? 'x', n = unitsOf(a), s = m.axes[a].step;
    if (!n) return;
    const next = s === null ? (d > 0 ? 0 : n - 1) : s + d;
    setAxis(a, { step: next < 0 || next >= n ? null : next });
  }
  const anyStep = $derived(AXIS_IDS.some((a) => m.axes[a].step !== null));
  const seed = () => 1 + Math.floor(Math.random() * 32766);
  const setAlign = (a: Align) => engine.fire({ cmd: 'set_matricks', matricks: { ...NO_MATRICKS, ...(prog?.matricks ?? {}), align: a } });
  let alignOpen = $state(false);
</script>

<div class="mx" class:tabs class:off={!m.active} bind:clientWidth={W} bind:clientHeight={H} style="--row:{ROW}px">
  <div class="bar">
    <button type="button" class="tile c act" class:on={m.active} onclick={() => (mxp.mx.active = !m.active)} aria-pressed={m.active}>{m.active ? 'Active' : 'Off'}</button>
    {#if narrow}
      <button type="button" class="tile c sk sel" onclick={() => (tab = SECS[(SECS.findIndex((x) => x.id === tab) + 1) % SECS.length].id)} aria-label="Next section">{SECS.find((x) => x.id === tab)?.name} ▸</button>
    {:else}
      {#each SECS as s}
        <button type="button" class="tile c sk" class:sel={secOn(s.id)} onclick={() => secKey(s.id)}>{s.name}</button>
      {/each}
    {/if}
    <span class="gap"></span>
    <button type="button" class="tile c f" onclick={() => stepBy(-1)} aria-label="Prev">{narrow ? '‹' : 'Prev'}</button>
    <button type="button" class="tile c f" class:go={!anyStep} onclick={() => { for (const a of AXIS_IDS) setAxis(a, { step: null }); }}>All</button>
    <button type="button" class="tile c f" onclick={() => stepBy(1)} aria-label="Next">{narrow ? '›' : 'Next'}</button>
    <span class="sp"></span>
    {#each AXIS_IDS as a}
      <button type="button" class="tile c ax" class:on={narrow ? axisTab === a : shown[a]} style="--ac:{AXIS_COLOUR[a]}" onclick={() => (narrow ? (axisTab = a) : (shown[a] = !shown[a]))} aria-pressed={narrow ? axisTab === a : shown[a]}>{a.toUpperCase()}</button>
    {/each}
  </div>

  <div class="tbl" style="--n:{axes.length}">
    {#if !narrow}<div class="r hd"><span></span>{#each axes as a}<span class="ah" style="--ac:{AXIS_COLOUR[a]}">{a.toUpperCase()}<i>{unitsOf(a)}</i></span>{/each}</div>{/if}
    {#if secOn('grid')}
      <div class="r"><span class="lab">Step</span>{#each axes as a}<button type="button" class="tile c v" class:sel={m.axes[a].step !== null} use:field={() => stepField(a)}>{m.axes[a].step === null ? 'All' : `${m.axes[a].step + 1}/${unitsOf(a)}`}</button>{/each}</div>
      {#each ROWS as r}
        <div class="r"><span class="lab">{r.name}</span>{#each axes as a}<button type="button" class="tile c v" class:sel={m.axes[a][r.key] > 1} use:field={() => countField(a, r.key, r.name)}>{count(m.axes[a][r.key])}</button>{/each}</div>
      {/each}
    {/if}
    {#if secOn('layers')}
      {#each LAYERS as l}
        <div class="r" class:first={l.id === 'fade' && !tabs && secOn('grid')}>
          <span class="lab">{l.name}</span>
          {#each axes as a}
            {@const r = m.layers[a][l.id]}
            <span class="ly" class:sel={!!r}>
              <button type="button" class="lv" use:field={() => layerField(a, l, 0)}>{r ? fmt(r[0], l.id) : '–'}</button>
              <button type="button" class="sw" disabled={!r} onclick={() => r && setLayer(a, l.id, [r[1], r[0]])} aria-label="Swap {l.name} From and To">→</button>
              <button type="button" class="lv" use:field={() => layerField(a, l, 1)}>{r ? fmt(r[1], l.id) : '–'}</button>
            </span>
          {/each}
        </div>
      {/each}
    {/if}
    {#if secOn('shuffle')}
      <div class="r" class:first={!tabs && (secOn('grid') || secOn('layers'))}>
        <span class="lab">Shuffle</span>
        {#each axes as a}<button type="button" class="tile c v" class:sel={m.axes[a].shuffle > 0} use:field={() => shuffleField(a)}>{m.axes[a].shuffle || '–'}</button>{/each}
      </div>
      <div class="r"><span class="lab">Shift</span>{#each axes as a}<button type="button" class="tile c v" class:sel={m.axes[a].shift !== 0} use:field={() => shiftField(a)}>{m.axes[a].shift || '–'}</button>{/each}</div>
      <div class="r"><span class="lab">Invert</span>{#each axes as a}<button type="button" class="tile c v t" class:sel={m.axes[a].invert} onclick={() => setAxis(a, { invert: !m.axes[a].invert })}>{m.axes[a].invert ? 'On' : '–'}</button>{/each}</div>
      <div class="r opts">
        <button type="button" class="tile c o" onclick={() => { for (const a of AXIS_IDS) setAxis(a, { shuffle: seed() }); }}>Shuffle all</button>
        <button type="button" class="tile c o" onclick={() => (mxp.mx.shuffleMode = m.shuffleMode === 'auto' ? 'linked' : m.shuffleMode === 'linked' ? 'unlinked' : 'auto')}><i>Mode</i>{m.shuffleMode[0].toUpperCase() + m.shuffleMode.slice(1)}</button>
        <button type="button" class="tile c o" onclick={() => (mxp.mx.invertStyle = m.invertStyle === 'pan' ? 'tilt' : m.invertStyle === 'tilt' ? 'pantilt' : m.invertStyle === 'pantilt' ? 'all' : 'pan')}><i>Invert</i>{({ pan: 'Pan', tilt: 'Tilt', pantilt: 'P+T', all: 'All' })[m.invertStyle]}</button>
        <button type="button" class="tile c o" class:sel={m.transform === 'mirror'} onclick={() => (mxp.mx.transform = m.transform === 'mirror' ? 'none' : 'mirror')}>Mirror</button>
        <span class="alw">
          <button type="button" class="tile c o" class:sel={align !== 'off'} onclick={() => (alignOpen = !alignOpen)}><i>Align</i>{ALIGNS.find((x) => x.id === align)?.sym}</button>
          {#if alignOpen}
            <span class="alpop">
              {#each ALIGNS as x}<button type="button" class="tile c" class:sel={align === x.id} onclick={() => { setAlign(x.id); alignOpen = false; }}><b class="m">{x.sym}</b><i>{x.name}</i></button>{/each}
            </span>
          {/if}
        </span>
        <button type="button" class="tile c o" onclick={() => mxp.reset()}>Reset</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .mx { height: 100%; display: flex; flex-direction: column; gap: 2px; padding: 2px; min-height: 0; overflow: hidden; }
  .mx.off .tbl { opacity: .45; }
  .bar { display: flex; gap: 2px; flex: none; height: 32px; }
  .bar > .tile { height: 100%; padding: 0 8px; font-size: 12px; flex: 0 1 auto; min-width: 0; }
  .sp { flex: 1; } .gap { width: 6px; flex: none; }
  .act.on { border-color: var(--run-line); color: var(--run); }
  .act:not(.on) { color: var(--warn); }
  .f.go { border-color: var(--sel-line); color: var(--sel); }
  .ax { width: 30px; flex: none !important; padding: 0 !important; color: var(--dim); font-weight: 700; }
  .ax.on { background: color-mix(in srgb, var(--ac) 30%, #1a1a1a); border-color: var(--ac); color: #fff; }
  .tbl { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
  .r { display: grid; grid-template-columns: 54px repeat(var(--n), minmax(0, 1fr)); gap: 2px; min-height: var(--row); max-height: 40px; flex: 1 1 0; }
  .mx:not(.tabs) .r { flex: none; height: var(--row); }
  .mx.tabs .r { min-height: 20px; }
  .r.first { margin-top: 4px; }
  .r.hd { height: 20px; flex: none; min-height: 0; }
  .ah { background: color-mix(in srgb, var(--ac) 35%, #141414); border-top: 2px solid var(--ac); color: #fff; font-weight: 700; font-size: 11px; display: flex; justify-content: center; gap: 6px; align-items: center; }
  .ah i { font-style: normal; font-weight: 400; font-size: 10px; color: #cfcfcf; }
  .lab { display: flex; align-items: center; padding: 0 4px; font-size: 11px; color: var(--dim); white-space: nowrap; overflow: hidden; }
  .v { min-width: 0; height: 100%; font-size: 13px; font-family: var(--mono); padding: 0 2px; touch-action: none; }
  .v.t { font-family: inherit; font-size: 12px; }
  .ly { display: flex; min-width: 0; height: 100%; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; }
  .ly.sel { border-color: var(--sel-line); background: var(--sel-bg); color: var(--sel); }
  .lv { flex: 1; min-width: 0; background: none; border: 0; color: inherit; font-family: var(--mono); font-size: 13px; padding: 0; touch-action: none; }
  .sw { width: 16px; flex: none; background: none; border: 0; color: var(--dim); font-size: 11px; padding: 0; }
  .ly.sel .sw { color: var(--sel); }
  .sw:disabled { opacity: .35; }
  .r.opts { display: flex; gap: 2px; height: calc(var(--row) + 4px); flex: none; }
  .o { flex: 1 1 0; min-width: 0; padding: 0 4px; font-size: 12px; gap: 4px; flex-direction: row; white-space: nowrap; overflow: hidden; }
  .o i { font-style: normal; color: var(--dim); font-size: 10px; }
  .alw { position: relative; display: flex; flex: 1 1 0; min-width: 0; }
  .alw > .o { flex: 1; }
  .alpop { position: absolute; right: 0; bottom: 34px; display: grid; grid-template-columns: repeat(3, 84px); gap: 2px; background: #0d0d0d; border: 1px solid #3a3a3a; padding: 3px; z-index: 5; }
  .alpop .tile { height: 46px; flex-direction: column; gap: 2px; }
  .alpop i { font-style: normal; font-size: 10px; color: var(--dim); }
</style>
