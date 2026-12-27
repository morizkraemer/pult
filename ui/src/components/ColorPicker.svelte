<script lang="ts">
  // MA3 Color picker (canvas "Pult: Color picker", boards A-F): HSB field,
  // linked faders, Pult gel book, colour wheel slots. Acts on the selection
  // through set_color, which writes where the encoders write (programmer or
  // the current step). Used as the Color picker window and the encoder bar
  // pop-up; both share lib/pickerState.
  import { engine } from '../lib/engine.svelte';
  import { staticContent } from '../lib/presetSteps';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { picker, PICKER_MODES, WHEEL_MIX, type PickerMode } from '../lib/pickerState.svelte';
  import { PULT_BOOK, colorUnits, hexOf, hsbRgb, parseGels, pickerSize, rgbCss, rgbHsb, unitRgb, wheelPairs, wheelsOf, type Gel, type Hsb } from '../lib/picker';
  import { rangeAt, channelOf } from '../lib/channels';
  import { parts, unitAttributes } from '../lib/fixtureId';
  import type { Rgb } from '../lib/color';
  import type { FixtureId } from '../lib/types';
  import { startDrag, type Drag } from '../lib/drag';
  import { focus } from '../lib/focus.svelte';
  import { calc } from '../lib/calc.svelte';
  import { ui } from '../lib/ui.svelte';
  import Icon from './Icon.svelte';

  let { mode = 'hsb', onMode }: { mode?: PickerMode; onMode?: (m: PickerMode) => void } = $props();

  let rawW = $state(0), rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  const size = $derived(W ? pickerSize(W, H) : 'M');

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  const prog = $derived(snap?.state.programmer);
  const sel = $derived<FixtureId[]>(snap?.selection?.active?.length ? snap.selection.active : (prog?.selection ?? []));
  const units = $derived(show ? colorUnits(show, sel) : []);
  const live = $derived(snap?.selection?.live ?? {});
  const colours = $derived(show ? units.map((u) => ({ u, rgb: unitRgb(show, u, live[String(u)]) })) : []);
  const align = $derived(prog?.matricks?.align ?? 'off');
  const hasW = $derived(!!show && units.some((u) => { const a = unitAttributes(show, u); return a.includes('ColorW') && a.includes('ColorR'); }));

  // The marker: what you drag, else the first selected fixture's colour.
  let dragging = $state(false);
  const first = $derived(colours.find((c) => c.rgb)?.rgb);
  const cur = $derived<Hsb>(dragging || !first ? picker.hsb : (() => { const h = rgbHsb(first); return h[1] < 0.01 ? [picker.hsb[0], h[1], h[2]] as Hsb : h; })());
  const curRgb = $derived(hsbRgb(cur));
  const hueCss = (h: number, s = 1) => rgbCss(hsbRgb([h, s, 1]));

  // ---- HSB field
  let field = $state<HTMLDivElement | null>(null);
  function at(e: PointerEvent): Hsb {
    const r = field!.getBoundingClientRect();
    const x = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
    const y = Math.max(0, Math.min(1, (e.clientY - r.top) / r.height));
    return [x * 360, 1 - y, cur[2] || 1];
  }
  // Every drag here goes through startDrag: it ends on release anywhere,
  // on lost capture, on window blur, or on a mouse move with no button held,
  // so the picker never stays glued to the cursor.
  let start: Hsb | null = null;
  let held: Drag | null = null;
  function down(e: PointerEvent) {
    if (!units.length || e.button !== 0) return;
    held?.stop(); // a leftover gesture (its element re-rendered away) never blocks a new one
    start = at(e); // before `dragging`: brightness comes from the fixtures, not the last pick
    dragging = true;
    picker.send(start);
    held = startDrag(e.currentTarget as HTMLElement, e, { move, end: up });
  }
  function move(e: PointerEvent) {
    if (!dragging || !start) return;
    const p = at(e);
    picker.send(p, align !== 'off' ? start : null);
  }
  function up() {
    held = null;
    if (!dragging) return;
    dragging = false;
    start = null;
    picker.remember(hexOf(curRgb), '', curRgb);
  }

  // ---- vertical / horizontal faders
  // `picks`: the fader writes through the picker colour (H S B, R G B, C M Y),
  // so while it is held the marker and the other faders follow picker.hsb.
  // Emitters (W A UV) and Q write fixture values directly: they keep showing
  // the fixtures' live colour, or the other faders would freeze (and read a
  // stale picker colour) until release.
  function drag(e: PointerEvent, vertical: boolean, set: (t: number) => void, picks = true) {
    if (!units.length || e.button !== 0) return;
    held?.stop(); // a leftover gesture (its element re-rendered away) never blocks a new one
    const el = e.currentTarget as HTMLElement;
    const val = (ev: PointerEvent) => {
      const r = el.getBoundingClientRect();
      return Math.max(0, Math.min(1, vertical ? 1 - (ev.clientY - r.top) / r.height : (ev.clientX - r.left) / r.width));
    };
    if (picks) { picker.hsb = cur; dragging = true; } // start from what the fixtures show, not the last pick
    set(val(e));
    held = startDrag(el, e, { move: (ev) => set(val(ev)), end: () => { held = null; dragging = false; } });
  }
  // Window closed or picker re-rendered mid-drag: drop the gesture.
  $effect(() => () => { held?.stop(); held = null; dragging = false; });
  const setB = (t: number) => picker.send([cur[0], cur[1], t]);
  const setQ = (t: number) => { picker.quality = t; picker.send(cur); };

  // ---- wheels
  const wheels = $derived(show ? wheelsOf(show, units) : []);
  const slotMarks = $derived(wheels.flatMap((w) => w.slots.map((s) => ({ ...s, w, hsb: rgbHsb(s.rgb) })).filter((s) => s.hsb[1] > 0.08)));
  const dist = (a: Rgb, b: Rgb) => a.reduce((s, v, i) => s + (v - b[i]) ** 2, 0);
  const nearest = $derived(slotMarks.length ? slotMarks.reduce((a, b) => (dist(a.rgb, curRgb) <= dist(b.rgb, curRgb) ? a : b)) : null);
  const slotNow = (attr: string, u: FixtureId) => { const v = live[String(u)]?.[attr]; return v === undefined || !show ? undefined : rangeAt(channelOf(show, u, attr), v)?.name; };
  const pickSlot = (attr: string, value: number, rgb: Rgb) => picker.send(rgbHsb(rgb), null, { slot: { attribute: attr, value } });
  const setAttr = (attribute: string, value: number) => engine.fire({ cmd: 'set_attribute', attribute, value });

  // ---- what each fixture type has now
  const types = $derived.by(() => {
    if (!show) return [];
    const out: { name: string; ids: string; text: string; rgb?: Rgb }[] = [];
    const by = new Map<string, FixtureId[]>();
    for (const u of units) {
      const f = show.fixtures.find((x) => x.id === parts(u).fixture);
      const k = f?.fixture_type ?? '?';
      by.set(k, [...(by.get(k) ?? []), u]);
    }
    for (const [t, us] of by) {
      const u = us[0];
      const v = live[String(u)] ?? {};
      const attrs = unitAttributes(show, u);
      const pct = (a: string, l: string) => (attrs.includes(a) ? `${l} ${Math.round((v[a] ?? 0) * 100)}` : '');
      let text = [pct('ColorR', 'R'), pct('ColorG', 'G'), pct('ColorB', 'B'), pct('ColorW', 'W'), pct('ColorA', 'A'),
        pct('ColorSub_C', 'C'), pct('ColorSub_M', 'M'), pct('ColorSub_Y', 'Y')].filter(Boolean).join(' ');
      const ws = attrs.filter((a) => a === 'ColorWheel' || /^Color\d+$/.test(a)).map((a) => `${a === 'ColorWheel' ? 'C1' : 'C' + a.slice(5)} ${slotNow(a, u) ?? '–'}`);
      text = [text, ...ws].filter(Boolean).join(' · ');
      const ids = us.map((x) => String(x));
      out.push({ name: show.fixture_types.find((x) => x.id === t)?.name ?? t, ids: ids.length > 2 ? `${ids[0]}–${ids[ids.length - 1]}` : ids.join(', '), text, rgb: colours.find((c) => c.u === u)?.rgb });
    }
    return out;
  });

  // ---- faders
  type Row = { n: string; v: number; grad: string; set: (t: number) => void; txt?: string; raw?: boolean };
  const rgbRows = $derived<Row[]>([0, 1, 2].map((i) => ({
    n: 'RGB'[i], v: curRgb[i], grad: `linear-gradient(to right,#000,${['#f00', '#0f0', '#00f'][i]})`,
    set: (t: number) => { const c = [...curRgb] as Rgb; c[i] = t; picker.send(rgbHsb(c)); },
  })));
  const cmyRows = $derived<Row[]>([0, 1, 2].map((i) => ({
    n: 'CMY'[i], v: 1 - curRgb[i], grad: `linear-gradient(to right,#fff,${['#0ff', '#f0f', '#ff0'][i]})`,
    set: (t: number) => { const c = [...curRgb] as Rgb; c[i] = 1 - t; picker.send(rgbHsb(c)); },
  })));
  const hsbRows = $derived<Row[]>([
    { n: 'H', v: cur[0] / 360, txt: `${Math.round(cur[0])}°`, grad: 'linear-gradient(to right,#f00,#ff0 16.67%,#0f0 33.33%,#0ff 50%,#00f 66.67%,#f0f 83.33%,#f00)', set: (t: number) => picker.send([t * 360, cur[1], cur[2]]) },
    { n: 'S', v: cur[1], grad: `linear-gradient(to right,#fff,${hueCss(cur[0])})`, set: (t: number) => picker.send([cur[0], t, cur[2]]) },
    { n: 'B', v: cur[2], grad: `linear-gradient(to right,#000,${hueCss(cur[0], cur[1])})`, set: (t: number) => picker.send([cur[0], cur[1], t]) },
  ]);
  const emitterRows = $derived.by<Row[]>(() => {
    if (!show) return [];
    const rows: Row[] = [];
    for (const [a, n, c] of [['ColorW', 'W', '#fff'], ['ColorA', 'A', '#ffb000'], ['ColorUV', 'UV', '#7a2cff']] as const) {
      const u = units.find((x) => unitAttributes(show, x).includes(a));
      if (u === undefined) continue;
      rows.push({ n, v: live[String(u)]?.[a] ?? 0, grad: `linear-gradient(to right,#000,${c})`, set: (t: number) => setAttr(a, t), raw: true });
    }
    if (hasW) rows.push({ n: 'Q', v: picker.quality, grad: 'linear-gradient(to right,#1a1a1a,#5a5a5a)', set: setQ, raw: true });
    return rows;
  });
  // ---- select encoder (focused value): a touched fader is the value the
  // browse / select encoder turns (lib/focus), like the encoder tiles.
  const me = `cp${Math.random().toString(36).slice(2, 7)}`;
  const rowOf = (n: string) => [...rgbRows, ...cmyRows, ...hsbRows, ...emitterRows].find((r) => r.n === n);
  let tBase = 0, tAt = 0, tN = '', tTimer: ReturnType<typeof setTimeout> | undefined;
  function turnRow(n: string, d: number) {
    const r = rowOf(n);
    if (!r || !units.length) return;
    const now = performance.now();
    // Quick turns build on the value sent last: the fixtures' answer may not be back yet.
    if (now - tAt > 400 || tN !== n) {
      if (!r.raw) picker.hsb = cur;
      tBase = r.v;
    }
    tAt = now; tN = n;
    if (!r.raw) { dragging = true; clearTimeout(tTimer); tTimer = setTimeout(() => (dragging = false), 400); }
    if (ui.resolution === 'fine') d /= 10;
    tBase = n === 'H' ? (((tBase + d) % 1) + 1) % 1 : Math.max(0, Math.min(1, tBase + d));
    r.set(tBase);
  }
  function focusRow(n: string, el?: Element) {
    const at = el?.getBoundingClientRect();
    const hue = n === 'H';
    focus.set({ id: `${me}:${n}`, label: `Colour ${n}`, text: () => { const r = rowOf(n); return r ? (r.txt ?? `${fmt(r.v)} %`) : '–'; },
      turn: (d) => turnRow(n, d),
      calc: () => { const r = rowOf(n); if (!r) return; calc.open({ title: `Colour ${n}`, value: hue ? Math.round(r.v * 360) : fmt(r.v), min: 0, max: hue ? 360 : 100, unit: hue ? '°' : '%', anchor: at,
        apply: (v) => rowOf(n)?.set(Math.max(0, Math.min(1, v / (hue ? 360 : 100)))) }); } });
  }
  const foc = (n: string) => focus.is(`${me}:${n}`);
  $effect(() => () => { clearTimeout(tTimer); if (focus.cur?.id.startsWith(`${me}:`)) focus.clear(); });

  const faderGroups = $derived(size === 'L'
    ? [['RGB', rgbRows], ['CMY', cmyRows], ['HSB', hsbRows], ['Emitters', emitterRows]] as const
    : size === 'M' ? [['RGB', rgbRows], ['HSB', hsbRows]] as const : [['HSB', hsbRows]] as const);

  // ---- gels
  const imported = $derived<Gel[]>(Array.isArray(show?.ui?.gels) ? (show!.ui!.gels as Gel[]) : []);
  let filter = $state('');
  const book = $derived<Gel[]>(picker.book === 'recent' ? picker.recent.map((r) => ({ ...r, key: r.key || hexOf(r.rgb) }))
    : picker.book === 'imported' ? imported : PULT_BOOK);
  const shown = $derived(filter.trim() ? book.filter((g) => `${g.key} ${g.name}`.toLowerCase().includes(filter.trim().toLowerCase())) : book);
  const sections = $derived([...new Set(shown.map((g) => g.section ?? ''))]);
  const ink = (c: Rgb) => (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2] > 0.47 ? '#000' : '#fff');
  const near = (g: Gel) => dist(g.rgb, curRgb) < 0.0004 && !dragging;
  function pickGel(g: Gel) {
    picker.send(rgbHsb(g.rgb));
    picker.remember(g.key, g.name, g.rgb);
  }
  let fileInput = $state<HTMLInputElement | null>(null);
  let note = $state('');
  async function importGels(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!f) return;
    const gels = parseGels(await f.text());
    (e.currentTarget as HTMLInputElement).value = '';
    if (!gels.length) { note = 'No gels found. Use CSV lines "key, name, #rrggbb" or JSON.'; return; }
    engine.fire({ cmd: 'set_ui', key: 'gels', value: gels });
    picker.book = 'imported';
    note = `${gels.length} gels imported.`;
  }
  function copyToPresets() {
    if (!show) return;
    const presets = show.presets ?? [];
    let id = Math.max(0, ...presets.map((p) => p.id)) + 1;
    const used = new Set(presets.filter((p) => p.kind === 'color').map((p) => p.number ?? p.id));
    let n = 1;
    const edits = book.map((g) => {
      while (used.has(n)) n++;
      used.add(n);
      const r3 = (v: number) => Math.round(v * 1000) / 1000;
      return { op: 'put_preset', preset: { id: id++, name: g.name, kind: 'color', number: n, content: staticContent({ ColorR: r3(g.rgb[0]), ColorG: r3(g.rgb[1]), ColorB: r3(g.rgb[2]) }) } };
    });
    engine.fire({ cmd: 'edit_batch', edits });
    note = `${edits.length} colours stored in Presets 4 Color.`;
  }

  const fmt = (v: number) => Math.round(v * 100);
  const wheelMixName = $derived(WHEEL_MIX.find((x) => x.id === picker.wheels)?.name ?? '');
  const cycleWheelMix = () => { const i = WHEEL_MIX.findIndex((x) => x.id === picker.wheels); picker.wheels = WHEEL_MIX[(i + 1) % WHEEL_MIX.length].id; };
  const pctX = (h: number) => `${(h / 360) * 100}%`;
  const pctY = (s: number) => `${(1 - s) * 100}%`;
</script>

<div class="cp s{size}" bind:clientWidth={rawW} bind:clientHeight={rawH}>
  {#if mode === 'hsb'}
    <div class="row grow">
      <div class="fld" class:off={!units.length} bind:this={field} role="slider" tabindex="0" aria-label="Hue (across) and saturation (down)" aria-valuenow={Math.round(cur[0])}
        style="--hue-grad:linear-gradient(to right,#f00,#ff0 16.67%,#0f0 33.33%,#0ff 50%,#00f 66.67%,#f0f 83.33%,#f00)"
        onpointerdown={down}>
        {#if size !== 'S'}<span class="ax l">0°</span><span class="ax r">360°</span><span class="ax s0">S 0</span>{/if}
        {#each slotMarks as s (s.w.type + s.w.attr + s.index)}
          <span class="sl" class:hit={nearest === s} style="left:{pctX(s.hsb[0])};top:{pctY(s.hsb[1])}"></span>
        {/each}
        {#if nearest && size !== 'S'}
          <span class="slt" style="left:calc({pctX(nearest.hsb[0])} + 9px);top:calc({pctY(nearest.hsb[1])} + 8px)">{nearest.w.typeName.split(' ').slice(-3).join(' ')} · C{nearest.w.attr === 'ColorWheel' ? 1 : nearest.w.attr.slice(5)} {nearest.name}</span>
        {/if}
        {#if align !== 'off' && picker.from && dragging}
          <svg class="fan" viewBox="0 0 360 100" preserveAspectRatio="none" aria-hidden="true">
            <line x1={picker.from[0]} y1={(1 - picker.from[1]) * 100} x2={cur[0]} y2={(1 - cur[1]) * 100} stroke="#000" stroke-width="1.4" vector-effect="non-scaling-stroke" stroke-dasharray="4 3" />
          </svg>
        {/if}
        {#each colours as c (c.u)}
          {#if c.rgb}{@const h = rgbHsb(c.rgb)}<span class="fx" style="left:{pctX(h[1] < 0.01 ? cur[0] : h[0])};top:{pctY(h[1])}"></span>{/if}
        {/each}
        {#if !(align !== 'off' && dragging)}<span class="mk" style="left:{pctX(cur[0])};top:{pctY(cur[1])}"></span>{/if}
        {#if !units.length}<span class="none">Select fixtures with colour first.</span>{/if}
      </div>
      <div class="vf" class:thin={size === 'S'}>
        {#if size !== 'S'}<span class="nm">B</span>{/if}
        <div class="tr" class:foc={foc('B')} role="slider" tabindex="0" aria-label="Brightness" aria-valuenow={fmt(cur[2])} style="background:linear-gradient({hueCss(cur[0], cur[1])},#000)"
          onpointerdown={(e) => { focusRow('B', e.currentTarget); drag(e, true, setB); }}><span class="kn" style="top:{pctY(cur[2])}"></span></div>
        {#if size !== 'S'}<span class="v m">{fmt(cur[2])}</span>{/if}
      </div>
      {#if size === 'L' && hasW}
        <div class="vf">
          <span class="nm" title="MA3 Quality: 100 = R G B only, lower = more white emitter">Q</span>
          <div class="tr" class:foc={foc('Q')} role="slider" tabindex="0" aria-label="Quality" aria-valuenow={fmt(picker.quality)} style="background:linear-gradient(#5a5a5a,#1a1a1a)"
            onpointerdown={(e) => { focusRow('Q', e.currentTarget); drag(e, true, setQ, false); }}><span class="kn" style="top:{pctY(picker.quality)}"></span></div>
          <span class="v m">{fmt(picker.quality)}</span>
        </div>
      {/if}
    </div>
  {:else if mode === 'fader'}
    <div class="fg grow" style="grid-template-columns:repeat({size === 'L' ? 2 : 1},minmax(0,1fr))">
      {#each faderGroups as [name, rows] (name)}
        {#if rows.length}
          <div class="fgrp">
            <div class="gh">{name}{#if name === 'CMY' && size === 'L'} <span class="dim">linked: one colour, three ways</span>{/if}</div>
            {#each rows as r (r.n)}
              <div class="fr">
                <span class="n">{r.n}</span>
                <div class="tk" class:foc={foc(r.n)} role="slider" tabindex="0" aria-label={r.n} aria-valuenow={fmt(r.v)} style="background:{r.grad}" onpointerdown={(e) => { focusRow(r.n, e.currentTarget); drag(e, false, r.set, !r.raw); }}>
                  <span class="kn" style="left:{r.v * 100}%"></span>
                </div>
                <span class="v m">{r.txt ?? fmt(r.v)}</span>
              </div>
            {/each}
          </div>
        {/if}
      {/each}
    </div>
  {:else if mode === 'gels'}
    {#if size !== 'S'}
      <div class="flt">
        <input class="in" type="text" placeholder="Filter: name, number or Kelvin…" bind:value={filter} aria-label="Filter gels" />
        {#if size !== 'L'}
          <button type="button" class="k" onclick={() => (picker.book = picker.book === 'pult' ? 'recent' : picker.book === 'recent' && imported.length ? 'imported' : 'pult')}><span class="iw">{picker.book === 'pult' ? 'Pult' : picker.book === 'recent' ? 'Recent' : 'Imported'} <Icon n="down" /></span></button>
        {/if}
      </div>
    {/if}
    <div class="row grow">
      {#if size === 'L'}
        <div class="mf">
          <button type="button" class="k" class:on={picker.book === 'pult'} onclick={() => (picker.book = 'pult')}>Pult</button>
          <button type="button" class="k" class:on={picker.book === 'recent'} onclick={() => (picker.book = 'recent')}>Recent</button>
          {#if imported.length}<button type="button" class="k" class:on={picker.book === 'imported'} onclick={() => (picker.book = 'imported')}>Imported</button>{/if}
          <span class="grow"></span>
          <button type="button" class="k" onclick={() => fileInput?.click()}>Import gels…</button>
          <button type="button" class="k" disabled={!book.length} onclick={copyToPresets}>Copy to Presets</button>
          <input bind:this={fileInput} type="file" accept=".csv,.tsv,.txt,.json" hidden onchange={importGels} />
        </div>
      {/if}
      <div class="gl" style="grid-template-columns:repeat({size === 'L' ? Math.max(4, Math.floor((W - 140) / 86)) : size === 'M' ? 4 : 3},minmax(0,1fr))">
        {#each sections as sec (sec)}
          {#if sec && size !== 'S'}<div class="sec">{sec}{#if sec === 'White'} <span class="dim">colour temperature, calculated</span>{/if}</div>{/if}
          {#each shown.filter((g) => (g.section ?? '') === sec) as g (g.key + g.name)}
            <button type="button" class="gel" class:on={near(g)} style="background:{rgbCss(g.rgb)};color:{ink(g.rgb)}" onclick={() => pickGel(g)}>
              <b class="m">{g.key}</b><span>{g.name}</span>
            </button>
          {/each}
        {/each}
        {#if !shown.length}<p class="dim empty">{picker.book === 'recent' ? 'Colours you pick show up here.' : 'No gels match.'}</p>{/if}
      </div>
    </div>
  {:else}
    <div class="whs grow">
      {#each wheels as w (w.type + w.attr)}
        <div class="wh">
          <div class="hd"><b>{w.typeName} · {w.label}</b> <span class="dim">{w.units.length} {w.units.length === 1 ? 'fixture' : 'fixtures'}</span></div>
          <div class="slots" style="grid-template-columns:repeat({size === 'L' ? Math.min(8, w.slots.length) : 4},minmax(0,1fr))">
            {#each w.slots as s (s.index)}
              <button type="button" class="slot" class:on={slotNow(w.attr, w.units[0]) === s.name} onclick={() => pickSlot(w.attr, s.value, s.rgb)}>
                <i style="background:{rgbCss(s.rgb)}"></i><span>{s.name}</span>{#if size === 'L'}<span class="n m">{s.index}</span>{/if}
              </button>
            {/each}
          </div>
          {#if size === 'L' && w.other.length}
            <div class="keys">
              {#each w.other as o (o.name + o.value)}<button type="button" class="k" class:on={slotNow(w.attr, w.units[0]) === o.name} onclick={() => setAttr(w.attr, o.value)}>{o.name}</button>{/each}
            </div>
          {/if}
        </div>
      {/each}
      {#if size === 'L'}
        {#each wheels.filter((w) => w.attr === 'ColorWheel') as w1 (w1.type)}
          {@const w2 = wheels.find((x) => x.type === w1.type && x.attr === 'Color2')}
          {#if w2}
            <div class="wh">
              <div class="hd"><b>Both wheels</b> <span class="dim">C1 + C2 pairs nearest the picked colour</span></div>
              <div class="slots" style="grid-template-columns:repeat(3,minmax(0,1fr))">
                {#each wheelPairs(w1, w2, curRgb) as p (p.a.index + '-' + p.b.index)}
                  <button type="button" class="slot pair" class:on={slotNow(w1.attr, w1.units[0]) === p.a.name && slotNow(w2.attr, w2.units[0]) === p.b.name}
                    onclick={() => { setAttr(w1.attr, p.a.value); setAttr(w2.attr, p.b.value); }}>
                    <i style="background:{rgbCss(p.rgb)}"></i><span>{p.a.name} + {p.b.name}</span>
                  </button>
                {/each}
              </div>
            </div>
          {/if}
        {/each}
      {/if}
      {#if !wheels.length}<p class="dim empty">{units.length ? 'No colour wheels in the selection. HSB, Fader and Gels mix the colour.' : 'Select fixtures with colour wheels first.'}</p>{/if}
    </div>
  {/if}

  {#if size !== 'S'}
    <div class="info">
      <div class="sw" style="background:{rgbCss(curRgb)}"></div>
      {#if size === 'L'}<div class="rd m"><div><span>H</span> {Math.round(cur[0])}°</div><div><span>S</span> {fmt(cur[1])} <span>B</span> {fmt(cur[2])}</div></div>{/if}
      <div class="ty">
        {#if note}<div class="note">{note}</div>{/if}
        {#each types.slice(0, note ? 1 : 2) as t (t.name)}
          <div><span class="d" style="background:{t.rgb ? rgbCss(t.rgb) : 'transparent'}"></span><b>{t.name} {t.ids}</b> <span class="dim">{t.text}</span></div>
        {/each}
        {#if !types.length && !note}<div class="dim">{sel.length ? 'The selection has no colour attributes.' : 'No selection.'}</div>{/if}
      </div>
      {#if size === 'L'}
        <button type="button" class="k wm" title="MA3 Wheel Mix Mode" onclick={cycleWheelMix}><small>Wheels</small>{wheelMixName}</button>
      {:else if mode === 'gels'}
        <button type="button" class="k wm" onclick={() => fileInput?.click()}>Import…</button>
        <input bind:this={fileInput} type="file" accept=".csv,.tsv,.txt,.json" hidden onchange={importGels} />
      {/if}
    </div>
  {/if}
</div>

<style>
  .cp { height: 100%; box-sizing: border-box; display: flex; flex-direction: column; gap: 4px; padding: 4px; font-size: 11px; color: var(--text); min-height: 0; }
  .row { display: flex; gap: 4px; min-height: 0; }
  .grow { flex: 1; min-height: 0; min-width: 0; }
  .dim { color: var(--dim); }
  .fld { position: relative; flex: 1; min-width: 0; border: 1px solid #333; cursor: crosshair; touch-action: none;
    background: linear-gradient(to bottom, rgba(255,255,255,0), #fff), var(--hue-grad); }
  .fld.off { filter: saturate(.25) brightness(.55); cursor: default; }
  .ax { position: absolute; font-size: 9px; color: rgba(0,0,0,.55); font-family: var(--mono); pointer-events: none; }
  .ax.l { left: 4px; bottom: 2px; } .ax.r { right: 4px; bottom: 2px; } .ax.s0 { left: 4px; bottom: 16px; }
  .mk { position: absolute; width: 22px; height: 22px; margin: -11px 0 0 -11px; border-radius: 50%; border: 2px solid var(--sel); box-shadow: 0 0 0 1.5px #000; box-sizing: border-box; pointer-events: none; }
  .fx { position: absolute; width: 9px; height: 9px; margin: -4.5px 0 0 -4.5px; border-radius: 50%; background: #111; border: 1.5px solid #fff; box-sizing: border-box; pointer-events: none; }
  .sl { position: absolute; width: 10px; height: 10px; margin: -5px 0 0 -5px; transform: rotate(45deg); border: 1.5px solid rgba(0,0,0,.75); background: rgba(255,255,255,.35); box-sizing: border-box; pointer-events: none; }
  .sl.hit { border: 2px solid #000; background: #fff; width: 13px; height: 13px; margin: -6.5px 0 0 -6.5px; }
  .slt { position: absolute; font-size: 9px; font-weight: 600; color: #000; background: rgba(255,255,255,.85); padding: 0 3px; border-radius: 2px; white-space: nowrap; pointer-events: none; }
  .fan { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; pointer-events: none; }
  .none { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; color: #fff; font-size: 12px; text-shadow: 0 1px 2px #000; pointer-events: none; }
  .vf { width: 46px; flex: none; display: flex; flex-direction: column; align-items: center; gap: 3px; }
  .vf.thin { width: 20px; }
  .vf .tr { flex: 1; width: 26px; position: relative; border: 1px solid #333; border-radius: 2px; touch-action: none; cursor: ns-resize; }
  .vf.thin .tr { width: 14px; }
  .tr.foc, .tk.foc { border-color: var(--sel); outline: 1px solid var(--sel); outline-offset: 1px; }
  .vf .kn { position: absolute; left: -5px; right: -5px; height: 8px; margin-top: -4px; background: #e6e6e6; border: 1px solid #000; border-radius: 2px; pointer-events: none; }
  .vf .nm { font-size: 10px; color: var(--dim); }
  .vf .v { font-size: 11px; color: var(--bright); }
  .info { flex: none; height: 40px; display: flex; gap: 4px; min-width: 0; }
  .sL .info { height: 44px; }
  .sw { width: 44px; flex: none; border: 1px solid #333; border-radius: 2px; }
  .rd { flex: none; display: flex; flex-direction: column; justify-content: center; padding: 0 8px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; white-space: nowrap; }
  .rd span { color: var(--dim); }
  .ty { flex: 1; min-width: 0; display: flex; flex-direction: column; justify-content: center; gap: 1px; padding: 0 8px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; white-space: nowrap; overflow: hidden; }
  .ty > div { overflow: hidden; text-overflow: ellipsis; }
  .ty .d { display: inline-block; width: 9px; height: 9px; border-radius: 50%; border: 1px solid #000; margin-right: 5px; vertical-align: -1px; }
  .ty b { font-weight: 600; color: var(--bright); }
  .note { color: var(--sel); }
  .k { min-width: 56px; padding: 0 8px; border: 1px solid var(--tile-line); background: var(--tile); color: var(--text); border-radius: 2px; font-size: 11px; display: flex; flex-direction: column; align-items: center; justify-content: center; white-space: nowrap; }
  .k small { font-size: 9px; color: var(--dim); }
  .k.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .k:disabled { opacity: .4; }
  .wm { flex: none; }
  .fg { display: grid; gap: 4px 12px; align-content: start; overflow: hidden; }
  .fgrp { display: flex; flex-direction: column; gap: 5px; }
  .gh { font-size: 10px; color: var(--dim); margin-top: 2px; }
  .fr { display: flex; align-items: center; gap: 6px; height: 24px; }
  .sM .fr, .sS .fr { height: 20px; }
  .fr .n { width: 18px; flex: none; font-weight: 600; color: var(--bright); }
  .fr .tk { flex: 1; height: 100%; position: relative; border: 1px solid #333; border-radius: 2px; touch-action: none; cursor: ew-resize; }
  .fr .kn { position: absolute; top: -3px; bottom: -3px; width: 8px; margin-left: -4px; background: #e6e6e6; border: 1px solid #000; border-radius: 2px; pointer-events: none; }
  .fr .v { width: 36px; flex: none; text-align: right; color: var(--bright); }
  .flt { height: 28px; flex: none; display: flex; gap: 4px; }
  .flt .in { flex: 1; min-width: 0; border: 1px solid #3a3a3a; background: #0b0b0b; border-radius: 2px; padding: 0 8px; color: var(--bright); font: inherit; }
  .mf { width: 124px; flex: none; display: flex; flex-direction: column; gap: 2px; }
  .mf .k { height: 32px; flex: none; align-items: flex-start; }
  .gl { flex: 1; min-width: 0; display: grid; gap: 2px; align-content: start; overflow-y: auto; }
  .sec { grid-column: 1 / -1; font-size: 11px; font-weight: 600; color: var(--bright); margin: 3px 0 0; }
  .sec .dim { font-weight: 400; }
  .gel { height: 48px; border: 1px solid #2e2e2e; border-radius: 2px; display: flex; flex-direction: column; justify-content: space-between; align-items: flex-start; padding: 3px 5px; box-sizing: border-box; overflow: hidden; text-align: left; font: inherit; }
  .sS .gel { height: 40px; }
  .gel b { font-size: 10px; font-weight: 600; }
  .gel span { font-size: 10px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .gel.on { outline: 2px solid var(--sel); outline-offset: -2px; }
  .empty { grid-column: 1 / -1; margin: 8px; }
  .whs { display: flex; flex-direction: column; gap: 6px; overflow-y: auto; }
  .wh { display: flex; flex-direction: column; gap: 3px; flex: none; }
  .wh .hd { font-size: 11px; } .wh .hd b { color: var(--bright); }
  .slots { display: grid; gap: 2px; }
  .slot { height: 54px; border: 1px solid var(--tile-line); background: var(--tile); color: var(--text); border-radius: 2px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 3px; font-size: 10px; box-sizing: border-box; overflow: hidden; white-space: nowrap; padding: 0 2px; }
  .sM .slot, .sS .slot { height: 40px; }
  .slot i { width: 20px; height: 20px; border-radius: 50%; border: 1px solid #000; box-shadow: 0 0 0 1px #444; flex: none; }
  .sM .slot i, .sS .slot i { width: 14px; height: 14px; }
  .slot span { max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .slot.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .slot .n { font-size: 9px; color: var(--dim); }
  .slot.pair { height: 30px; flex-direction: row; gap: 6px; }
  .slot.pair i { width: 14px; height: 14px; }
  .keys { display: flex; gap: 2px; height: 30px; }
  .keys .k { flex: 1; min-width: 0; }
</style>
