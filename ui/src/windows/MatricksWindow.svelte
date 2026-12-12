<script lang="ts">
  // MA3 MAtricks window (prototype, thread "Bring MAtricks up to MA3"):
  // controls only, the result shows in the Selection grid's MAtricks view.
  // One compact table: a row per property, a column per axis (X red, Y blue,
  // Z green). Tap a value = calculator (and the focused encoder turns it),
  // drag it up / down = change. Sections Grid / Layers / Shuffle as on MA3.
  import { calc } from '../lib/calc.svelte';
  import { engine } from '../lib/engine.svelte';
  import { focus, stepper } from '../lib/focus.svelte';
  import { mxp, mxViews } from '../lib/mxProto.svelte';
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

  let { id = 'pop' }: { id?: string } = $props();
  const v = $derived(mxViews.of(id));
  type Grp = 'grid' | 'layers' | 'shuffle';
  // Field widths (px) of each group, to see how many lines a band needs.
  const FW = 62, LW = 112, GAP = 2, GG = 10;
  const GROUPS: { id: Grp; w: number }[] = [{ id: 'grid', w: 5 * (FW + GAP) }, { id: 'layers', w: 4 * (LW + GAP) }, { id: 'shuffle', w: 2 * (FW + GAP) }];
  let W = $state(0), H = $state(0);
  const TOOL = 40, FIELD = 42, BOTTOM = 32;
  // MA3 layout: a band per axis (X red, Y blue, Z green), the groups side by
  // side in it, wrapping to more lines when the window is narrow. When the
  // shown groups don't fit the height, only one group shows (title bar keys
  // pick it) so nothing scrolls.
  let only = $state<Grp>('grid');
  const axesOn = $derived(AXIS_IDS.filter((a) => v[a]));
  const groupsOn = $derived(GROUPS.filter((g) => v[g.id]));
  function lines(gs: typeof GROUPS, width: number) {
    let n = gs.length ? 1 : 0, used = 0;
    for (const g of gs) {
      const w = Math.min(g.w, width);
      if (used && used + GG + w > width) { n++; used = w; } else used += (used ? GG : 0) + w;
      n += Math.max(0, Math.ceil(g.w / width) - 1);
    }
    return n;
  }
  const heightOf = (gs: typeof GROUPS, nAxes: number) => nAxes * (lines(gs, Math.max(1, W - TOOL - 12)) * (FIELD + 2) + 6) + BOTTOM + 4;
  let focusAxis = $state<AxisId>('x');
  // Too little height: keep the picked group first and add the others while
  // they fit; if one group doesn't fit with every axis, show one axis.
  const fit = $derived.by(() => {
    if (!H || heightOf(groupsOn, axesOn.length) <= H) return { groups: groupsOn.map((g) => g.id), axes: axesOn, cut: false };
    const first = groupsOn.find((g) => g.id === only) ?? groupsOn[0];
    const order = first ? [first, ...groupsOn.filter((g) => g !== first)] : [];
    const out: typeof GROUPS = [];
    for (const g of order) { if (heightOf([...out, g], axesOn.length) <= H || !out.length) out.push(g); else break; }
    const axes = heightOf(out, axesOn.length) <= H ? axesOn : axesOn.includes(focusAxis) ? [focusAxis] : axesOn.slice(0, 1);
    return { groups: out.map((g) => g.id), axes, cut: true };
  });
  const squeeze = $derived(fit.cut);
  const shows = (g: Grp) => fit.groups.includes(g);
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

  function stepBy(d: number, a: AxisId = 'x') {
    const n = unitsOf(a), s = m.axes[a].step;
    if (!n) return;
    const next = s === null ? (d > 0 ? 0 : n - 1) : s + d;
    setAxis(a, { step: next < 0 || next >= n ? null : next });
  }
  const anyStep = $derived(AXIS_IDS.some((a) => m.axes[a].step !== null));
  const seed = () => 1 + Math.floor(Math.random() * 32766);
  const setAlign = (a: Align) => engine.fire({ cmd: 'set_matricks', matricks: { ...NO_MATRICKS, ...(prog?.matricks ?? {}), align: a } });
  let alignOpen = $state(false);
</script>

<div class="mx" class:off={!m.active} bind:clientWidth={W} bind:clientHeight={H}>
  <div class="main">
    <div class="tool">
      {#each AXIS_IDS as a}
        <button type="button" class="tile c ax" class:on={fit.axes.includes(a)} class:hid={v[a] && !fit.axes.includes(a)} style="--ac:{AXIS_COLOUR[a]}" aria-pressed={v[a]} onclick={() => (fit.axes.length < axesOn.length && v[a] ? (focusAxis = a) : mxViews.set(id, { [a]: !v[a] }))}>{a.toUpperCase()}</button>
      {/each}
      {#if squeeze}
        <span class="tsp"></span>
        {#each groupsOn as g}<button type="button" class="tile c gk" class:sel={shows(g.id)} onclick={() => (only = g.id)} aria-label="Show {g.id} first">{g.id === 'grid' ? 'Grd' : g.id === 'layers' ? 'Lay' : 'Shf'}</button>{/each}
      {/if}
    </div>
    <div class="bands">
      {#each fit.axes as a}
        {@const A = a.toUpperCase()}
        <div class="band" style="--ac:{AXIS_COLOUR[a]}">
          {#if shows('grid')}
            <div class="grp">
              <span class="fld st" class:sel={m.axes[a].step !== null}>
                <span class="fl">{A}<i>{unitsOf(a)}</i></span>
                <span class="sv">
                  <button type="button" class="pm" onclick={() => stepBy(-1, a)} aria-label="Prev {A}">−</button>
                  <button type="button" class="fv" use:field={() => stepField(a)}>{m.axes[a].step === null ? 'All' : m.axes[a].step + 1}</button>
                  <button type="button" class="pm" onclick={() => stepBy(1, a)} aria-label="Next {A}">+</button>
                </span>
              </span>
              {#each ROWS as r}
                <button type="button" class="fld" class:sel={m.axes[a][r.key] > 1} use:field={() => countField(a, r.key, r.name)}><span class="fl">{A}{r.name}</span><span class="fv">{count(m.axes[a][r.key])}</span></button>
              {/each}
            </div>
          {/if}
          {#if shows('layers')}
            <div class="grp">
              {#each LAYERS as l}
                {@const r = m.layers[a][l.id]}
                <span class="fld ly" class:sel={!!r}>
                  <span class="fl">{l.name}{A}</span>
                  <span class="sv">
                    <button type="button" class="fv" use:field={() => layerField(a, l, 0)}>{r ? fmt(r[0], l.id) : '–'}</button>
                    <button type="button" class="sw" disabled={!r} onclick={() => r && setLayer(a, l.id, [r[1], r[0]])} aria-label="Swap {l.name}From{A} and {l.name}To{A}">⇄</button>
                    <button type="button" class="fv" use:field={() => layerField(a, l, 1)}>{r ? fmt(r[1], l.id) : '–'}</button>
                  </span>
                </span>
              {/each}
            </div>
          {/if}
          {#if shows('shuffle')}
            <div class="grp">
              <button type="button" class="fld" class:sel={m.axes[a].shuffle > 0} use:field={() => shuffleField(a)}><span class="fl">{A}Shuffle</span><span class="fv">{m.axes[a].shuffle || '–'}</span></button>
              <button type="button" class="fld" class:sel={m.axes[a].shift !== 0} use:field={() => shiftField(a)}><span class="fl">{A}Shift</span><span class="fv">{m.axes[a].shift || '–'}</span></button>
            </div>
          {/if}
        </div>
      {/each}
      {#if !axesOn.length}<div class="dim empty">Tap X, Y or Z on the left to show an axis.</div>{/if}
    </div>
  </div>
  <div class="bottom">
    <button type="button" class="tile c o" onclick={() => (mxp.mx.invertStyle = m.invertStyle === 'pan' ? 'tilt' : m.invertStyle === 'tilt' ? 'pantilt' : m.invertStyle === 'pantilt' ? 'all' : 'pan')}><i>InvertStyle</i>{({ pan: 'Pan', tilt: 'Tilt', pantilt: 'Pan+Tilt', all: 'All' })[m.invertStyle]}</button>
    {#each AXIS_IDS as a}<button type="button" class="tile c o inv" class:sel={m.axes[a].invert} onclick={() => setAxis(a, { invert: !m.axes[a].invert })}>Invert{a.toUpperCase()}</button>{/each}
    <button type="button" class="tile c o" class:sel={m.transform === 'mirror'} onclick={() => (mxp.mx.transform = m.transform === 'mirror' ? 'none' : 'mirror')}><i>Transform</i>{m.transform === 'mirror' ? 'Mirror' : 'None'}</button>
    <span class="sp"></span>
    <span class="alw">
      <button type="button" class="tile c o" class:sel={align !== 'off'} onclick={() => (alignOpen = !alignOpen)}><i>Align</i>{ALIGNS.find((x) => x.id === align)?.sym}</button>
      {#if alignOpen}
        <span class="alpop">
          {#each ALIGNS as x}<button type="button" class="tile c" class:sel={align === x.id} onclick={() => { setAlign(x.id); alignOpen = false; }}><b class="m">{x.sym}</b><i>{x.name}</i></button>{/each}
        </span>
      {/if}
    </span>
    <button type="button" class="tile c o" onclick={() => { for (const a of AXIS_IDS) setAxis(a, { shuffle: seed() }); }}>Shuffle</button>
    <button type="button" class="tile c o" onclick={() => (mxp.mx.shuffleMode = m.shuffleMode === 'auto' ? 'linked' : m.shuffleMode === 'linked' ? 'unlinked' : 'auto')}><i>ShuffleMode</i>{m.shuffleMode[0].toUpperCase() + m.shuffleMode.slice(1)}</button>
    <button type="button" class="tile c o" onclick={() => mxp.reset()}>Reset</button>
  </div>
</div>

<style>
  .mx { height: 100%; display: flex; flex-direction: column; gap: 2px; padding: 2px; min-height: 0; overflow: hidden; container-type: inline-size; }
  .mx.off .bands { opacity: .45; }
  .main { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .tool { width: 38px; flex: none; display: flex; flex-direction: column; gap: 2px; }
  .ax { height: 38px; padding: 0; color: var(--dim); font-weight: 700; font-size: 13px; }
  .ax.hid { color: #ccc; border-style: dashed; border-color: var(--ac); }
  .ax.on { background: color-mix(in srgb, var(--ac) 35%, #1a1a1a); border-color: var(--ac); color: #fff; }
  .tsp { flex: 1; }
  .gk { height: 30px; padding: 0; font-size: 10px; }
  .bands { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .band { display: flex; flex-wrap: wrap; gap: 2px 10px; padding: 3px; background: color-mix(in srgb, var(--ac) 16%, #0f0f0f); border-left: 3px solid var(--ac); border-radius: 2px; align-content: flex-start; }
  .grp { display: flex; flex-wrap: wrap; gap: 2px; }
  .fld { width: 62px; height: 42px; display: flex; flex-direction: column; align-items: stretch; justify-content: space-between; padding: 2px 3px; background: #191919; border: 1px solid #2e2e2e; border-radius: 2px; color: var(--text); text-align: center; touch-action: none; }
  .fld.sel { border-color: var(--sel-line); background: var(--sel-bg); color: var(--sel); }
  .fl { font-size: 9.5px; color: #a8a8a8; text-align: left; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; display: flex; gap: 4px; }
  .fl i { font-style: normal; color: #777; margin-left: auto; }
  .fv { font-family: var(--mono); font-size: 14px; background: none; border: 0; color: inherit; padding: 0; min-width: 0; flex: 1; touch-action: none; line-height: 22px; }
  .sv { display: flex; align-items: center; min-width: 0; }
  .pm { width: 16px; flex: none; background: none; border: 0; color: #bbb; padding: 0; font-size: 14px; line-height: 22px; }
  .st { width: 76px; }
  .ly { width: 112px; }
  .sw { width: 16px; flex: none; background: none; border: 0; color: var(--dim); font-size: 12px; padding: 0; }
  .ly.sel .sw { color: var(--sel); }
  .sw:disabled { opacity: .35; }
  .empty { padding: 12px; font-size: 12px; }
  .bottom { display: flex; gap: 2px; height: 30px; flex: none; }
  .sp { flex: 1; }
  .o { padding: 0 7px; font-size: 11.5px; gap: 4px; flex-direction: row; white-space: nowrap; flex: 0 1 auto; min-width: 0; overflow: hidden; }
  .o i { font-style: normal; color: var(--dim); font-size: 10px; }
  .alw { position: relative; display: flex; }
  .alpop { position: absolute; right: 0; bottom: 34px; display: grid; grid-template-columns: repeat(3, 84px); gap: 2px; background: #0d0d0d; border: 1px solid #3a3a3a; padding: 3px; z-index: 5; }
  .alpop .tile { height: 46px; flex-direction: column; gap: 2px; }
  .alpop i { font-style: normal; font-size: 10px; color: var(--dim); }
  /* Narrow windows: the bottom row keeps the axis inverts and Reset only. */
  @container (max-width: 640px) { .bottom .o:not(.inv):not(:last-child) { display: none; } .bottom .alw { display: none; } }
</style>
