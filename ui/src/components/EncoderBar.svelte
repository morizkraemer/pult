<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // MA3 encoder bar (board A2 on this thread's canvas; sizes on board B).
  // Large: settings column (Sync, Align, Readout), feature groups with
  // Phaser and MAtricks, the layer row (colour-coded: red values, green
  // fade, orange delay, purple whole phaser, cyan per step) with the step
  // bar at its end, five encoders, Stomp and Selection, Grand Master.
  // Medium folds settings into ⚙, layers into Layer ▾ and the tools into ⋯
  // (4 encoders); small also folds All into ⋯ (2 encoders).
  //
  // MA3 programmer steps: a value is step 1; › goes to step 2 and a value
  // there makes that attribute a phaser. The engine does it (steps.rs).
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { FEATURE_GROUPS, fixtureAttributes, groupOf, orderAttributes, programmerAttributes, SHORT } from '../lib/attributes';
  import Encoder from './Encoder.svelte';
  import Fader from './Fader.svelte';
  import { expandUnits, unitDefault } from '../lib/fixtureId';
  import { channelOf, degrees, rangeAt, valueText } from '../lib/channels';
  import { controller } from '../lib/controller.svelte';
  import { screens } from '../lib/screen.svelte';
  import { swipeTile, type SwipeTarget } from '../lib/swipey.svelte';
  import { ALIGNS } from '../lib/matricks';
  import { NO_MATRICKS, presetAddress, type ChannelDef, type FixtureId, type Preset } from '../lib/types';
  import { calc, type CalcKey } from '../lib/calc.svelte';
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { focus, stepper, type FocusTarget } from '../lib/focus.svelte';
  import {
    LAYERS, LAYER_GROUPS, layerGroupOf, type LayerGroup, LAYER_COLOR, LAYER_SCALE, MEASURE_STEP_TURN, LAYER_TINT, isPhaserLayer, layerInfo, layerReadout, LAYER_CALC, layerValue, stepBar, stepStrip, stepsText, unitStepValues, type Layer,
  } from '../lib/steps';
  import { MARK_COLOR, MARK_LABEL, marksOver, programmerMarks, sortKinds, type MarkKind } from '../lib/marks';

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  const prog = $derived(snap?.state.programmer);
  const selection = $derived(prog?.selection ?? []);
  // Next / Prev stepping: the active part of the selection stands for it.
  const activeSel = $derived<FixtureId[]>(snap?.selection?.active?.length ? snap.selection.active : selection);
  const selAttrs = $derived(show ? new Set(selection.flatMap((id) => fixtureAttributes(show, id))) : new Set<string>());
  const encoders = $derived(orderAttributes(selAttrs).filter((a) => groupOf(a) === ui.featureGroup));

  let W = $state(0), H = $state(0);
  let { inWindow = false }: { inWindow?: boolean } = $props();
  // Board B: large ≥ 1100 px, medium ≥ 620 px, else small.
  // A short window (2 rows) has no room for the three large rows.
  const size = $derived<'L' | 'M' | 'S'>((W === 0 || W >= 1100) && (!inWindow || H === 0 || H >= 170) ? 'L' : W >= 620 ? 'M' : 'S');
  const PER_PAGE = $derived(size === 'L' ? 5 : size === 'M' ? 4 : 2);
  let menu = $state<'fg' | 'layer' | 'set' | 'more' | null>(null);
  $effect(() => { if (size === 'L') menu = null; });
  let encPage = $state(0);
  const pages = $derived(Math.max(1, Math.ceil(encoders.length / PER_PAGE)));
  const page = $derived(Math.min(encPage, pages - 1));
  const shownAttrs = $derived(encoders.slice(page * PER_PAGE, (page + 1) * PER_PAGE));
  // MA3: tap a group to pick it; tap the picked group again to activate
  // its attributes in the programmer (their values as they are now), and
  // once more to take them out. Pages turn on the page button.
  function pickGroup(g: (typeof FEATURE_GROUPS)[number]) {
    if (ui.featureGroup !== g) { ui.featureGroup = g; encPage = 0; return; }
    activateGroup(g);
  }
  function activateGroup(g: (typeof FEATURE_GROUPS)[number]) {
    if (!show || !selection.length) return;
    const attrs = orderAttributes(selAttrs).filter((a) => groupOf(a) === g);
    if (!attrs.length) return;
    const vals = prog?.values ?? {};
    const all = attrs.every((a) => unitsWith(a).every((id) => vals[String(id)]?.[a] !== undefined));
    if (all) {
      engine.fire({ cmd: 'remove_values', attributes: attrs });
      ui.echo = { text: `${g.name}: values taken out of the programmer`, error: false };
    } else {
      for (const a of attrs) engine.fire({ cmd: 'nudge_attribute', attribute: a, delta: 0 });
      ui.echo = { text: `${g.name}: ${attrs.length} attribute${attrs.length === 1 ? '' : 's'} active. Tap ${g.name} again to take them out`, error: false };
    }
  }
  const touched = $derived(show && prog ? programmerAttributes(show, prog.lines, prog.values) : new Map());
  // MA3 markers: what the programmer holds, per kind (lib/marks).
  const marks = $derived(show ? programmerMarks(show, prog) : new Map());
  /** Kinds a feature group holds anywhere in the programmer (MA3: as long as there are active values). */
  const groupKinds = (g: (typeof FEATURE_GROUPS)[number]) => {
    if (!show) return [] as MarkKind[];
    const attrs = new Set<string>();
    for (const m of marks.values()) for (const a of m.keys()) if (groupOf(a) === g) attrs.add(a);
    return sortKinds(marksOver(show, marks, attrs));
  };
  /** Kinds the selection holds for one attribute. */
  const attrKinds = (a: string) => (show ? sortKinds(marksOver(show, marks, [a], selection)) : []);
  /** Layer buttons: marked when the selection holds data in that layer. */
  const selKinds = $derived(show ? marksOver(show, marks, selAttrs, selection) : new Set<MarkKind>());
  const layerMark = (l: Layer): MarkKind | null => {
    const k = layerInfo(l).kind;
    if (l === 'absolute') return selKinds.has('abs') ? 'abs' : selKinds.has('preset') ? 'preset' : null;
    if (l === 'relative') return selKinds.has('rel') ? 'rel' : null;
    if (l === 'fade' || l === 'delay') return selKinds.has(l) ? l : null;
    if (k === 'phaser' || k === 'step') return selKinds.has('phaser') ? 'phaser' : null;
    return null;
  };
  // Medium / small: the folded buttons carry every group's and layer's markers.
  const allKinds = $derived(show ? sortKinds(new Set(FEATURE_GROUPS.flatMap((g) => groupKinds(g)))) : []);
  const layerKinds = $derived(sortKinds(new Set(LAYERS.map((l) => layerMark(l.id)).filter((k): k is MarkKind => !!k))));
  const parked = $derived(show && prog ? programmerAttributes(show, prog.inactive_lines ?? [], prog.inactive_values ?? {}) : new Map());

  // ---- step bar ------------------------------------------------------
  const sb = $derived(stepBar(prog, snap?.selection?.phaser_steps));
  const moveStep = (move: unknown) => engine.fire({ cmd: 'phaser_step', move });
  const stepEdit = (op: string) => engine.fire({ cmd: 'step_edit', op });
  // Hold the step number: the step Swipey (board A2), in compass order.
  const stepTarget = $derived<SwipeTarget>({
    words: `Step ${sb.all ? 'All' : sb.cur + 1}`, name: sb.text, empty: false,
    keys: [
      { label: 'Insert before', run: () => stepEdit('insert_before'), off: sb.all },
      { label: 'Copy to next', run: () => stepEdit('copy_next'), off: sb.all || sb.ghost },
      { label: 'Insert after', run: () => stepEdit('insert_after'), off: sb.all || sb.ghost },
      { label: '◂ Move', run: () => stepEdit('move_left'), off: sb.all || sb.cur === 0 || sb.ghost },
      { label: 'Move ▸', run: () => stepEdit('move_right'), off: sb.all || sb.cur + 1 >= sb.m },
      { label: 'Keep only 1', run: () => stepEdit('keep_first'), off: sb.m <= 1 },
      { label: 'Delete', run: () => stepEdit('delete'), off: sb.all || sb.ghost || sb.m <= 1, danger: true },
      { label: 'All steps', run: () => moveStep('all') },
    ],
  });
  // A tap on the step number latches MA3's "hold Step": each preset tapped
  // then fills its own step.
  const toggleStepHeld = () => {
    ui.stepHeld = !ui.stepHeld;
    ui.echo = { text: ui.stepHeld ? 'Step held: each preset you tap fills its own step. Tap the step number again to let go.' : '', error: false };
  };

  // ---- values and readout ----------------------------------------------
  const unitOf = (a: string): FixtureId | undefined => (show ? expandUnits(show, activeSel, a)[0] : undefined);
  const chOf = (a: string): ChannelDef | undefined => { const id = unitOf(a); return show && id !== undefined ? channelOf(show, id, a) : undefined; };
  function liveOf(a: string): number | undefined {
    const id = unitOf(a);
    if (!show || id === undefined) return undefined;
    // The value before Highlight and masters (MA3: Highlight does not make
    // the Dimmer encoder read 100). Nothing playing on it: the default.
    const k = String(id);
    const live = snap?.selection?.live;
    return live?.[k]?.[a] ?? (live ? undefined : engine.seen?.[k]?.[a]) ?? prog?.values[k]?.[a] ?? unitDefault(show, id, a);
  }
  /** First and last unit's value of the active selection, when they
   * differ (a fan, or Align spreading a turn): "20 › 80" on the tile. */
  function spreadOf(a: string): [number, number] | null {
    if (!show) return null;
    const us = expandUnits(show, activeSel, a);
    if (us.length < 2) return null;
    const live = snap?.selection?.live;
    const at = (id: FixtureId) => {
      const k = String(id);
      return live?.[k]?.[a] ?? (live ? undefined : engine.seen?.[k]?.[a]) ?? prog?.values[k]?.[a] ?? unitDefault(show!, id, a);
    };
    const first = at(us[0]), last = at(us[us.length - 1]);
    if (first === undefined || last === undefined) return null;
    return Math.abs(first - last) > 0.0005 ? [first, last] : null;
  }
  /** MA3 Readout: percent, natural (degrees, slot names) or DMX. */
  function fmtOf(a: string): (v: number) => string {
    const ch = chOf(a);
    if (ui.readout === 'dmx') return (v) => String(Math.round(v * 255));
    if (ui.readout === 'natural' && (ch?.ranges?.length || ch?.physical)) return (v) => valueText(ch, v);
    return (v) => String(Math.round(v * 100));
  }
  const READOUTS = { percent: '%', natural: 'Natural', dmx: 'DMX' } as const;
  const cycleReadout = () => (ui.readout = ui.readout === 'percent' ? 'natural' : ui.readout === 'natural' ? 'dmx' : 'percent');
  const res = $derived(ui.resolution === 'fine' ? 0.1 : 1);
  const toggleRes = () => (ui.resolution = ui.resolution === 'fine' ? 'coarse' : 'fine');

  const unitsWith = (a: string) => (show ? expandUnits(show, selection, a) : []);
  const isActive = (a: string) => unitsWith(a).some((id) => touched.get(id)?.has(a));
  const isParked = (a: string) => unitsWith(a).some((id) => parked.get(id)?.has(a));

  type Enc = { a: string; name: string; value: number | undefined; text?: string; format?: (v: number) => string; active: boolean; inactive: boolean;
    fn: string; ranges: boolean; kinds: MarkKind[]; steps?: { text: string; on: boolean; ghost: boolean; more?: boolean }[]; phased: boolean; idle: boolean; color?: string };
  const layer = $derived(ui.encoderLayer);
  const lcolor = $derived(LAYER_COLOR[layerInfo(layer).kind]);
  // The strip names the channel function the value is in. A running phaser
  // crosses ranges every few frames (Dim → Open at full) and the name
  // flickered, so a new name shows only once it has held for 250 ms.
  const FN_HOLD_MS = 250;
  const fnSeen = new Map<string, { shown: string; cand: string; since: number }>();
  let fnTick = $state(0);
  let fnTimer: ReturnType<typeof setTimeout> | undefined;
  function steadyFn(a: string, raw: string): string {
    const now = performance.now();
    const s = fnSeen.get(a);
    if (!s) { fnSeen.set(a, { shown: raw, cand: raw, since: now }); return raw; }
    if (raw === s.shown) { s.cand = raw; return raw; }
    if (raw !== s.cand) { s.cand = raw; s.since = now; }
    if (now - s.since >= FN_HOLD_MS) { s.shown = raw; return raw; }
    // Look again once it could have held long enough, even if nothing moves.
    clearTimeout(fnTimer);
    fnTimer = setTimeout(() => fnTick++, FN_HOLD_MS + 20);
    return s.shown;
  }

  const encs = $derived.by<Enc[]>(() => {
    if (!show) return [];
    void fnTick;
    return shownAttrs.map((a) => {
      const id = unitOf(a);
      const ch = chOf(a);
      const live = liveOf(a);
      const fmt = fmtOf(a);
      const sv = id !== undefined ? unitStepValues(show, prog, id, a) : null;
      const phased = !!sv && sv.length > 1;
      const rng = live !== undefined ? rangeAt(ch, live) : undefined;
      const fn = steadyFn(a, `${groupOf(a).name} · ${rng?.name ?? SHORT[a] ?? a}${ch?.ranges?.length ? ' ▾' : ''}`);
      const kinds = attrKinds(a);
      // MA3 value colour by source: preset cyan, relative mauve, else red.
      const vcolor = kinds.includes('abs') ? undefined : kinds.includes('preset') ? MARK_COLOR.preset : kinds.includes('rel') ? MARK_COLOR.rel : undefined;
      const base = { a, name: SHORT[a] ?? a, fn, ranges: !!ch?.ranges?.length, active: isActive(a), inactive: isParked(a), phased, kinds, color: vcolor };
      if (layer === 'absolute') {
        const steps = sv || sb.cur > 0 || sb.m > 1 ? stepStrip(sv, sb.cur, sb.m, sb.all, fmt, live) : undefined;
        if (sv && sb.all) return { ...base, value: sv[0], text: stepsText(sv, fmt), steps, idle: false };
        if (sv) {
          const v = sv[sb.cur];
          return { ...base, name: `${base.name} · step ${sb.cur + 1}`, value: v, text: v === undefined ? 'empty' : undefined, format: fmt, steps, idle: false };
        }
        if (sb.cur > 0 && !sb.all) return { ...base, name: `${base.name} · step ${sb.cur + 1}`, value: live, text: 'empty', steps, idle: false };
        const deg = degrees(ch, 0) !== undefined && ui.readout === 'natural';
        // Fanned values, or Align on (the first fixture may not move at
        // all): show first › last instead of the first fixture alone, and
        // no finger preview (each fixture moves by its own share).
        const spread = spreadOf(a);
        if (spread || align !== 'off') {
          const [f, l] = spread ?? [live ?? 0, live ?? 0];
          return { ...base, value: live, text: spread ? `${fmt(f)} › ${fmt(l)}` : fmt(f), steps, idle: false };
        }
        return { ...base, value: live, format: deg || ui.readout !== 'percent' ? fmt : undefined, steps, idle: false };
      }
      // Phaser layers: what the phaser does to this attribute.
      const r = id !== undefined ? layerReadout(show, prog, id, a, layer, unitsWith(a)) : null;
      return { ...base, name: `${base.name} ${layerInfo(layer).short.toLowerCase()}`, value: r?.value ?? 0, text: r?.text ?? '–', active: !!r, idle: !r, color: lcolor };
    });
  });

  // One turn: the attribute, or (Link Values Feature) every attribute on the bar.
  // Measure lands on musical values: quarter beats, eighths in Fine
  // (Moriz, 9 Dec). The turn adds up until a step is reached.
  const measureTurn = stepper(MEASURE_STEP_TURN);
  function turn(a: string, d: number) {
    const attrs = ui.linkValues === 'feature' ? shownAttrs : [a];
    if (layer === 'measure') {
      const n = measureTurn(d);
      if (!n) return;
      const beats = n * (ui.resolution === 'fine' ? 0.125 : 0.25);
      for (const x of attrs) engine.fire({ cmd: 'nudge_layer', layer, attribute: x, delta: beats });
      return;
    }
    d *= res;
    for (const x of attrs) {
      if (layer === 'absolute') engine.fire({ cmd: 'nudge_attribute', attribute: x, delta: d });
      else if (isPhaserLayer(layer)) engine.fire({ cmd: 'nudge_layer', layer, attribute: x, delta: d * (LAYER_SCALE[layer] ?? 1) });
    }
  }
  const nudge = (a: string) => (d: number) => turn(a, d);

  // ---- focused value and calculator (calculator canvas, boards A, B, D) ----
  // Tap a tile: it becomes the focused value a hardware encoder turns.
  // Double tap: the calculator for it. (Moriz's gestures, not MA3's.)
  const encId = (a: string) => `enc:${a}`;
  const pctText = (a: string, v: number | undefined) => (v === undefined ? '–' : `${fmtOf(a)(v)}${ui.readout === 'percent' ? ' %' : ''}`);
  function encFocus(a: string): FocusTarget {
    const lay = layer;
    return {
      id: encId(a),
      label: `${SHORT[a] ?? a}${lay === 'absolute' ? '' : ` ${layerInfo(lay).short.toLowerCase()}`}`,
      text: () => { const e = encs.find((x) => x.a === a); return e?.text ?? pctText(a, e ? e.value : liveOf(a)); },
      turn: (d) => turn(a, d),
      calc: () => attrCalc(a),
      step: (dir) => {
        const i = encoders.indexOf(a);
        if (i < 0 || !encoders.length) return null;
        const j = (i + dir + encoders.length) % encoders.length;
        encPage = Math.floor(j / PER_PAGE);
        return encFocus(encoders[j]);
      },
    };
  }
  const hasAttr = (p: Preset, a: string) =>
    !!(p.global?.[a] !== undefined || Object.values(p.per_type ?? {}).some((v) => v[a] !== undefined) || Object.values(p.per_fixture ?? {}).some((v) => v[a] !== undefined));
  const r3 = (v: number) => String(Math.round(v * 1000) / 1000);
  /** MA3 calculator for an attribute: % / natural / DMX readouts, Specials, Presets, Channel sets. */
  function attrCalc(a: string, at?: Element) {
    if (!show) return;
    if (layer !== 'absolute') { layerCalc(a, at); return; }
    const ch = chOf(a), id = unitOf(a), name = SHORT[a] ?? a;
    const e = encs.find((x) => x.a === a);
    const v = e ? e.value : liveOf(a);
    const run = (t: string) => void ui.run(`Attribute "${a}" At ${t}`);
    type R = { label: string; to: (v: number) => number; from: (d: number) => number; integer?: boolean };
    const pct: R = { label: '%', to: (x) => x, from: (d) => d };
    const dmx: R = { label: 'DMX', to: (x) => x * 2.55, from: (d) => d / 2.55, integer: true };
    const p = ch?.physical;
    const nat: R | null = p ? { label: '°', to: (x) => p[0] + (p[1] - p[0]) * x / 100, from: (d) => ((d - p[0]) / (p[1] - p[0])) * 100 } : null;
    const all = [pct, ...(nat ? [nat] : []), dmx];
    const first = ui.readout === 'dmx' ? dmx : ui.readout === 'natural' && nat ? nat : pct;
    const readouts = [first, ...all.filter((x) => x !== first)];
    const specials: CalcKey[] = [
      { label: 'Release', run: () => run('Release') },
      { label: 'Full', sub: '100 %', run: () => run('100') },
      { label: 'Zero', sub: '0 %', run: () => run('0') },
      ...(id !== undefined ? [((d: number) => ({ label: 'Default', sub: `${Math.round(d * 100)} %`, run: () => run(r3(d * 100)) }))(unitDefault(show, id, a) ?? 0)] : []),
    ];
    const presets: CalcKey[] = show.presets.filter((x) => hasAttr(x, a))
      .map((x) => ({ label: x.name || `Preset ${presetAddress(x)}`, sub: presetAddress(x), run: () => void ui.run(`At Preset ${presetAddress(x)}`) }));
    const channelSets: CalcKey[] = (ch?.ranges ?? []).map((r) => ({
      label: r.name, sub: `${Math.round(r.from * 100)}–${Math.round(r.to * 100)} %`,
      run: () => engine.fire({ cmd: 'set_attribute', attribute: a, value: (r.from + r.to) / 2 }),
    }));
    const n = selection.length;
    calc.open({
      title: name, layer: `Absolute${sb.cur > 0 && !sb.all ? ` · step ${sb.cur + 1}` : ''}`, context: `${n} fixture${n === 1 ? '' : 's'}`,
      value: v === undefined ? null : v * 100, min: 0, max: 100, unit: '%', thru: n > 1,
      readouts, specials, presets, channelSets,
      anchor: at?.getBoundingClientRect(),
      apply: (x, thru) => run(thru === undefined ? r3(x) : `${r3(x)} Thru ${r3(thru)}`),
    });
  }
  /** MA3: the calculator edits the layer the encoder is on. Phase takes
   * Thru (first to last fixture, as `Phase 0 Thru 270`); the others set
   * the value on every phaser that moves the attribute (Link Values
   * Feature: every attribute on the bar). */
  function layerCalc(a: string, at?: Element) {
    if (!show) return;
    const spec = LAYER_CALC[layer], info = layerInfo(layer), name = SHORT[a] ?? a;
    const id = unitOf(a);
    const raw = spec && id !== undefined ? layerValue(show, prog, id, a, layer) : null;
    if (!spec || raw === null) {
      ui.echo = { text: spec ? `${name}: no phaser moves it, so ${info.label} has nothing to set` : `${info.label}: turn the encoder`, error: false };
      return;
    }
    const n = selection.length;
    const phase = layer === 'phase';
    calc.open({
      title: name, layer: `${info.label}${!phase && layer !== 'speed' && layer !== 'measure' && sb.cur > 0 && !sb.all ? ` · step ${sb.cur + 1}` : sb.all ? ' · all steps' : ''}`,
      context: `${n} fixture${n === 1 ? '' : 's'}`,
      value: r3n(spec.to(raw)), min: spec.min, max: spec.max, unit: spec.unit, thru: phase && n > 1,
      specials: layerSpecials(a, phase),
      anchor: at?.getBoundingClientRect(),
      apply: (x, thru) => {
        if (phase) { engine.fire({ cmd: 'phaser_phase', op: { spread: { from: x, to: thru ?? x } } }); return; }
        const attrs = ui.linkValues === 'feature' ? shownAttrs : [a];
        for (const t of attrs) engine.fire({ cmd: 'set_layer', layer, attribute: t, value: spec.from(x) });
      },
    });
  }
  /** Ready values beside the pad (MA3 Specials tab), per layer. Phase:
   * spreads over the selection by MAtricks order, as `Phase x Thru y`. */
  function layerSpecials(a: string, phase: boolean): CalcKey[] {
    const spread = (from: number, to: number) => () => engine.fire({ cmd: 'phaser_phase', op: { spread: { from, to } } });
    if (phase) return [
      { label: '0 Thru 360', sub: 'even, a full wave', run: () => engine.fire({ cmd: 'phaser_phase', op: 'even' }) },
      { label: '0 Thru 180', sub: 'half wave', run: spread(0, 180) },
      { label: '0 Thru 90', sub: 'quarter', run: spread(0, 90) },
      { label: '360 Thru 0', sub: 'reversed', run: spread(360, wrapEnd(360, -1)) },
      { label: '0 Thru 720', sub: 'two waves', run: spread(0, wrapEnd(720, 1)) },
      { label: '0', sub: 'all together', run: spread(0, 0) },
      { label: '180', sub: 'all, half off', run: spread(180, 180) },
      { label: 'Reset', sub: "phaser's own", run: () => engine.fire({ cmd: 'phaser_phase', op: 'reset' }) },
    ];
    const set = (v: number) => () => {
      const attrs = ui.linkValues === 'feature' ? shownAttrs : [a];
      for (const t of attrs) engine.fire({ cmd: 'set_layer', layer, attribute: t, value: v });
    };
    const keys = (vs: [string, number, string?][]) => vs.map(([label, v, sub]) => ({ label, sub, run: set(v) }));
    switch (layer) {
      case 'speed': return keys([['30 BPM', 30], ['60 BPM', 60], ['90 BPM', 90], ['120 BPM', 120], ['128 BPM', 128], ['240 BPM', 240]]);
      case 'measure': return keys([['1 beat', 1], ['2 beats', 2], ['4 beats', 4, 'one bar'], ['8 beats', 8], ['16 beats', 16]]);
      case 'accel': case 'decel': return keys([['0 %', 0, 'linear'], ['50 %', 0.5], ['100 %', 1, 'full ease'], ['-50 %', -0.5]]);
      case 'transition': return keys([['0 %', 0, 'snap'], ['50 %', 0.5], ['100 %', 1, 'smooth']]);
      case 'width': return keys([['25 %', 0.25], ['50 %', 0.5], ['100 %', 1, 'one beat'], ['200 %', 2]]);
      case 'relative': return keys([['0', 0, 'no offset'], ['+25 %', 0.25], ['-25 %', -0.25], ['+50 %', 0.5], ['-50 %', -0.5]]);
      default: return [];
    }
  }
  // ---- Quick values in the tiles (board F, Moriz 10 Dec) ----
  type QK = { label: string; run: () => void; on?: boolean; wide?: boolean; title?: string };
  const keyMode = $derived<'side' | 'row' | 'none'>(size === 'L' ? 'side' : size === 'M' ? 'row' : 'none');
  const atPct = (a: string, v: number) => () => void ui.run(`Attribute "${a}" At ${r3(v)}`);
  const setL = (a: string, l: Layer, v: number) => () => {
    for (const t of ui.linkValues === 'feature' ? shownAttrs : [a]) engine.fire({ cmd: 'set_layer', layer: l, attribute: t, value: v });
  };
  /** Scales the layer's value (Speed × 2): from each attribute's own value. */
  const scaleL = (a: string, l: Layer, f: number) => () => {
    if (!show) return;
    for (const t of ui.linkValues === 'feature' ? shownAttrs : [a]) {
      const id = unitOf(t); const v = id !== undefined ? layerValue(show, prog, id, t, l) : null;
      if (v !== null) engine.fire({ cmd: 'set_layer', layer: l, attribute: t, value: v * f });
    }
  };
  const phaseOp = (op: unknown) => () => engine.fire({ cmd: 'phaser_phase', op });
  /** Degrees as a share of the channel's range (Pan −90°). */
  const degShare = (a: string, deg: number) => { const p = chOf(a)?.physical; return p ? deg / Math.abs(p[1] - p[0]) : 0; };
  const nudgeBy = (a: string, d: number) => () => engine.fire({ cmd: 'nudge_attribute', attribute: a, delta: d });
  function quickKeys(a: string): QK[] {
    if (layer === 'absolute') {
      const ch = chOf(a);
      const near = (x: number) => Math.abs((liveOf(a) ?? -1) - x) < 0.005;
      if (a === 'Pan' || a === 'Tilt') {
        const keys: QK[] = [{ label: 'Center', run: atPct(a, 50), on: near(0.5) }];
        if (ch?.physical) keys.push({ label: '−90°', run: nudgeBy(a, -degShare(a, 90)) }, { label: '+90°', run: nudgeBy(a, degShare(a, 90)) });
        // Flip: the same beam direction from the other side (Pan ±180°,
        // Tilt mirrored), as MA3's position flip.
        if (a === 'Pan' && ch?.physical && shownAttrs.includes('Tilt')) keys.push({ label: 'Flip', run: () => {
          const pan = liveOf('Pan') ?? 0.5, tilt = liveOf('Tilt') ?? 0.5, d = degShare('Pan', 180);
          engine.fire({ cmd: 'nudge_attribute', attribute: 'Pan', delta: pan + d <= 1 ? d : -d });
          engine.fire({ cmd: 'nudge_attribute', attribute: 'Tilt', delta: 1 - 2 * tilt });
        } });
        return keys;
      }
      if (ch?.ranges?.length) {
        const rs = ch.ranges, v = liveOf(a) ?? 0;
        const i = Math.max(0, rs.findIndex((r) => v >= r.from - 1e-6 && v <= r.to + 1e-6));
        const go = (j: number) => () => { const r = rs[(j + rs.length) % rs.length]; engine.fire({ cmd: 'set_attribute', attribute: a, value: (r.from + r.to) / 2 }); };
        const open = rs.findIndex((r) => /open|white|off|no /i.test(r.name));
        return [{ label: open >= 0 ? rs[open].name : rs[0].name, run: go(open >= 0 ? open : 0), on: i === (open >= 0 ? open : 0), wide: true }, { label: '‹', title: `Previous: ${rs[(i - 1 + rs.length) % rs.length].name}`, run: go(i - 1) }, { label: '›', title: `Next: ${rs[(i + 1) % rs.length].name}`, run: go(i + 1) }];
      }
      if (/^(Zoom|Focus|Iris|Frost)/i.test(a)) return [{ label: 'Min', run: atPct(a, 0), on: near(0) }, { label: 'Mid', run: atPct(a, 50), on: near(0.5) }, { label: 'Max', run: atPct(a, 100), on: near(1) }];
      return [{ label: '0', run: atPct(a, 0), on: near(0) }, { label: '50', run: atPct(a, 50), on: near(0.5) }, { label: '100', run: atPct(a, 100), on: near(1) }];
    }
    switch (layer) {
      case 'relative': return [{ label: '0', run: setL(a, 'relative', 0) }, { label: '−10', run: () => engine.fire({ cmd: 'nudge_layer', layer, attribute: a, delta: -0.1 }) }, { label: '+10', run: () => engine.fire({ cmd: 'nudge_layer', layer, attribute: a, delta: 0.1 }) }];
      case 'speed': return [{ label: '/4', run: scaleL(a, 'speed', 0.25) }, { label: '/2', run: scaleL(a, 'speed', 0.5) }, { label: '×2', run: scaleL(a, 'speed', 2) }, { label: '×4', run: scaleL(a, 'speed', 4) }];
      case 'phase': return [{ label: '0', run: phaseOp({ spread: { from: 0, to: 0 } }) }, { label: '0–360', run: phaseOp('even') }, { label: '360–0', run: () => engine.fire({ cmd: 'phaser_phase', op: { spread: { from: 360, to: wrapEnd(360, -1) } } }) }, { label: 'Reset', run: phaseOp('reset') }];
      case 'measure': return [{ label: '/2', run: scaleL(a, 'measure', 0.5) }, { label: '×2', run: scaleL(a, 'measure', 2) }, { label: '1', run: setL(a, 'measure', 1) }, { label: '4', run: setL(a, 'measure', 4) }];
      case 'accel': case 'decel': case 'transition': return [{ label: '0', run: setL(a, layer, 0) }, { label: '50', run: setL(a, layer, 0.5) }, { label: '100', run: setL(a, layer, 1) }];
      case 'width': return [{ label: '25', run: setL(a, 'width', 0.25) }, { label: '50', run: setL(a, 'width', 0.5) }, { label: '100', run: setL(a, 'width', 1) }];
      default: return [];
    }
  }
  const timeKeys = (fan: boolean): QK[] => {
    const delay = timeLayer === 'delay';
    const t = (from: number, to: number) => () => engine.fire({ cmd: 'programmer_timing', delay, from, to });
    return fan ? [{ label: '0→2', run: t(0, 2) }, { label: 'Swap', run: t(timeRange?.last ?? 0, timeRange?.first ?? 0) }, { label: 'None', run: t(timeRange?.first ?? 0, timeRange?.first ?? 0) }]
      : [{ label: '0 s', run: t(0, 0) }, { label: '1 s', run: t(1, 1) }, { label: '3 s', run: t(3, 3) }];
  };
  /** A whole-wave spread stops one place short, as MA3's 360 does: with 4
   * fixtures 0 Thru 720 ends at 540 and 360 Thru 0 at 90, so the last
   * fixture does not land on the first one's phase. */
  const wrapEnd = (span: number, dir: 1 | -1) => {
    const n = Math.max(1, selection.length);
    return dir > 0 ? span * (n - 1) / n : span / n;
  };
  const r3n = (v: number) => Math.round(v * 1000) / 1000;
  const tapEnc = (a: string) => focus.set(encFocus(a));
  const doubleEnc = (a: string, el?: Element) => { focus.set(encFocus(a)); attrCalc(a, el); };
  // Fade / Delay and GridPos tiles take focus too (turn only).
  const plainFocus = (id: string, label: string, text: () => string, t: (d: number) => void): FocusTarget =>
    ({ id, label, text, turn: t, calc: () => (ui.echo = { text: `${label}: turn it; the calculator is for Absolute values`, error: false }) });

  // Channel function list (▾ on the function strip): jump to a range.
  let pop = $state<{ kind: 'ranges'; a: string; x: number; y: number } | { kind: 'sel'; x: number; y: number } | null>(null);
  const popAt = (e: MouseEvent) => { const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); return { x: r.left, y: r.top }; };
  const pickRange = (a: string, from: number, to: number) => { engine.fire({ cmd: 'set_attribute', attribute: a, value: (from + to) / 2 }); pop = null; };

  // ---- Fade / Delay layers: individual times per fixture ----------------
  const timeLayer = $derived(layer === 'fade' || layer === 'delay' ? layer : null);
  const timeRange = $derived.by(() => {
    if (!timeLayer) return null;
    const t = prog?.timing ?? {};
    const vs = selection.map((f) => t[String(f)]?.[timeLayer] ?? 0);
    return vs.length ? { lo: Math.min(...vs), hi: Math.max(...vs), first: vs[0], last: vs[vs.length - 1] } : null;
  });
  const secs = (v: number) => `${+v.toFixed(2)} s`;
  /** Fade / Delay calculator (MA3 time calculator): one time for every
   * fixture, or x Thru y fanned over the selection (`Fade 0 Thru 2`). */
  function timeCalc(fan: boolean, at?: Element) {
    if (!timeLayer) return;
    const delay = timeLayer === 'delay', n = selection.length;
    calc.open({
      title: delay ? 'Delay' : 'Fade', layer: delay ? 'Delay' : 'Fade', context: `${n} fixture${n === 1 ? '' : 's'}`, kind: 'time',
      value: fan ? timeRange?.first ?? 0 : timeRange?.lo ?? 0, min: 0, unit: 's', thru: n > 1,
      specials: ([[0, 0], [1, 1], [2, 2], [5, 5], [0, 2], [0, 5], [2, 0]] as [number, number][]).map(([f, t]) => ({
        label: f === t ? `${f} s` : `${f} Thru ${t}`, sub: f === t ? 'every fixture' : 'fanned',
        run: () => engine.fire({ cmd: 'programmer_timing', delay, from: f, to: t }),
      })),
      anchor: at?.getBoundingClientRect(),
      apply: (x, thru) => engine.fire({ cmd: 'programmer_timing', delay, from: x, to: thru ?? x }),
    });
  }
  const SECONDS = 5; // a full encoder turn (250 px) = 5 s
  const timeNudge = (fan: boolean) => (d: number) =>
    engine.fire({ cmd: 'nudge_timing', delay: timeLayer === 'delay', delta: d * SECONDS * res, fan });

  // ---- GridPos layer: the selection grid cell, turned in whole cells ----
  const grid = $derived(snap?.selection?.grid ?? []);
  const gridOf = (f: FixtureId) => grid.find((g) => g[0] === f);
  let gridTurn = { x: 0, y: 0 };
  const gridNudge = (axis: 'x' | 'y') => (d: number) => {
    gridTurn[axis] += d;
    if (Math.abs(gridTurn[axis]) < 0.04) return;
    const step = Math.sign(gridTurn[axis]); gridTurn[axis] = 0;
    const act = new Set(activeSel.map(String));
    const cells = grid.map(([f, x, y]) => ({ fixture: f, x: act.has(String(f)) && axis === 'x' ? Math.max(0, x + step) : x, y: act.has(String(f)) && axis === 'y' ? Math.max(0, y + step) : y }));
    engine.fire({ cmd: 'set_grid', cells });
  };

  // ---- settings ----------------------------------------------------------
  const syncOn = $derived(!prog?.sync_off);
  const singleStep = $derived(!!prog?.single_step);
  const align = $derived(prog?.matricks?.align ?? 'off');
  const cycleAlign = () => {
    const i = ALIGNS.findIndex((x) => x.id === align);
    engine.fire({ cmd: 'set_matricks', matricks: { ...NO_MATRICKS, ...(prog?.matricks ?? {}), align: ALIGNS[(i + 1) % ALIGNS.length].id } });
  };
  const alignSym = $derived(ALIGNS.find((x) => x.id === align)?.sym ?? 'Off');
  const gm = $derived(snap?.state.grand_master ?? 1);
  // ---- MA3 2D Bar: the phaser editor's 2D tools on the encoders. They act
  // on the picked steps of the phaser the editor shows (its step bar).
  type TwoD = { id: string; name: string; fn: string; text: string; nudge: (d: number) => void };
  const twoD = $derived(layer === 'twod');
  const pctOf = (v: number) => `${v > 0 && pe.relative ? '+' : ''}${Math.round(v * 100)}`;
  const twoDEncs = $derived.by<TwoD[]>(() => {
    if (!pe.phaser || !pe.panTilt) return [];
    const k = pe.pickedSteps, fine = ui.resolution === 'fine' ? 0.1 : 1, span = pe.relative ? pe.range : 1;
    const avg = (a: string) => { const v = pe.valuesOf(a); return k.length ? k.reduce((s, i) => s + v[i], 0) / k.length : 0; };
    const after = () => pe.flush();
    const on = (fn: () => void) => { fn(); after(); };
    return [
      { id: 'mx', name: 'MoveX', fn: '2D · Pan of the picked steps', text: pctOf(avg('Pan')), nudge: (d) => on(() => pe.moveBy(d * span * fine, 0)) },
      { id: 'my', name: 'MoveY', fn: '2D · Tilt of the picked steps', text: pctOf(avg('Tilt')), nudge: (d) => on(() => pe.moveBy(0, d * span * fine)) },
      { id: 'size', name: 'Size', fn: '2D · scale from their middle', text: pe.spanText, nudge: (d) => on(() => pe.scaleBy(Math.exp(d * fine))) },
      { id: 'rot', name: 'Rotate', fn: '2D · turn around their middle', text: '↻', nudge: (d) => on(() => pe.turnBy(-d * 360 * fine)) },
      { id: 'step', name: 'Select Step', fn: '2D · one step at a time', text: pe.selStep === null ? `All / ${pe.phaser!.steps.length}` : `${pe.pickedSteps.map((i) => i + 1).join('+')} / ${pe.phaser!.steps.length}`, nudge: stepTurn },
      { id: 'hdl', name: 'Handle', fn: '2D · Accel + Decel together', text: `${Math.round(pe.ease('accel') * 100)} %`, nudge: (d) => on(() => pe.handleBy(d * 3 * fine)) },
      { id: 'asp', name: 'Aspect', fn: '2D · wider / taller', text: pe.spanText, nudge: (d) => on(() => pe.aspectBy(Math.exp(d * fine))) },
    ];
  });
  // Select Step: one notch per 1/12 turn.
  const stepNotch = stepper(1 / 12);
  function stepTurn(d: number) { const n = stepNotch(d); if (n) pe.stepBy(n); }
  const twoDPages = $derived(Math.max(1, Math.ceil(twoDEncs.length / PER_PAGE)));
  const twoDPage = $derived(encPage % twoDPages);
  const twoDShown = $derived(twoDEncs.slice(twoDPage * PER_PAGE, (twoDPage + 1) * PER_PAGE));

  const pickLayer = (l: Layer) => { ui.encoderLayer = l; lastLayer[layerGroupOf(l).id] = l; menu = null; };
  // MA3 layer toolbar: the picked group's layers follow the group buttons;
  // each group comes back to the layer it was on.
  const lgroup = $derived(layerGroupOf(layer));
  const lastLayer: Record<LayerGroup['id'], Layer> = { values: 'absolute', overall: 'speed', steps: 'accel', twod: 'twod' };
  const pickLayerGroup = (g: LayerGroup) => { if (g !== lgroup) ui.encoderLayer = lastLayer[g.id]; };
  const openPhaser = () => { screens.popup = { kind: 'phaser' }; menu = null; };
  const openMatricks = () => { screens.popup = { kind: 'matricks' }; menu = null; };
  // Color picker pop-up: only while the Color feature group is chosen.
  const openPicker = () => { screens.popup = { kind: 'color' }; menu = null; };
  const isColor = $derived(ui.featureGroup.name === 'Color');
  const stomp = () => { menu = null; void ui.run('Stomp'); };
  const selSteps = $derived(snap?.selection?.steps ?? selection.length);
  const selText = $derived(prog?.step == null ? `All ${selection.length}` : `${prog.step + 1} of ${selSteps}`);

  // This bar is the one controller encoders turn (not a window while the screen has its own bar).
  const turnedHere = $derived(!(inWindow && screens.screen.bars.encoderBar));
  const turned = (i: number) => turnedHere && controller.turned === i + 1;
  // Controller encoders turn what is on the bar, left to right (lib/controller).
  // The screen's bar wins over an Encoder bar window.
  $effect(() => {
    const fns = timeLayer
      ? [timeNudge(false), timeNudge(true)]
      : layer === 'gridpos' ? [gridNudge('x'), gridNudge('y')]
      : twoD ? twoDShown.map((t) => t.nudge)
        : shownAttrs.map((a) => nudge(a));
    if (inWindow && screens.screen.bars.encoderBar) return;
    controller.encoders = fns;
    return () => { if (controller.encoders === fns) controller.encoders = []; };
  });
  const layerStyle = (l: Layer) => {
    const k = layerInfo(l).kind;
    return `border-bottom:3px solid ${LAYER_COLOR[k]};${l === layer ? '' : `color:${k === 'value' ? 'inherit' : LAYER_COLOR[k]};background:${LAYER_TINT[k] ?? 'var(--tile)'}`}`;
  };
</script>

{#snippet fgButtons()}
  {#each FEATURE_GROUPS as g}
    {@const any = [...selAttrs].some((a) => groupOf(a) === g)}
    {@const ks = groupKinds(g)}
    <button type="button" class="tile c fg {ui.featureGroup === g ? 'sel' : ''} {any || !selection.length ? '' : 'emp'}"
      title={ks.length ? `Programmer: ${ks.map((k) => MARK_LABEL[k]).join(', ')}` : undefined} onclick={() => { pickGroup(g); menu = null; }}>{g.name}{#if ks.length}<span class="mk">{#each ks as k (k)}<i style="background:{MARK_COLOR[k]}"></i>{/each}</span>{/if}</button>
  {/each}
{/snippet}
{#snippet groupButtons()}
  {#each LAYER_GROUPS as g (g.id)}
    {@const ks = sortKinds(new Set(g.layers.map(layerMark).filter((k): k is MarkKind => !!k)))}
    <button type="button" class="lay grp" class:on={g === lgroup} style="border-top:3px solid {LAYER_COLOR[g.kind]}" title={g.label} onclick={() => pickLayerGroup(g)}>{W >= 1500 ? g.label : g.short}{#each ks as k, i (k)}<i class="ld" style="background:{MARK_COLOR[k]};right:{3 + (ks.length - 1 - i) * 8}px"></i>{/each}</button>
  {/each}
{/snippet}
{#snippet layerButtons(list: Layer[] = lgroup.layers)}
  {#each LAYERS.filter((l) => list.includes(l.id)) as l (l.id)}
    <button type="button" class="lay" class:on={l.id === layer} style={layerStyle(l.id)} title={l.label} onclick={() => pickLayer(l.id)}>{size === 'L' && W < 1500 ? l.short : l.label}{#if layerMark(l.id)}<i class="ld" style="background:{MARK_COLOR[layerMark(l.id)!]}"></i>{/if}</button>
  {/each}
{/snippet}
{#snippet stepBlock(withAll: boolean)}
  <div class="steps">
    <button type="button" class="step" aria-label="Previous step" disabled={sb.cur === 0 && !sb.all} onclick={() => moveStep('prev')}>‹</button>
    <button type="button" class="step m cur" class:held={ui.stepHeld} class:ghost={sb.ghost} title="Tap: hold Step (presets fill one step each). Hold: step menu" use:swipeTile={() => stepTarget} onclick={toggleStepHeld}>{sb.text}</button>
    <button type="button" class="step" aria-label="Next step" onclick={() => moveStep('next')}>›</button>
    {#if withAll}<button type="button" class="step" class:on={sb.all} onclick={() => moveStep('all')}>All</button>{/if}
  </div>
{/snippet}
{#snippet settings(vertical: boolean)}
  <button type="button" class="set sync" class:on={syncOn} class:tall={vertical} title="MA3 Sync: programmer phasers share one clock" onclick={() => engine.fire({ cmd: 'programmer_sync', on: !syncOn })}>Sync</button>
  <button type="button" class="set sync" class:on={singleStep} title="MA3 Single Step: programmer phasers stand still on the step the step bar shows" onclick={() => engine.fire({ cmd: 'programmer_single_step', on: !singleStep })}>Single Step</button>
  {#if vertical}
    <!-- Board F (Moriz): Readout and RES share a row, Align below. -->
    <div class="pair">
      <button type="button" class="set" title="MA3 Readout: percent, natural units, DMX" onclick={cycleReadout}><span class="n">READOUT</span>{READOUTS[ui.readout]}</button>
      <button type="button" class="set" class:on={ui.resolution === 'fine'} title="Resolution: Coarse / Fine" onclick={toggleRes}><span class="n">RES</span>{ui.resolution === 'fine' ? 'Fine' : 'Coarse'}</button>
    </div>
    <button type="button" class="set" title="MA3 Align across the selection" onclick={cycleAlign}><span class="n">ALIGN</span>{alignSym}</button>
  {:else}
    <button type="button" class="set" title="MA3 Readout: percent, natural units, DMX" onclick={cycleReadout}><span class="n">READOUT</span>{READOUTS[ui.readout]}</button>
    <button type="button" class="set" class:on={ui.resolution === 'fine'} title="Resolution: Coarse / Fine" onclick={toggleRes}><span class="n">RES</span>{ui.resolution === 'fine' ? 'Fine' : 'Coarse'}</button>
    <button type="button" class="set" title="MA3 Align across the selection" onclick={cycleAlign}><span class="n">ALIGN</span>{alignSym}</button>
  {/if}
  {#if !vertical}<button type="button" class="set" onclick={() => (ui.linkValues = ui.linkValues === 'single' ? 'feature' : 'single')}><span class="n">LINK VALUES</span>{ui.linkValues === 'single' ? 'Single' : 'Feature'}</button>{/if}
{/snippet}
{#snippet tools()}
  <button type="button" class="set c" onclick={stomp} title="MA3 Stomp: phasers on the selection stop and hold the value under them">Stomp</button>
  <button type="button" class="set c" onclick={(e) => { pop = { kind: 'sel', ...popAt(e) }; menu = null; }}><span class="n">SELECTION</span>{selText}</button>
  <button type="button" class="set c" onclick={openPhaser}>Phaser</button>
  <button type="button" class="set c" onclick={openMatricks}>MAtricks</button>
{/snippet}
{#snippet pickerKey()}
  <!-- Color picker key: in the top-right corner of the Color encoder page, over the tiles' name strip, so it takes no space. -->
  {#if isColor}<button type="button" class="pkr" onclick={openPicker} title="Color picker for the selection"><i></i>Picker</button>{/if}
{/snippet}
{#snippet encoderRow()}
  {#if timeLayer}
    {#if !selection.length}
      <div class="hint dim">Select fixtures to give them their own {timeLayer}.</div>
    {:else}
      {@const r = timeRange}
      {@const name = timeLayer === 'fade' ? 'Fade' : 'Delay'}
       <Encoder focused={focus.is(`time:${timeLayer}`)} onTap={() => focus.set({ ...plainFocus(`time:${timeLayer}`, name, () => secs(timeRange?.lo ?? 0), timeNudge(false)), calc: () => timeCalc(false) })} onDouble={(el) => timeCalc(false, el)} name={name} fn="{name} · every fixture" value={Math.min(1, (r?.hi ?? 0) / 10)} text={r && r.lo !== r.hi ? `${secs(r.lo)}–${secs(r.hi)}` : secs(r?.lo ?? 0)} active color={lcolor} onNudge={timeNudge(false)} turned={turned(0)} fine={ui.resolution === 'fine'} keys={timeKeys(false)} {keyMode} />
      <Encoder focused={focus.is(`fan:${timeLayer}`)} onTap={() => focus.set({ ...plainFocus(`fan:${timeLayer}`, `${name} fan`, () => `${secs(timeRange?.first ?? 0)} → ${secs(timeRange?.last ?? 0)}`, timeNudge(true)), calc: () => timeCalc(true) })} onDouble={(el) => timeCalc(true, el)} name="{name} fan" fn="{name} · fan by MAtricks" value={Math.min(1, Math.abs((r?.last ?? 0) - (r?.first ?? 0)) / 10)} text="{secs(r?.first ?? 0)} → {secs(r?.last ?? 0)}" active color={lcolor} onNudge={timeNudge(true)} turned={turned(1)} fine={ui.resolution === 'fine'} keys={timeKeys(true)} {keyMode} />
      <div class="hint dim tl">
        <button type="button" class="chip" onclick={() => engine.fire({ cmd: 'clear_timing', delay: timeLayer === 'delay' })}>Reset</button>
        Individual {timeLayer} per fixture: phasers ripple in by it, Store writes it into the cue.
      </div>
    {/if}
  {:else if twoD}
    {#if !twoDEncs.length}
      <div class="hint dim">2D Bar: open a Pan / Tilt phaser in the phaser editor (Position, Phaser) to shape it here.</div>
    {:else}
      {#each twoDShown as t, i (t.id)}
        <Encoder turned={turned(i)} focused={focus.is(`2d:${t.id}`)} onTap={() => focus.set(plainFocus(`2d:${t.id}`, t.name, () => twoDEncs.find((x) => x.id === t.id)?.text ?? '', t.nudge))} name={t.name} fn={t.fn} value={undefined} text={t.text} active color={lcolor} onNudge={t.nudge} fine={ui.resolution === 'fine'} />
      {/each}
      {#each Array(Math.max(0, PER_PAGE - twoDShown.length)) as _, i (i)}<div class="encx" aria-hidden="true"></div>{/each}
    {/if}
  {:else if layer === 'gridpos'}
    {#if !selection.length}
      <div class="hint dim">Select fixtures to see their selection grid positions.</div>
    {:else}
      {@const g = gridOf(activeSel[0])}
      <Encoder focused={focus.is('grid:x')} onTap={() => focus.set(plainFocus('grid:x', 'Grid X', () => String(gridOf(activeSel[0])?.[1] ?? '–'), gridNudge('x')))} name="Grid X" fn="GridPos · column" value={undefined} text={g ? String(g[1]) : '–'} active color={lcolor} onNudge={gridNudge('x')} turned={turned(0)} />
      <Encoder focused={focus.is('grid:y')} onTap={() => focus.set(plainFocus('grid:y', 'Grid Y', () => String(gridOf(activeSel[0])?.[2] ?? '–'), gridNudge('y')))} name="Grid Y" fn="GridPos · row" value={undefined} text={g ? String(g[2]) : '–'} active color={lcolor} onNudge={gridNudge('y')} turned={turned(1)} />
      <div class="hint dim tl">Selection grid position of the {activeSel.length === selection.length ? 'selection' : 'active fixtures'}: turn to move them a cell. MAtricks counts along it.</div>
    {/if}
  {:else if !selection.length}
    <div class="hint dim">Select fixtures or a group to get encoders.</div>
  {:else if !encoders.length}
    <div class="hint dim">The selection has no {ui.featureGroup.name} attributes.</div>
  {:else}
    {#each encs as e, i (e.a)}
      <Encoder turned={turned(i)} focused={focus.is(encId(e.a))} onTap={() => tapEnc(e.a)} onDouble={(el) => doubleEnc(e.a, el)} name={e.name} value={e.value} text={e.text} format={e.format} active={e.active} inactive={e.inactive} onNudge={nudge(e.a)}
        fn={e.fn} onFn={e.ranges ? (ev) => (pop = { kind: 'ranges', a: e.a, ...popAt(ev) }) : undefined}
        fine={ui.resolution === 'fine'} keys={e.idle ? [] : quickKeys(e.a)} {keyMode} steps={e.steps} phased={e.phased} idle={e.idle} color={e.color} marks={e.kinds.map((k) => MARK_COLOR[k])} />
    {/each}
    {#each Array(Math.max(0, PER_PAGE - encs.length)) as _, i (i)}<div class="encx" aria-hidden="true"></div>{/each}
  {/if}
{/snippet}

<section class="win bar s{size}" class:inwin={inWindow} aria-label="Encoder bar" bind:clientWidth={W} bind:clientHeight={H}>
  {#if size === 'L'}
    <div class="lg">
      <div class="setcol">{@render settings(true)}</div>
      <div class="r1">
        <div class="fgs">{@render fgButtons()}</div>
        <button type="button" class="tile c tool" onclick={openPhaser}>Phaser</button>
        <button type="button" class="tile c tool" onclick={openMatricks}>MAtricks</button>
      </div>
      <div class="r2">
        {#if twoD}<button type="button" class="set c pgb" onclick={() => (encPage = (twoDPage + 1) % twoDPages)}>2D Bar {twoDPage + 1} of {twoDPages}</button>{:else}<button type="button" class="set c pgb" onclick={() => (encPage = (page + 1) % pages)}>{ui.featureGroup.name} {page + 1} of {pages}</button>{/if}
        <button type="button" class="set pgb" onclick={() => (ui.linkValues = ui.linkValues === 'single' ? 'feature' : 'single')}><span class="n">LINK VALUES</span>{ui.linkValues === 'single' ? 'Single' : 'Feature'}</button>
        <div class="grps">{@render groupButtons()}</div>
        <span class="arw" aria-hidden="true">▸</span>
        <div class="lays">{#if lgroup.id !== 'twod'}{@render layerButtons()}{:else}<span class="hint dim">MA3 2D Bar: the phaser editor's picked steps</span>{/if}</div>
        {@render stepBlock(true)}
      </div>
      <div class="r3">
        <div class="encs" style="grid-template-columns:repeat({PER_PAGE},minmax(0,1fr))">{@render encoderRow()}{@render pickerKey()}</div>
        <div class="side">
          <button type="button" class="set c" onclick={stomp} title="MA3 Stomp: phasers on the selection stop and hold the value under them">Stomp</button>
          <button type="button" class="set c" onclick={(e) => (pop = { kind: 'sel', ...popAt(e) })}><span class="n">SELECTION</span>{selText}</button>
        </div>
      </div>
      <div class="gm">
        <div class="set c gmh">Grand Master</div>
        <div class="gmf"><Fader value={gm} label="Grand Master" onChange={(v) => engine.fire({ cmd: 'grand_master', value: v })} /></div>
      </div>
    </div>
  {:else}
    <div class="top">
      {#if size === 'M'}<button type="button" class="tile c ico" aria-label="Sync, Align, Readout, Link Values" class:sel={menu === 'set'} onclick={() => (menu = menu === 'set' ? null : 'set')}>⚙</button>{/if}
      <button type="button" class="tile c sel dd" aria-expanded={menu === 'fg'} onclick={() => (menu = menu === 'fg' ? null : 'fg')}>{ui.featureGroup.name}{#if pages > 1} {page + 1}/{pages}{/if} ▾{#if allKinds.length}<span class="mk">{#each allKinds as k (k)}<i style="background:{MARK_COLOR[k]}"></i>{/each}</span>{/if}</button>
      <button type="button" class="lay dd on" style="border-bottom:3px solid {lcolor}" aria-expanded={menu === 'layer'} onclick={() => (menu = menu === 'layer' ? null : 'layer')}>{layerInfo(layer).short} ▾{#each layerKinds as k (k)}<i class="ld" style="background:{MARK_COLOR[k]};right:{3 + (layerKinds.length - 1 - layerKinds.indexOf(k)) * 8}px"></i>{/each}</button>
      <span class="sp"></span>
      {@render stepBlock(size === 'M')}
      <button type="button" class="tile c ico" aria-label="More: Stomp, Selection, Phaser, MAtricks" class:sel={menu === 'more'} onclick={() => (menu = menu === 'more' ? null : 'more')}>⋯</button>
    </div>
    {#if menu === 'fg'}<div class="pick" use:scrollbar>{@render fgButtons()}{#if pages > 1}<button type="button" class="tile c" onclick={() => { encPage = (page + 1) % pages; menu = null; }}>Next page</button>{/if}</div>{/if}
    {#if menu === 'layer'}<div class="lgp">
      <div class="lrow">{@render groupButtons()}</div>
      <div class="lrow">{@render layerButtons()}</div>
    </div>{/if}
    {#if menu === 'set'}<div class="pick" use:scrollbar>{@render settings(false)}</div>{/if}
    {#if menu === 'more'}<div class="pick" use:scrollbar>{@render tools()}{#if size === 'S'}<button type="button" class="set c" class:on={sb.all} onclick={() => { moveStep('all'); menu = null; }}>All steps</button>{@render settings(false)}{/if}</div>{/if}
    <div class="encs" class:hide={!!menu} style="grid-template-columns:repeat({PER_PAGE},minmax(0,1fr))">{@render encoderRow()}{@render pickerKey()}</div>
  {/if}
</section>

{#if pop}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={() => (pop = null)}></div>
  <div class="popm" style="left:{Math.min(pop.x, innerWidth - 230)}px;bottom:{innerHeight - pop.y + 4}px" role="menu">
    {#if pop.kind === 'ranges'}
      {@const ch = chOf(pop.a)}
      {#each ch?.ranges ?? [] as r, i (i)}
        <button type="button" class="pi" onclick={() => pickRange(pop!.kind === 'ranges' ? pop!.a : '', r.from, r.to)}>{#if r.color}<span class="sw" style="background:{r.color}"></span>{/if}{r.name}<span class="m dim">{Math.round(r.from * 255)}–{Math.round(r.to * 255)}</span></button>
      {/each}
    {:else}
      <div class="ph dim">Selection · {selText}</div>
      <div class="row3">
        <button type="button" class="pi c" onclick={() => engine.fire({ cmd: 'select_prev' })}>‹ Prev</button>
        <button type="button" class="pi c" onclick={() => engine.fire({ cmd: 'select_all' })}>All</button>
        <button type="button" class="pi c" onclick={() => engine.fire({ cmd: 'select_next' })}>Next ›</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .bar { flex: none; padding: 3px; }
  .bar.sL { height: 200px; }
  .bar.sM, .bar.sS { height: 160px; flex-direction: column; gap: 3px; }
  .bar.inwin { height: 100%; border: 0; }
  .lg { flex: 1; min-height: 0; display: grid; gap: 3px; grid-template-columns: 92px minmax(0, 1fr) 72px; grid-template-rows: 34px 34px minmax(0, 1fr); }
  .setcol { grid-column: 1; grid-row: 1 / span 3; display: grid; grid-template-rows: repeat(4, minmax(0, 1fr)); row-gap: 3px; }
  .r1, .r2 { grid-column: 2; display: flex; gap: 2px; min-width: 0; }
  .r1 { grid-row: 1; } .r2 { grid-row: 2; }
  .fgs { flex: 1; min-width: 0; display: flex; gap: 2px; }
  .fgs .tile { flex: 1; min-width: 0; }
  .tool { width: 84px; flex: none; }
  .pgb { width: 110px; flex: none; }
  .grps { flex: 0 1 auto; min-width: 0; display: flex; gap: 2px; }
  .grps .grp { width: clamp(64px, 7vw, 150px); white-space: normal; line-height: 1.1; }
  .arw { flex: none; align-self: center; color: var(--dim); font-size: 12px; padding: 0 1px; }
  .lays { flex: 1; min-width: 0; display: flex; gap: 2px; }
  .lays .lay { flex: 1; min-width: 0; }
  .r3 { grid-column: 2; grid-row: 3; display: flex; gap: 2px; min-height: 0; }
  .r3 .encs { flex: 1; }
  .side { width: 140px; flex: none; display: grid; grid-template-rows: 1fr 1fr; gap: 2px; }
  .gm { grid-column: 3; grid-row: 1 / span 3; display: flex; flex-direction: column; gap: 2px; min-height: 0; }
  .gm .gmh { height: 34px; flex: none; font-size: 10px; }
  .gmf { flex: 1; min-height: 0; display: flex; }
  .gmf :global(> *) { flex: 1; }
  .encs { min-width: 0; min-height: 0; display: grid; gap: 2px; position: relative; }
  .pkr { position: absolute; top: 0; right: 0; height: 18px; z-index: 2; display: flex; align-items: center; gap: 5px; padding: 0 8px; border: 0; border-left: 1px solid #333; background: #262626; color: #e8e8e8; font: inherit; font-size: 11px; font-weight: 600; cursor: pointer; }
  .pkr:hover { background: #303030; }
  .pkr i { width: 9px; height: 9px; border-radius: 50%; background: conic-gradient(#f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00); }
  .bar.sM .encs, .bar.sS .encs { flex: 1; }
  .encs.hide { display: none; }
  .encx { background: #131313; border: 1px dashed #222; border-radius: 2px; }
  .set { height: 100%; min-width: 0; display: flex; flex-direction: column; justify-content: center; border: 1px solid var(--tile-line); background: #171717; color: var(--text);
    border-radius: 2px; font-size: 11px; padding: 0 6px; text-align: left; line-height: 1.2; }
  .set.c { align-items: center; text-align: center; }
  .set .n { font-size: 9px; color: var(--dim); }
  .set.sync { align-items: center; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 3px; min-height: 0; }
  .pair .set { padding: 0 4px; white-space: nowrap; overflow: hidden; }
  .pair .set .n { font-size: 8px; letter-spacing: -.2px; }
  .set.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .lay { border: 1px solid var(--tile-line); background: var(--tile); color: var(--text); border-radius: 2px; font-size: 11px; padding: 0 4px; white-space: nowrap; text-overflow: ellipsis; }
  .lay { position: relative; }
  .ld { position: absolute; top: 3px; right: 3px; width: 6px; height: 6px; border-radius: 1px; }
  .fg { position: relative; }
  .mk { position: absolute; right: 3px; bottom: 3px; display: flex; gap: 2px; }
  .mk i { width: 6px; height: 6px; border-radius: 1px; display: block; }
  .lay.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .steps { display: flex; gap: 2px; flex: none; }
  .step { height: 100%; min-width: 34px; padding: 0 8px; border: 1px solid var(--tile-line); background: var(--tile); color: var(--text); border-radius: 2px; font-size: 12px; touch-action: none; }
  .step.cur { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); min-width: 60px; }
  .step.cur.ghost { border-style: dashed; }
  .step.cur.held { background: var(--sel); color: #000; }
  .step.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .step:disabled { opacity: .4; }
  .top { height: 34px; flex: none; display: flex; gap: 2px; min-width: 0; }
  .top .dd { min-width: 0; flex: 0 1 130px; position: relative; }
  .top .ico { width: 40px; flex: none; }
  .top .sp { flex: 1; }
  .pick { flex: 1; min-height: 0; overflow: auto; display: grid; grid-template-columns: repeat(auto-fill, minmax(96px, 1fr)); grid-auto-rows: 40px; gap: 2px; }
  .pick.lp { grid-template-columns: repeat(auto-fill, minmax(84px, 1fr)); }
  .lgp { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 3px; }
  .lrow { flex: 1; max-height: 48px; min-height: 0; display: flex; gap: 2px; }
  .lrow .lay { flex: 1; min-width: 0; }
  .hint { grid-column: 1 / -1; align-self: center; padding: 0 12px; }
  .tl { grid-column: 3 / -1; font-size: 11px; display: flex; align-items: center; gap: 8px; }
  .bar.sS .tl { display: none; }
  .chip { height: var(--chip-h); min-width: 30px; padding: 0 6px; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; flex: none; }
  .scrim { position: fixed; inset: 0; z-index: 30; }
  .popm { position: fixed; z-index: 31; min-width: 220px; max-height: 50vh; overflow: auto; background: #171717; border: 1px solid #555; box-shadow: 0 8px 30px rgba(0, 0, 0, .7);
    padding: 3px; display: flex; flex-direction: column; gap: 2px; }
  .pi { height: 34px; display: flex; align-items: center; gap: 8px; padding: 0 8px; border: 1px solid #363636; background: #1f1f1f; color: #e6e6e6; border-radius: 2px; text-align: left; }
  .pi .m { margin-left: auto; font-size: 10px; }
  .pi.c { justify-content: center; flex: 1; }
  .sw { width: 12px; height: 12px; border-radius: 2px; flex: none; }
  .ph { padding: 4px 6px; font-size: 11px; }
  .row3 { display: flex; gap: 2px; }
</style>
