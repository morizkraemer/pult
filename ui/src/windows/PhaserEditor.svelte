<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // Phaser editor window (v4 board, sizes as boards 5A/5B/5C). One window
  // type that shows more as it gets bigger, so it can sit next to the fixture
  // sheet and sequence sheet in any view:
  //   small  (about 6 × 4):  curve + live preview
  //   medium (about 9 × 6):  + step list
  //   large  (about 12 × 8): + settings; pool column when very wide
  // Speed, phase, width and friends are always on the encoder bar's Phaser
  // layer; everything edits the same phaser through lib/phaserEdit.
  import { engine } from '../lib/engine.svelte';
  import { startDrag } from '../lib/drag';
  import { ui } from '../lib/ui.svelte';
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { expandSlots, mainOf, typeOf } from '../lib/fixtureId';
  import { cycleBeats, isIntensity, layerValue, motionEnd, phaserPresets, setStarts, speedText, stepStarts, unitPosition } from '../lib/phaser';
  import { inherited } from '../lib/shapes';
  import type { StepField } from '../lib/types';
  import { fixtureAttributes, orderAttributes } from '../lib/attributes';
  import type { WindowSettings } from '../lib/layout';
  import { presetAddress, type FixtureId, type Phaser, type Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';
  import PanTiltPad from '../components/PanTiltPad.svelte';
  import PhaserCurves from '../components/PhaserCurves.svelte';
  import PhaserSheet from '../components/PhaserSheet.svelte';
  import PhaserStepBar from '../components/PhaserStepBar.svelte';
  import PickDropdown, { type PickSpec } from '../components/PickDropdown.svelte';
  import { speedMasterSpec } from '../lib/pickSpecs';
  import { holdAction } from '../lib/swipey.svelte';
  import { speedMasterText } from '../lib/executors';
  import { SHORT } from '../lib/attributes';
  import { stepWidth } from '../lib/phaser';
  import { sizeClass, cellsContext, layoutPx } from '../lib/winSize';
  import { screens } from '../lib/screen.svelte';
  import Icon from '../components/Icon.svelte';

  let { settings = {} }: { settings?: WindowSettings } = $props();

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const p = $derived(pe.phaser);
  const attr = $derived(pe.attr);

  // ---------------------------------------------------------- size
  let rawW = $state(0), rawH = $state(0), rawPH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  const PH = $derived(layoutPx(winCells, 0, rawPH).h);
  // From the whole window, less the toolbar and step bar that medium and
  // large add (35 + 39 px). Measuring the body itself fed back: at 12 x 5
  // medium's bars shrank it to small, small grew it to medium, ~40 times a
  // second (flicker, a whole core in layout).
  const BARS_H = 74;
  const mode = $derived(sizeClass(W, PH - BARS_H, 220));
  const showPool = $derived(settings.pool !== false && mode === 'large' && W >= 1080);

  // ---------------------------------------------------------- live preview
  let now = $state(performance.now() / 1000);
  $effect(() => {
    // At the output rate (30 Hz), not the display's 60-120: the lamps change no
    // faster, and every preview frame repaints 100+ bars (a quarter of a core).
    let id = requestAnimationFrame(function tick(ms) {
      if (ms / 1000 - now >= 1 / 31) now = ms / 1000;
      id = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(id);
  });
  const bars = $derived.by(() => {
    if (!p) return [];
    const { units: fx, count } = show ? expandSlots(show, pe.target.fixtures, attr) : { units: [], count: 0 }, speed = pe.speed, line = { spread: pe.spread, phase: pe.ownPhase };
    // The output, as the engine sends it (MA3): the absolute value (or the
    // value under the phaser) with the relative offset on top, so Rel -50 %
    // pulls the bar down.
    const vals = engine.snap?.state.programmer.values ?? {};
    const under = (id: FixtureId) => vals[String(id)]?.[attr] ?? vals[String(mainOf(id))]?.[attr] ?? (isIntensity(attr) ? 0 : 0.5);
    // In step with the output: the engine's clock, not the browser's.
    const t = pe.previewTime(attr, now, speed), shot = pe.previewShot(attr);
    return fx.map(([id, k]) => {
      const x = unitPosition(p, line, id, k, count, t, speed, attr, shot);
      // NShot over without Stay: the phaser lets go, what is under it shows.
      if (x === undefined) return { id, h: Math.max(0, Math.min(1, under(id))) };
      const abs = layerValue(p, attr, x, false, id, show ? typeOf(show, id) : undefined), rel = layerValue(p, attr, x, true, id);
      const offsets = p.mode === 'relative';
      const v = (offsets ? under(id) + (abs ?? 0) : (abs ?? under(id))) + (rel ?? 0);
      return { id, h: Math.max(0, Math.min(1, v)) };
    });
  });

  // ---------------------------------------------------------- settings (large)
  // `from` = the first of two fields (Phase from → to).
  let editing = $state<{ key: string; text: string; from?: string } | null>(null);
  // MA3 SpeedMaster layer: the phaser's own link to a speed master; none =
  // it follows the sequence it plays in (Sequence Settings Speed Master).
  // Every ▾ and the Speed master tile open Pult's Dropdown (one at a time).
  let dd = $state<{ spec: PickSpec; at: DOMRect } | null>(null);
  const openDd = (el: Element, spec: PickSpec) => (dd = { spec, at: el.getBoundingClientRect() });
  const optList = (title: string, opts: [string, string][], cur: string, set: (id: string) => void): PickSpec =>
    ({ title, numbers: false, choices: opts.map(([id, name]) => ({ words: id, no: '', name, on: id === cur })), onpick: (w) => w && set(w) });
  let holdAt: DOMRect | null = null;
  const masterLabel = $derived.by(() => {
    if (!p) return '';
    const m = p.speed_master;
    return m == null ? 'None · follows its sequence' : `Speed 3.${m} · ${speedMasterText(engine.snap, m)}`;
  });
  type Setting = { k: string; v: string; edit?: { get: () => number; set: (n: number, from?: number) => void; unit: string; from?: () => number }; tap?: (el: Element) => void; dd?: () => PickSpec };
  const pctEdit = (get: (q: Phaser) => number | undefined, put: (q: Phaser, v: number) => void, max = 1) =>
    ({ get: () => (get(p!) ?? 1) * 100, set: (n: number) => pe.update((q) => put(q, Math.max(0, Math.min(max, n / 100)))), unit: '%' });
  const settingsTiles = $derived.by<Setting[]>(() => {
    if (!p) return [];
    const from = p.phase_from ?? 0, to = p.phase_to ?? 0;
    return [
      { k: 'SPEED', v: `${speedText(p, pe.speed).bpm} · ${speedText(p, pe.speed).hz} · ${speedText(p, pe.speed).sec}`, edit: { get: () => p.bpm, set: (n) => pe.update((q) => { q.bpm = Math.max(0, n); }), unit: 'BPM' } },
      { k: 'SPEED MASTER', v: masterLabel, tap: (el) => openDd(el, speedMasterSpec(show, engine.snap, 'Phaser Speed master', p.speed_master, 'follows its sequence',
        (n) => pe.update((q) => { if (n == null) delete q.speed_master; else q.speed_master = n; }))) },
      { k: 'PHASE', v: `${Math.round(from)} → ${Math.round(to)}`, edit: { from: () => from, get: () => to, set: (n, a) => pe.update((q) => { q.phase_to = n; if (a !== undefined) q.phase_from = a; }), unit: '° from → to' } },
      // MA3 Width: % of a beat (200 % = two beats); Measure: beats in a cycle.
      { k: 'WIDTH', v: `${Math.round((p.width ?? 1) * 100)} %${p.steps.some((s) => s.width != null) ? ' · per step' : ''}`,
        edit: pctEdit((q) => q.width, (q, v) => { q.width = Math.max(0.01, v); for (const s of q.steps) delete s.width; }, 16) },
      { k: 'MEASURE', v: p.measure != null ? `${+p.measure.toFixed(2)} beats` : `Auto · ${+cycleBeats(p).toFixed(2)} beats`,
        edit: { get: () => p.measure ?? cycleBeats(p), set: (n) => pe.update((q) => { q.measure = n > 0 ? n : null; }), unit: 'beats (0 = auto)' } },
      { k: 'SYNC', v: p.sync === false ? 'Off · starts at step 1' : 'On · shared clock', tap: () => pe.update((q) => { q.sync = q.sync === false ? undefined : false; if (q.sync === undefined) delete q.sync; }) },
      // MA3 NShot / Stay / Direction.
      { k: 'NSHOT', v: p.nshot ? `${+p.nshot.toFixed(2)} × then ${p.stay ? 'stay' : 'stop'}` : 'Loop',
        edit: { get: () => p.nshot ?? 0, set: (n) => pe.update((q) => { if (n > 0) q.nshot = n; else delete q.nshot; }), unit: 'cycles (0 = loop)' } },
      { k: 'STAY', v: p.stay ? 'On · keeps the last values' : 'Off · lets go after NShot', tap: () => pe.update((q) => { if (q.stay) delete q.stay; else q.stay = true; }) },
      { k: 'DIRECTION', v: { forward: 'Forward', backward: 'Backward', alternate: 'Alternate · 1-2-3-2-1' }[p.direction ?? 'forward'],
        tap: () => pe.update((q) => { const o = ['forward', 'backward', 'alternate'] as const; const d = o[(o.indexOf(q.direction ?? 'forward') + 1) % 3]; if (d === 'forward') delete q.direction; else q.direction = d; }),
        dd: () => optList('Direction', [['forward', 'Forward'], ['backward', 'Backward'], ['alternate', 'Alternate · 1-2-3-2-1']], p.direction ?? 'forward',
          (d) => pe.update((q) => { if (d === 'forward') delete q.direction; else q.direction = d as 'backward' | 'alternate'; })) },
      { k: 'TRANSITION', v: `${Math.round((p.transition ?? 1) * 100)} %`, edit: pctEdit((q) => q.transition, (q, v) => (q.transition = v)) },
      { k: 'SIZE (Pult)', v: `${Math.round((p.size ?? 1) * 100)} %`, edit: pctEdit((q) => q.size, (q, v) => (q.size = v), 2) },
      { k: 'ON STOP (Pult)', v: { fade: `Fade out · ${+(p.stop_fade ?? 1).toFixed(1)} s`, snap: 'Snap off', finish: 'Finish cycle' }[p.on_stop ?? 'fade'],
        tap: () => pe.update((q) => { const o = ['fade', 'snap', 'finish'] as const; q.on_stop = o[(o.indexOf(q.on_stop ?? 'fade') + 1) % 3]; }),
        dd: () => optList('On stop', [['fade', 'Fade out'], ['snap', 'Snap off'], ['finish', 'Finish cycle']], p.on_stop ?? 'fade',
          (o) => pe.update((q) => { q.on_stop = o as 'fade' | 'snap' | 'finish'; })) },
      { k: 'STOP FADE', v: `${+(p.stop_fade ?? 1).toFixed(2)} s`, edit: { get: () => p.stop_fade ?? 1, set: (n) => pe.update((q) => { q.stop_fade = Math.max(0, n); }), unit: 's' } },
      { k: 'BASE VALUE', v: pe.relative ? 'From cue (relative)' : 'Fixed (absolute)', tap: () => pe.toggleMode() },
      // MA3: a phaser is kept by storing it into a preset (feature pool or 21 All).
      { k: 'STORE', v: 'Store Preset …', tap: () => { ui.line = ''; ui.type('Store Preset '); } },
    ];
  });
  function startEdit(s: Setting, el: Element) {
    if (s.edit) editing = { key: s.k, text: String(+s.edit.get().toFixed(2)), from: s.edit.from && String(+s.edit.from().toFixed(2)) };
    else s.tap?.(el);
  }
  function commitEdit(s: Setting) {
    const n = parseFloat(String(editing?.text ?? ''));
    const from = parseFloat(String(editing?.from ?? ''));
    if (s.edit && Number.isFinite(n)) { s.edit.set(n, Number.isFinite(from) ? from : undefined); pe.flush(); }
    editing = null;
  }

  // ---------------------------------------------------------- 2D (boards 19A/19B)
  let more = $state(false);
  const twoD = $derived(!!p && pe.view === '2d' && pe.panTilt);
  // The pad is square: as big as the window allows, the rest goes to the side column.
  // The tool rows under it take the height they need (they wrap), measured.
  let wrapH = $state(0);
  // The pad (size + 2 px border) and the wrap's 6 px padding must fit the
  // wrap exactly: 8 px left it 6 px too tall, so the wrap scrolled, its
  // scrollbars took height, the pad shrank, the bars went, the pad grew,
  // ~90 times a second (the editor shook with classic scrollbars). The wrap
  // no longer scrolls either.
  const padSize = $derived(Math.floor(mode === 'small' ? Math.min(W - 12, H - 40)
    : Math.min(W * (mode === 'large' ? 0.52 : 0.55), (wrapH || H - 40) - 14)));
  let transpose = $state(false);
  // MA3 2.4 Shapes: call a shape on the phaser; shape values show ‹grey›, values set here win.
  const shapeSpec = (): PickSpec => ({ title: 'Shape',
    choices: (show?.shapes ?? []).map((sh) => ({ words: String(sh.id), no: String(sh.id), name: sh.name, on: p?.shape === sh.id })),
    actions: pe.shape ? [{ label: 'Reset to shape', run: () => pe.resetToShape() }, { label: 'Unlink shape', run: () => pe.unlinkShape() }] : [],
    onpick: (w) => { const sh = show?.shapes?.find((x) => String(x.id) === w); if (sh) void pe.callShape(sh); } });
  // ‹grey› = from the linked shape, not set here.
  const inh = (i: number, f: StepField) => !!p && inherited(p, i, f);
  const run = (fn: () => void) => { fn(); pe.flush(); };
  // Size / Rotate / Width chips: a number field in place.
  let tool = $state<{ key: 'size' | 'rotate' | 'width'; text: string } | null>(null);
  function openTool(key: 'size' | 'rotate' | 'width') {
    if (!p) return;
    const v = key === 'size' ? (p.size ?? 1) * 100 : key === 'width' ? (p.width ?? 1) * 100 : 0;
    tool = { key, text: String(Math.round(v)) };
  }
  function commitTool() {
    const t = tool, n = parseFloat(t?.text ?? '');
    tool = null;
    if (!t || !Number.isFinite(n)) return;
    if (t.key === 'size') pe.update((q) => { q.size = Math.max(0, Math.min(2, n / 100)); });
    else if (t.key === 'width') pe.update((q) => { q.width = Math.max(0.01, Math.min(16, n / 100)); for (const st of q.steps) delete st.width; });
    else if (n) pe.rotateBy(n);
    pe.flush();
  }
  const pct = (v: number) => `${Math.round(v * 100)}`;
  const sgn = (v: number) => (pe.relative && v > 0 ? '+' : '') + pct(v);
  // Accel / Decel per axis; F = a Free handle (its offset in %).
  const easeAxis = (i: number, a: string, k: 'accel' | 'decel') => { const f = pe.freeAt(i, a); return f ? `F${pct(f[k === 'accel' ? 0 : 1])}` : pct(pe.easeOf(i, a, k)); };
  const easeText = (i: number, k: 'accel' | 'decel') => `${easeAxis(i, 'Pan', k)}/${easeAxis(i, 'Tilt', k)}`;
  function setStepWidth(i: number, pctV: number) {
    if (!Number.isFinite(pctV)) return;
    pe.update((q) => { q.steps[i].width = Math.max(0.01, Math.min(16, pctV / 100)); });
    pe.flush();
  }
  // Phase per fixture (MA3 Change Phase).
  const phaseChips = $derived([...pe.phases.entries()].map(([id, deg]) => ({ id, deg: Math.round(((deg % 360) + 360) % 360) })));
  function phase(op: Parameters<typeof pe.phaseOp>[0]) { pe.phaseOp(op).catch((e) => console.warn('phaser_phase', e.message)); }
  // Per-attribute speed and phase (MA3 phaser layers).
  function layerNum(a: string, key: 'bpm' | 'phase_from' | 'phase_to', text: string) {
    pe.setAttrLayer(a, key, text.trim() === '' ? undefined : parseFloat(text));
    pe.flush();
  }

  // ---------------------------------------------------------- attribute picker
  // The attributes in this phaser (pick = show it), then the ones that can be added.
  const attrSpec = (): PickSpec => ({ title: 'Phaser attributes', numbers: false,
    choices: [...pe.attrs.map((a) => ({ words: a, no: '', name: a, on: a === attr })), ...addable.map((a) => ({ words: '+' + a, no: '', name: `+ ${a}`, note: 'add', on: false }))],
    actions: pe.attrs.length > 1 ? [{ label: `Remove ${attr} from this phaser`, run: () => pe.removeAttr(attr) }] : [],
    onpick: (w) => { if (!w) return; if (w.startsWith('+')) pe.addAttr(w.slice(1)); else pe.chosenAttr = w; } });
  const addable = $derived.by(() => {
    if (!show) return [];
    const have = new Set(pe.attrs);
    const pool = new Set<string>([...ui.featureGroup.attributes, ...(prog?.selection ?? []).flatMap((id) => fixtureAttributes(show, id))]);
    return orderAttributes(pool).filter((a) => !have.has(a));
  });

  // ---------------------------------------------------------- pool / phaser choice
  // Phaser presets (MA3: phasers are stored in presets). Tile n = the n-th one.
  const phPresets = $derived(show ? phaserPresets(show) : []);
  const poolTiles = $derived<Tile[]>(phPresets.map((x, i) => {
    const r = pe.ref;
    return { id: i + 1, label: `${presetAddress(x)} ${x.name}`, state: r && 'preset' in r && r.preset === x.id ? 'sel' : '' };
  }));
  const hasSel = () => (prog?.selection.length ?? 0) > 0;
  // Tap = call that preset on the selection and show it here (MA3 pool tap).
  // Changes then go into the programmer; the preset changes only by Update /
  // Store, or with Edit Preset. No selection: shown, not changeable.
  function tapPool(n: number) {
    const pr = phPresets[n - 1];
    if (!pr) return;
    ui.object(`Preset ${presetAddress(pr)}`, async () => {
      pe.choose({ preset: pr.id });
      if (hasSel()) engine.fire({ cmd: 'apply_preset', preset: pr.id });
    });
  }
  function cycle(dir: number) {
    const id = pe.cycle(dir);
    if (id !== null && hasSel()) engine.fire({ cmd: 'apply_preset', preset: id });
  }
</script>

{#snippet toolRow()}
  <div class="tools">
    <!-- MA3 view modes: 2D (Pan/Tilt pad), 1D (a grid per attribute), Sheet (steps x layers). -->
    <span class="seg">
      {#if pe.panTilt}<button type="button" class="chip" class:on={twoD} onclick={() => (pe.view = '2d')}>2D</button>{/if}
      <button type="button" class="chip" class:on={!twoD && pe.view !== 'sheet'} onclick={() => (pe.view = 'curve')}>1D</button>
      <button type="button" class="chip" class:on={pe.view === 'sheet'} onclick={() => (pe.view = 'sheet')}>Sheet</button>
    </span>
    {#if pe.view === 'sheet'}<button type="button" class="chip" class:on={transpose} onclick={() => (transpose = !transpose)}>Transpose</button>{/if}
    {#if twoD}
      <!-- MA3 2D Values: Absolute, Relative, or both layers together. -->
      <span class="seg">
        <button type="button" class="chip" class:on={!pe.both && !pe.relative} onclick={() => { pe.both = false; pe.layer = 'abs'; }}><span class="iw"><Icon n="abs" /> Abs</span></button>
        <button type="button" class="chip" class:on={!pe.both && pe.relative} onclick={() => { pe.both = false; pe.layer = 'rel'; }}><span class="iw"><Icon n="rel" /> Rel</span></button>
        <button type="button" class="chip" class:on={pe.both} onclick={() => (pe.both = !pe.both)}><span class="iw"><Icon n="absRel" /> Abs+Rel</span></button>
      </span>
      <!-- MA3 Select / Move Point / Move Handles tools. -->
      <span class="seg">
        <button type="button" class="chip" class:on={pe.tool === 'select'} title="Tap points to pick them, drag on the pad to lasso" onclick={() => (pe.tool = 'select')}><span class="iw"><Icon n="pointer" /> Select</span></button>
        <button type="button" class="chip" class:on={pe.tool === 'point'} title="Drag a point; picked points move together" onclick={() => (pe.tool = 'point')}><span class="iw"><Icon n="move" /> Move</span></button>
        <button type="button" class="chip" class:on={pe.tool === 'handles'} title="Drag a point to move both its handles" onclick={() => (pe.tool = 'handles')}><span class="iw"><Icon n="handles" /> Handles</span></button>
      </span>
      <button type="button" class="chip" onclick={() => { pe.addPoint(false); pe.flush(); }}>+ Abs point</button>
      <button type="button" class="chip" onclick={() => { pe.addPoint(true); pe.flush(); }}>+ Rel point</button>
      {#if mode === 'large'}<button type="button" class="chip" disabled={(p?.steps.length ?? 0) <= 1 || pe.selStep === null} onclick={() => { pe.deleteStep(); pe.flush(); }}>Delete point</button>{/if}
    {/if}
    {#if twoD}
      <!-- The calculator's Spline mode (Proportional / Free). -->
      <button type="button" class="chip" title="Spline: P = handles scale with the step change, F = free (bends any axis)"
        onclick={() => (pe.spline = pe.spline === 'p' ? 'f' : 'p')}>Spline <b>{pe.spline === 'p' ? 'P' : 'F'}</b></button>
      <button type="button" class="chip" class:on={more} onclick={() => (more = !more)}><span class="iw">Tools <Icon n="down" /></span></button>
    {/if}
    {#if mode === 'large'}
      {#each [['size', `Size ${pct(p?.size ?? 1)} %`], ['rotate', 'Rotate 0°'], ['width', `Width ${pct(p?.width ?? 1)} %`]] as const as [k, label]}
        {#if k === 'rotate' && !twoD}{:else if tool?.key === k}
          <form class="chip ed" onsubmit={(e) => { e.preventDefault(); commitTool(); }}>
            <!-- svelte-ignore a11y_autofocus -->
            <input class="m" type="number" step="any" bind:value={tool.text} autofocus onblur={commitTool} aria-label={label} />
            <span class="dim">{k === 'rotate' ? '°' : '%'}</span>
          </form>
        {:else}
          <button type="button" class="chip" onclick={() => openTool(k)}>{label}</button>
        {/if}
      {/each}
    {/if}
  </div>
  {#if twoD && more}
    <!-- MA3 2D tools on the picked steps (step bar), and Change Speed. -->
    <div class="tools">
      <button type="button" class="chip" onclick={() => run(() => pe.mirror('Pan'))}><span class="iw"><Icon n="sineFlipX" /> Mirror X</span></button>
      <button type="button" class="chip" onclick={() => run(() => pe.mirror('Tilt'))}><span class="iw"><Icon n="sineFlipY" /> Mirror Y</span></button>
      <button type="button" class="chip" onclick={() => run(() => pe.mirrorTime())}>Mirror time</button>
      <button type="button" class="chip" onclick={() => run(() => pe.swapXY())}><span class="iw"><Icon n="swap" /> Swap XY</span></button>
      <button type="button" class="chip" onclick={() => run(() => pe.flip())}>Flip</button>
      <button type="button" class="chip" onclick={() => run(() => pe.resetSpline())}>Reset spline</button>
      <span class="dim lbl">Speed</span>
      <button type="button" class="chip" onclick={() => run(() => pe.speedBy('x2'))}>×2</button>
      <button type="button" class="chip" onclick={() => run(() => pe.speedBy('d2'))}>÷2</button>
      <button type="button" class="chip" onclick={() => run(() => pe.speedBy('loop'))}>× Loop</button>
      <button type="button" class="chip" onclick={() => run(() => pe.speedBy('fixture'))}>÷ Fixture</button>
    </div>
  {/if}
{/snippet}

<div class="pew" bind:clientHeight={rawPH}>
{#if p && mode !== 'small'}<div class="toolbar">{@render toolRow()}</div>{/if}
<div class="pe {mode}" class:pool={showPool} class:bare={!p} bind:clientWidth={rawW} bind:clientHeight={rawH}
  style:grid-template-columns={twoD && mode !== 'small' ? `${showPool ? '200px ' : ''}${padSize + 14}px minmax(0, 1fr)` : null}>
  {#if showPool}
    <section class="poolcol" aria-label="Phaser pool">
      <div class="sub"><b>Phasers</b><span>presets</span></div>
      <div class="scroll" use:scrollbar><Pool title="Phaser presets" bare tiles={poolTiles} columns={3} showEmpty={false} onTap={tapPool} /></div>
    </section>
  {/if}

  <section class="main" aria-label="Phaser curve">
    <div class="sub">
      <button type="button" class="chip" aria-label="Previous phaser" onclick={() => cycle(-1)}><Icon n="left" /></button>
      {#if p}<b class="nm"><span class="m">{pe.label}</span> {pe.name}</b>{:else}<b>No phaser</b>{/if}
      <button type="button" class="chip" aria-label="Next phaser" onclick={() => cycle(1)}><Icon n="right" /></button>
      {#if p}<button type="button" class="chip" class:on={dd?.spec.title === 'Phaser attributes'} onclick={(e) => openDd(e.currentTarget, attrSpec())}><span class="iw">{twoD ? 'Pan + Tilt' : attr} <Icon n="down" /></span></button>{/if}
      {#if p && mode !== 'small'}<button type="button" class="chip" class:on={dd?.spec.title === 'Shape'} class:ph={!!pe.shape} onclick={(e) => openDd(e.currentTarget, shapeSpec())}><span class="iw">{pe.shape ? `Shape ${pe.shape.id} ${pe.shape.name}` : 'Shape'} <Icon n="down" /></span></button>{/if}
      <span class="dim tgt">{pe.target.label}</span>
      <!-- MA3: a preset changes only by Update / Store (or Edit Preset); here it is not called. -->
      {#if p && pe.readOnly && pe.locked}<span class="hint ro" title="Unlock it in its settings (hold the tile), or select fixtures and call it to change a copy in the programmer">locked</span>{:else if p && pe.readOnly}<span class="hint ro" title="Select fixtures and tap it to call it, then change it and Update; or Edit Preset to change it directly">not called · select fixtures to change it</span>{/if}
      <span style="flex:1"></span>
      {#if mode === 'small' && p}<button type="button" class="chip" aria-label="Open the large editor" onclick={() => (screens.popup = { kind: 'phaser' })}><Icon n="expand" /></button>{/if}
    </div>
    {#if p && mode !== 'small'}
      <!-- MA3: a button per phaser attribute (the editor's At Filter): yellow = edits change it, grey = left alone. -->
      <div class="attrs" role="toolbar" aria-label="Attributes edits change">
        {#each pe.attrs as a (a)}<button type="button" class="ab" class:on={pe.on(a)} aria-pressed={pe.on(a)} onclick={() => pe.toggleOn(a)}>{SHORT[a] ?? a}</button>{/each}
        <button type="button" class="ab all" onclick={() => pe.toggleAllOn()} title="All on / all off">{pe.attrs.every((a) => pe.on(a)) ? 'None' : 'All'}</button>
        {#if mode === 'large'}<span class="hint">{twoD ? (pe.tool === 'handles' ? 'drag a point to bend its curve (both handles)' : 'tap a point, drag it; yellow handles = Accel / Decel') : pe.view === 'sheet' ? 'tap a cell to type a value' : 'drag a step up/down, or sideways to move it in time'}</span>{/if}
      </div>
    {/if}
    {#if !p}
      <div class="empty dim">
        No phaser on this feature in the programmer. MA3 way: set a value, press <Icon n="right" /> on the encoder bar's step bar and set another value; step 2 makes it a phaser. Or start one here, or tap a phaser preset.
        <button type="button" class="chip start" disabled={!engine.snap?.state.programmer.selection.length} onclick={() => pe.startNew().catch((e) => (ui.echo = { text: (e as Error).message, error: true }))}>Start a {pe.featureGroup.name === 'Position' ? 'circle' : 'wave'} on the selection</button>
      </div>
    {:else if twoD}
      <div class="padwrap" bind:clientHeight={wrapH}>
        <PanTiltPad size={padSize} {now} small={mode === 'small'} />
      </div>
    {:else}
      {#if pe.view === 'sheet'}
        <PhaserSheet {transpose} compact={mode !== 'large'} />
      {:else}
        <PhaserCurves small={mode === 'small'} />
      {/if}
      {#if bars.length && pe.view !== 'sheet'}
        <div class="bars" style="grid-template-columns:repeat({bars.length},minmax(0,1fr))" aria-label="Across the group, live">
          {#each bars as b (b.id)}
            <div class="bar"><div class="well"><span style="transform:scaleY({b.h})"></span></div>{#if mode !== 'small'}<span class="m dim">{b.id}</span>{/if}</div>
          {/each}
        </div>
      {/if}
    {/if}
  </section>

  {#if p && mode !== 'small'}
    <div class="side" use:scrollbar>
      {#if pe.view !== 'sheet'}<section aria-label="Steps">
        <div class="sub"><b>Steps</b><span>{p.steps.length}</span><span style="flex:1"></span>
          <button type="button" class="chip" onclick={() => pe.addStep()}>+ Step</button>
          <button type="button" class="chip" disabled={p.steps.length <= 1 || pe.selStep === null} onclick={() => pe.deleteStep()}>− Step</button>
          {#if mode === 'large'}<button type="button" class="chip" onclick={() => pe.reset()}>Reset</button>{/if}
        </div>
        {#if twoD}
          <table>
            <thead><tr><th>Step</th><th>Layer</th><th>Pan</th><th>Tilt</th><th>Width</th>{#if mode === 'large'}<th>Accel P/T</th><th>Decel P/T</th>{/if}</tr></thead>
            <tbody>
              {#each p.steps as _, i}
                {@const pt = [pe.valuesOf('Pan'), pe.valuesOf('Tilt')] as const}
                <tr class:lrn={pe.selStep !== null && pe.picked(i)} onclick={() => (pe.step = i)}>
                  <td class="m">{i + 1}</td>
                  <td>{pe.layerName(i)}</td>
                  {#each [['Pan', pt[0]], ['Tilt', pt[1]]] as const as [a, vals]}
                    <td class="m">
                      {#if pe.selStep === i}
                        <input class="m cell" type="number" step="1" value={Math.round(vals[i] * 100)} aria-label="Step {i + 1} {a}"
                          onchange={(e) => { pe.setStepValue(i, +e.currentTarget.value / 100, a); pe.flush(); }} />
                      {:else}{sgn(vals[i])}{/if}
                    </td>
                  {/each}
                  <td class="m">
                    {#if pe.selStep === i}
                      <input class="m cell" type="number" step="25" min="1" value={Math.round(stepWidth(p, i) * 100)} aria-label="Step {i + 1} width"
                        onchange={(e) => setStepWidth(i, +e.currentTarget.value)} />
                    {:else}<span class:inh={inh(i, 'width')}>{inh(i, 'width') ? `‹${pct(stepWidth(p, i))} %›` : `${pct(stepWidth(p, i))} %`}</span>{/if}
                  </td>
                  {#if mode === 'large'}<td class="m" class:inh={inh(i, 'accel')}>{easeText(i, 'accel')}</td><td class="m" class:inh={inh(i, 'decel')}>{easeText(i, 'decel')}</td>{/if}
                </tr>
              {/each}
            </tbody>
          </table>
        {:else}
        <table>
            <thead><tr><th>Step</th><th>Value</th><th>At</th>{#if mode === 'large' || p.shape != null}<th>Width</th>{/if}{#if mode === 'large'}<th>Accel</th><th>Decel</th>{/if}</tr></thead>
            <tbody>
              {#each p.steps as s, i}
                <tr class:lrn={pe.selStep !== null && pe.picked(i)} onclick={() => (pe.step = i)}>
                  <td class="m">{i + 1}</td>
                  <td class="m">
                    {#if pe.selStep === i}
                      <input class="m cell" type="number" step="1" value={Math.round(pe.stepValues[i] * 100)} aria-label="Step {i + 1} value"
                        onchange={(e) => { pe.setStepValue(i, +e.currentTarget.value / 100); pe.flush(); }} />
                    {:else}{pe.pct(pe.stepValues[i])}{/if}
                  </td>
                  <td class="m">
                    {#if pe.selStep === i && i > 0}
                      <input class="m cell" type="number" step="1" min="1" max="99" value={Math.round(pe.starts[i] * 100)} aria-label="Step {i + 1} at"
                        onchange={(e) => { pe.setStart(i, +e.currentTarget.value / 100); pe.flush(); }} />
                    {:else}{Math.round(pe.starts[i] * 100)} %{/if}
                  </td>
                  {#if mode === 'large' || p.shape != null}
                    <td class="m" class:inh={inh(i, 'width')}>{inh(i, 'width') ? `‹${pct(stepWidth(p, i))} %›` : `${pct(stepWidth(p, i))} %`}</td>
                  {/if}
                  {#if mode === 'large'}
                    {#each ['accel', 'decel'] as const as k}
                      <td class="m" class:inh={inh(i, k) && pe.selStep !== i}>
                        {#if pe.selStep === i}
                          <input class="m cell" type="number" step="25" min="-100" max="200" value={Math.round(pe.easeOf(i, attr, k) * 100)} aria-label="Step {i + 1} {k}"
                            onchange={(e) => { pe.setEase(i, k, +e.currentTarget.value / 100); pe.flush(); }} />
                        {:else}{inh(i, k) && !s.ease?.[attr] ? `‹${Math.round(pe.easeOf(i, attr, k) * 100)} %›` : `${Math.round(pe.easeOf(i, attr, k) * 100)} %`}{/if}
                      </td>
                    {/each}
                  {/if}
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </section>{/if}

      {#if mode === 'large'}
        <section aria-label="Per attribute">
          <div class="sub"><b>Per attribute</b><span>own speed and phase (MA3 phaser layers); empty = the phaser's</span></div>
          <table>
            <thead><tr><th>Attribute</th><th>Speed BPM</th><th>Phase from</th><th>to</th></tr></thead>
            <tbody>
              {#each pe.attrs as a (a)}
                {@const l = p.layers?.[a]}
                <tr>
                  <td>{a}</td>
                  <td><input class="m cell" type="number" step="1" min="0" placeholder={String(+p.bpm.toFixed(1))} value={l?.bpm ?? ''} aria-label="{a} speed"
                    onchange={(e) => layerNum(a, 'bpm', e.currentTarget.value)} /></td>
                  <td><input class="m cell" type="number" step="15" placeholder={String(p.phase_from ?? 0)} value={l?.phase_from ?? ''} aria-label="{a} phase from"
                    onchange={(e) => layerNum(a, 'phase_from', e.currentTarget.value)} /></td>
                  <td><input class="m cell" type="number" step="15" placeholder={String(p.phase_to ?? 0)} value={l?.phase_to ?? ''} aria-label="{a} phase to"
                    onchange={(e) => layerNum(a, 'phase_to', e.currentTarget.value)} /></td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      {/if}
      <section aria-label="Phase per fixture">
        <div class="sub"><b>Phase per fixture</b><span>{pe.phaseFromMatricks ? 'from MAtricks Phase' : 'MA3 Change Phase'}</span><span style="flex:1"></span>
          <button type="button" class="chip" onclick={() => phase('even')}>360</button>
          <button type="button" class="chip" onclick={() => phase('reset')}>Reset</button>
          <button type="button" class="chip" onclick={() => phase('invert')}>Invert</button>
        </div>
        <div class="phases">
          {#each phaseChips as c (c.id)}<span class="pchip m">{c.id} · {c.deg}°</span>{:else}<span class="dim">Runs on no fixtures in the programmer.</span>{/each}
        </div>
      </section>
      {#if mode === 'large'}
        <section class="set" aria-label="Phaser settings">
          <div class="sub"><b>Settings</b><span>also on the encoder bar: Speed, Phase, Accel, Decel, Transition, Width layers</span></div>
          <div class="tiles">
            {#each settingsTiles as s (s.k)}
              {#if editing?.key === s.k}
                <form class="tile ed" onsubmit={(e) => { e.preventDefault(); commitEdit(s); }}
                  onfocusout={(e) => { if (editing && !(e.relatedTarget instanceof Node && e.currentTarget.contains(e.relatedTarget))) commitEdit(s); }}>
                  <span class="n">{s.k} · {s.edit?.unit}</span>
                  <!-- svelte-ignore a11y_autofocus -->
                  <span class="flds">{#if editing.from !== undefined}<input class="m" type="number" step="any" bind:value={editing.from} autofocus aria-label="{s.k} from" /><span class="dim">→</span>{/if}
                    <input class="m" type="number" step="any" bind:value={editing.text} autofocus={editing.from === undefined} aria-label={editing.from !== undefined ? `${s.k} to` : s.k} /></span>
                  <button type="submit" hidden aria-label="Set">Set</button>
                </form>
              {:else}
                <button type="button" class="tile" onclick={(e) => startEdit(s, e.currentTarget)}
                  onpointerdown={(e) => { if (s.dd) holdAt = e.currentTarget.getBoundingClientRect(); }} use:holdAction={s.dd ? () => holdAt && s.dd && (dd = { spec: s.dd(), at: holdAt }) : null}><span class="n">{s.k}</span><span class="l">{s.v}</span></button>
              {/if}
            {/each}
          </div>
        </section>
      {:else}
        <div class="dim note">Speed, phase, width, transition, accel and decel: the encoder bar's layers. Wings and blocks: MAtricks. Make the window bigger for all settings.</div>
      {/if}
    </div>
  {/if}

  {#if dd}<PickDropdown at={dd.at} spec={dd.spec} onclose={() => (dd = null)} />{/if}
</div>
{#if p && mode !== 'small'}<PhaserStepBar size={mode === 'large' ? 'L' : 'M'} />{:else if p && PH >= 200}<PhaserStepBar size="S" />{/if}
</div>

<style>
  .toolbar { background: var(--win); border-bottom: 1px solid #262626; padding: 4px 0 0; flex: none; }
  .pew { height: 100%; display: flex; flex-direction: column; min-height: 0; }
  .pe { flex: 1; min-height: 0; position: relative; display: grid; gap: 2px; background: #000; grid-template-columns: minmax(0, 1fr); grid-template-areas: 'main'; }
  .pe.medium { grid-template-columns: minmax(0, 1fr) minmax(250px, 46%); grid-template-areas: 'main side'; }
  .pe.large { grid-template-columns: minmax(0, 1fr) minmax(360px, 46%); grid-template-areas: 'main side'; }
  .pe.large.pool { grid-template-columns: 200px minmax(0, 1fr) minmax(360px, 42%); grid-template-areas: 'pool main side'; }
  /* No phaser: nothing goes in the side column, so the message fills the window (no black half). */
  .pe.bare { grid-template-columns: minmax(0, 1fr); grid-template-areas: 'main'; }
  .pe.bare.pool { grid-template-columns: 200px minmax(0, 1fr); grid-template-areas: 'pool main'; }
  section, .side { background: var(--win); min-width: 0; min-height: 0; display: flex; flex-direction: column; }
  .poolcol { grid-area: pool; }
  .main { grid-area: main; }
  .attrs { display: flex; gap: 3px; padding: 0 6px 4px; flex-wrap: wrap; }
  .ab { height: 24px; padding: 0 10px; border: 1px solid #3a3a3a; border-radius: 3px; background: #1e1e1e; color: #777; font-size: 12px; font-weight: 600; cursor: pointer; }
  .ab.on { color: var(--sel); border-color: #6b5a10; background: #26220f; }
  .ab.all { color: #bbb; font-weight: 500; }
  .seg { display: inline-flex; gap: 2px; padding-right: 6px; margin-right: 2px; border-right: 1px solid #2a2a2a; }
  .side { grid-area: side; overflow: auto; overscroll-behavior: contain; gap: 2px; background: #000; }
  .side > section { flex: none; }
  .side > .set { flex: 1; }
  .scroll { flex: 1; min-height: 0; overflow: auto; }
  .sub { height: var(--bar-h); flex: none; display: flex; align-items: center; gap: 6px; padding: 0 6px; background: #171717;
    border-bottom: 1px solid var(--line); font-size: 11px; color: #a8a8a8; white-space: nowrap; overflow: hidden; }
  .sub b { color: #d6d6d6; font-weight: 600; }
  .nm { overflow: hidden; text-overflow: ellipsis; max-width: 40%; }
  .tgt { overflow: hidden; text-overflow: ellipsis; }
  .hint { color: var(--dim); overflow: hidden; text-overflow: ellipsis; }
  /* In the attribute row there is room; it wraps instead of being cut off. */
  .attrs .hint { margin-left: auto; align-self: center; font-size: 11px; white-space: normal; }
  .empty .start { display: block; margin-top: 10px; height: 32px; }
  .empty { padding: 12px; }
  .grid { stroke: #1f1f1f; }
  .line { fill: none; stroke: var(--prog); stroke-width: 2; }
  .pt { fill: #0d0d0d; stroke: var(--sel); stroke-width: 2; }
  .pt.on { fill: var(--sel); }
  .hit { fill: transparent; cursor: grab; touch-action: none; outline: none; }
  .bars { flex: none; height: clamp(28px, 18%, 120px); display: grid; gap: 4px; padding: 0 6px 6px; }
  .bar { display: flex; flex-direction: column; gap: 2px; min-height: 0; min-width: 0; }
  .well { flex: 1; position: relative; background: #1b1b1b; }
  /* scaleY, not height: the bars move at display rate, and a transform skips layout and paint. */
  .well span { position: absolute; inset: 0; transform-origin: bottom; background: var(--prog); }
  .bar .m { font-size: 9px; text-align: center; overflow: hidden; }
  tr { cursor: pointer; }
  tr.lrn td { background: var(--sel-bg); color: var(--sel); }
  .cell { width: 52px; height: 24px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 4px; font-size: 12px; }
  .cv { height: 24px; padding: 0 6px; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; color: inherit; font-size: 11px; }
  .chip { height: calc(var(--bar-h) - 4px); min-width: 26px; padding: 0 8px; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; font-size: 11px; flex: none; }
  .chip.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .chip.red { border-color: #5a2a2a; color: #f0a49a; }
  .chip:disabled { opacity: .35; }
  .tiles { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .tiles .tile { height: 46px; }
  .tile.ed { border-color: var(--sel-edge); }
  .flds { display: flex; align-items: center; gap: 4px; }
  .tile.ed input { min-width: 0; height: 22px; width: 100%; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 6px; font-size: 13px; }
  .note { padding: 8px; font-size: 11px; line-height: 1.4; background: var(--win); flex: 1; }
  .padwrap { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 4px; padding: 6px; overflow: hidden; }
  .tools { display: flex; flex-wrap: wrap; gap: 2px; padding: 0 6px 4px; }
  .padwrap .tools { padding: 0; }
  .toolrows { flex: none; display: flex; flex-direction: column; gap: 2px; }
  .tools .chip { height: 26px; }
  .inh { color: var(--dim, #8f8f8f); }
  .chip.ph { color: var(--phaser); }
  .tools .lbl { align-self: center; font-size: 11px; padding: 0 2px 0 8px; }
  .chip.ed { display: inline-flex; align-items: center; gap: 4px; border-color: var(--sel-edge); }
  .chip.ed input { width: 56px; height: 20px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 4px; font-size: 12px; }
  .phases { display: flex; flex-wrap: wrap; gap: 2px; padding: 4px 6px; font-size: 11px; background: var(--win); }
  .pchip { height: 22px; display: inline-flex; align-items: center; padding: 0 6px; border: 1px solid var(--tile-line); border-radius: 2px; color: var(--phaser); font-size: 11px; }
  .small { font-size: 11px; }
</style>
