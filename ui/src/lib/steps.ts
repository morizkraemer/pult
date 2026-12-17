// MA3 programmer steps and encoder layers, as the encoder bar and the
// fixture sheet show them. The engine does the work (pult-core steps.rs);
// this reads the programmer to show where things stand.
//
// MA3: every programmer value sits in a step. A value in step 2 or later
// makes that attribute a phaser; the step bar ‹ n / m › All picks the
// step the encoders write to. Layers say what an encoder turns.

import type { CueLine, FixtureId, Phaser, Programmer, Show } from './types';
import { lineFixtures } from './attributes';
import { expandUnits, mainOf, typeOf } from './fixtureId';
import { hasAbsolute, linePhaser, lineSlot, movesAbsolute, moving, phaseRange, stepWidth, unitSteps, attributes } from './phaser';

export type Layer = 'absolute' | 'relative' | 'fade' | 'delay' | 'speed' | 'phase' | 'measure' | 'accel' | 'decel' | 'transition' | 'width' | 'gridpos' | 'twod';

/** Which part of MA3's layer toolbar a layer is in: values, timing, the
 * whole phaser (purple) or each step (cyan). */
export type LayerKind = 'value' | 'fade' | 'delay' | 'phaser' | 'step' | 'grid' | 'twod';
export const LAYERS: { id: Layer; label: string; short: string; kind: LayerKind }[] = [
  { id: 'absolute', label: 'Absolute', short: 'Abs', kind: 'value' },
  { id: 'relative', label: 'Relative', short: 'Rel', kind: 'value' },
  { id: 'fade', label: 'Fade', short: 'Fade', kind: 'fade' },
  { id: 'delay', label: 'Delay', short: 'Delay', kind: 'delay' },
  { id: 'speed', label: 'Speed', short: 'Speed', kind: 'phaser' },
  { id: 'phase', label: 'Phase', short: 'Phase', kind: 'phaser' },
  { id: 'measure', label: 'Measure', short: 'Meas', kind: 'phaser' },
  { id: 'accel', label: 'Accel', short: 'Accel', kind: 'step' },
  { id: 'decel', label: 'Decel', short: 'Decel', kind: 'step' },
  { id: 'transition', label: 'Transition', short: 'Trans', kind: 'step' },
  { id: 'width', label: 'Width', short: 'Width', kind: 'step' },
  { id: 'gridpos', label: 'GridPos', short: 'Grid', kind: 'grid' },
  // MA3 2D Bar: the phaser editor's 2D tools on the encoders (MoveX, MoveY, Size, Rotate, Select Step, Handle, Aspect).
  { id: 'twod', label: '2D Bar', short: '2D', kind: 'twod' },
];
/** Colour of each layer kind (board A2): red values, green fade, orange
 * delay, purple whole phaser, cyan per step, grey grid. */
export const LAYER_COLOR: Record<LayerKind, string> = {
  value: '#e58b7f', fade: '#7fb383', delay: '#e0a050', phaser: '#b79be8', step: '#5fc4d8', grid: '#8f8f8f', twod: '#7fa6e8',
};
export const LAYER_TINT: Partial<Record<LayerKind, string>> = { phaser: '#1a1622', step: '#122024' };
/** MA3 layer toolbar groups: Values and Timings, Phaser Overall, Phaser
 * Steps; the picked group's layers follow after an arrow. GridPos sits
 * with Values (Pult; MA3 has it in the selection grid). */
export const LAYER_GROUPS: { id: 'values' | 'overall' | 'steps' | 'twod'; label: string; short: string; kind: LayerKind; layers: Layer[] }[] = [
  { id: 'values', label: 'Values and Timings', short: 'Values', kind: 'value', layers: ['absolute', 'relative', 'fade', 'delay', 'gridpos'] },
  { id: 'overall', label: 'Phaser Overall', short: 'Overall', kind: 'phaser', layers: ['speed', 'phase', 'measure'] },
  { id: 'steps', label: 'Phaser Steps', short: 'Steps', kind: 'step', layers: ['accel', 'decel', 'transition', 'width'] },
  { id: 'twod', label: '2D Bar', short: '2D', kind: 'twod', layers: ['twod'] },
];
export type LayerGroup = (typeof LAYER_GROUPS)[number];
export const layerGroupOf = (l: Layer) => LAYER_GROUPS.find((g) => g.layers.includes(l)) ?? LAYER_GROUPS[0];
export const layerInfo = (l: Layer) => LAYERS.find((x) => x.id === l)!;
/** Layers that act on programmer phasers (the engine's nudge_layer). */
export const isPhaserLayer = (l: Layer) => ['relative', 'speed', 'phase', 'measure', 'accel', 'decel', 'transition', 'width'].includes(l);

/** Encoder travel (1 = 250 px) to engine units for each phaser layer. */
export const LAYER_SCALE: Partial<Record<Layer, number>> = {
  relative: 1, speed: 120, phase: 360, accel: 3, decel: 3, transition: 1, width: 2,
};

/** Encoder travel for one Measure step (a quarter beat, an eighth in
 * Fine): a sixteenth of a full turn, so a turn is 4 beats. */
export const MEASURE_STEP_TURN = 1 / 16;

/** The step bar: current step (0 = step 1), steps the selection's phasers
 * have, All. `ghost` = a new step past the last (MA3 "3 / 2"). */
export function stepBar(prog: Programmer | undefined, count: number | undefined) {
  const m = Math.max(1, count ?? 1);
  const cur = prog?.phaser_step ?? 0;
  const all = !!prog?.all_steps;
  return { cur, m, all, ghost: !all && cur >= m, text: all ? `All / ${m}` : `${cur + 1} / ${m}` };
}

/** Programmer lines that run a phaser (own or preset), active ones. */
function phaserLines(show: Show, prog: Programmer | undefined): { line: CueLine; p: Phaser }[] {
  const out: { line: CueLine; p: Phaser }[] = [];
  for (const line of prog?.lines ?? []) {
    const p = linePhaser(show, line);
    if (p) out.push({ line, p });
  }
  return out;
}

const holds = (show: Show, line: CueLine, unit: FixtureId) =>
  lineFixtures(show, line).some((f) => f === unit || f === mainOf(unit));

/** The programmer phaser that moves `attr` on `unit` (absolute values
 * first, as the engine picks it), with the unit's place on its line. */
export function phaserOf(show: Show, prog: Programmer | undefined, unit: FixtureId, attr: string, absolute = false) {
  // A called preset drives only what its steps move (a value in one step is
  // its fixed value); an own phaser holds every attribute in its steps (steps.rs drives).
  const preset = (line: CueLine) => 'preset' in line.content;
  const all = phaserLines(show, prog).filter(({ line, p }) => holds(show, line, unit) && (preset(line) ? moving(p) : attributes(p)).includes(attr));
  const hit = all.find(({ line, p }) => (preset(line) ? movesAbsolute(p, attr) : hasAbsolute(p, attr))) ?? (absolute ? undefined : all[0]);
  if (!hit) return null;
  const units = expandUnits(show, lineFixtures(show, hit.line), attr);
  return { ...hit, index: Math.max(0, units.indexOf(unit)), count: units.length };
}

/** A unit's values of `attr` per step, or null when no phaser gives it
 * absolute values (a static value is step 1 alone). */
export function unitStepValues(show: Show, prog: Programmer | undefined, unit: FixtureId, attr: string): (number | undefined)[] | null {
  const hit = phaserOf(show, prog, unit, attr, true);
  return hit ? unitSteps(hit.p, attr, unit, typeOf(show, unit)) : null;
}

/** Phase of a unit on its phaser line, in degrees: its own (Change Phase),
 * else its place in the spread. */
export function unitPhase(p: Phaser, line: CueLine, unit: FixtureId, index: number, count: number, attr?: string): number {
  const own = line.phase?.[String(unit)] ?? line.phase?.[String(mainOf(unit))];
  if (own !== undefined) return own;
  const [i, n] = lineSlot(p, line.spread, unit, index, count);
  const [from, to] = phaseRange(p, attr);
  const deg = from + (n === 0 ? 0 : ((to - from) * i) / n);
  return ((deg % 360) + 360) % 360;
}

/** Speed of `attr` on a phaser in BPM: its own layer, else the phaser's. */
export const attrBpm = (p: Phaser, attr: string) => p.layers?.[attr]?.bpm ?? p.bpm;

/** Steps a layer reads: the current one, or all of them with All. */
function stepsOf(p: Phaser, cur: number, all: boolean): number[] {
  return all ? p.steps.map((_, i) => i) : cur < p.steps.length ? [cur] : [];
}

const pct = (v: number) => `${Math.round(v * 100)} %`;
const range = (vs: number[], f: (v: number) => string) => {
  if (!vs.length) return '–';
  const lo = Math.min(...vs), hi = Math.max(...vs);
  return lo === hi ? f(lo) : `${f(lo)}…${f(hi)}`;
};

/** Calculator on a phaser layer (MA3: the calculator edits the layer the
 * encoder is on). `to`/`from` convert between the engine's units
 * (nudge_layer / set_layer) and what is typed. */
export const LAYER_CALC: Partial<Record<Layer, { unit: string; min: number; max: number; to: (v: number) => number; from: (t: number) => number }>> = {
  speed: { unit: 'BPM', min: 0, max: 6000, to: (v) => v, from: (t) => t },
  phase: { unit: '°', min: -3600, max: 3600, to: (v) => v, from: (t) => t },
  measure: { unit: 'beats', min: 0.125, max: 64, to: (v) => v, from: (t) => t },
  accel: { unit: '%', min: -100, max: 200, to: (v) => v * 100, from: (t) => t / 100 },
  decel: { unit: '%', min: -100, max: 200, to: (v) => v * 100, from: (t) => t / 100 },
  transition: { unit: '%', min: 0, max: 100, to: (v) => v * 100, from: (t) => t / 100 },
  width: { unit: '%', min: 0, max: 1600, to: (v) => v * 100, from: (t) => t / 100 },
  relative: { unit: '%', min: -100, max: 100, to: (v) => v * 100, from: (t) => t / 100 },
};

/** The number a layer's calculator opens with (engine units), for the
 * first unit; null when no phaser moves `attr`. */
export function layerValue(show: Show, prog: Programmer | undefined, unit: FixtureId, attr: string, layer: Layer): number | null {
  const hit = phaserOf(show, prog, unit, attr);
  if (!hit) return null;
  const { p, line } = hit;
  const s = stepsOf(p, prog?.phaser_step ?? 0, !!prog?.all_steps).map((i) => p.steps[i]);
  const st = s[0];
  switch (layer) {
    case 'speed': return attrBpm(p, attr);
    case 'phase': return Math.round(unitPhase(p, line, unit, hit.index, hit.count, attr));
    case 'measure': return p.measure ?? p.steps.reduce((t, _, i) => t + stepWidth(p, i), 0);
    case 'accel': case 'decel': { const k = layer === 'accel' ? 0 : 1; return st ? st.ease?.[attr]?.[k] ?? (k ? st.decel : st.accel) ?? 0 : 0; }
    case 'transition': return st?.transition ?? p.transition ?? 1;
    case 'width': { const i = stepsOf(p, prog?.phaser_step ?? 0, !!prog?.all_steps)[0]; return i === undefined ? 1 : p.steps[i].widths?.[attr] ?? stepWidth(p, i); }
    case 'relative': return (p.mode === 'relative' ? st?.values[attr] : st?.relative?.[attr]) ?? 0;
    default: return null;
  }
}

/** A phase spread that runs backwards (360 Thru 0: 0°, 270°, 180°, 90°):
 * first › last alone would read as a forward 0 › 90, so the readout adds
 * the second fixture. */
const nextOf = (ds: number[]) => ds.find((d) => d !== ds[0]);
const backwards = (ds: number[]) => { const n = nextOf(ds); return n !== undefined && n !== ds[ds.length - 1] && ((((n - ds[0]) % 360) + 360) % 360) > 180; };

/** What a phaser layer encoder shows for `attr` on `unit`: ring fill 0..1
 * and text. null = no phaser moves it (the encoder sits idle). */
export function layerReadout(show: Show, prog: Programmer | undefined, unit: FixtureId, attr: string, layer: Layer, units?: FixtureId[]): { value: number; text: string } | null {
  const hit = phaserOf(show, prog, unit, attr);
  if (!hit) return null;
  const { p, line } = hit;
  const cur = prog?.phaser_step ?? 0, all = !!prog?.all_steps;
  const at = stepsOf(p, cur, all);
  const steps = at.map((i) => p.steps[i]);
  switch (layer) {
    case 'speed': { const b = attrBpm(p, attr); return { value: Math.min(1, b / 240), text: `${+b.toFixed(1)} BPM` }; }
    case 'phase': {
      // Over the selection: "0° › 270°" (first to last unit), as one
      // number shows nothing while the encoder fans the phase out.
      const ds = (units?.length ? units : [unit]).flatMap((u) => {
        const h = phaserOf(show, prog, u, attr);
        return h ? [Math.round(unitPhase(h.p, h.line, u, h.index, h.count, attr))] : [];
      });
      if (!ds.length) ds.push(Math.round(unitPhase(p, line, unit, hit.index, hit.count, attr)));
      const first = ds[0], last = ds[ds.length - 1];
      // Ring = the first fixture's phase (the max over a fan filled the ring
      // for any spread, 0° › 5° looked full).
      return { value: (((first % 360) + 360) % 360) / 360, text: ds.every((d) => d === first) ? `${first}°` : backwards(ds) ? `${first}° › ${nextOf(ds)}° … ${last}°` : `${first}° › ${last}°` };
    }
    case 'measure': {
      // MA3 Measure: beats in one loop; unset, the step widths added.
      const own = p.measure ?? null;
      const beats = own ?? p.steps.reduce((t, _, i) => t + stepWidth(p, i), 0);
      const b = `${+beats.toFixed(2)} beat${beats === 1 ? '' : 's'}`;
      return { value: Math.min(1, beats / 16), text: own === null ? `${b} (widths)` : b };
    }
    case 'accel': case 'decel': {
      const k = layer === 'accel' ? 0 : 1;
      const vs = steps.map((s) => s.ease?.[attr]?.[k] ?? (k ? s.decel : s.accel) ?? -1);
      return { value: vs.length ? (vs[0] + 1) / 3 : 0, text: range(vs, pct) };
    }
    case 'transition': {
      const vs = steps.map((s) => s.transition ?? p.transition ?? 1);
      return { value: vs[0] ?? 0, text: range(vs, pct) };
    }
    case 'width': {
      const vs = at.map((i) => p.steps[i].widths?.[attr] ?? stepWidth(p, i));
      return { value: Math.min(1, (vs[0] ?? 0) / 4), text: range(vs, pct) };
    }
    case 'relative': {
      const own = p.mode === 'relative';
      const vs = steps.map((s) => (own ? s.values[attr] : s.relative?.[attr]) ?? 0);
      return { value: Math.min(1, Math.abs(vs[0] ?? 0)), text: range(vs, (v) => `${v > 0 ? '+' : ''}${Math.round(v * 100)}`) };
    }
    default: return null;
  }
}

/** The small step strip under an encoder: one entry per step, the current
 * one lit, an empty new step shown as a dashed "n ?". */
/** Most step cells a tile shows; more steps scroll with the current one. */
export const STRIP_CELLS = 4;

export type StripCell = { text: string; on: boolean; ghost: boolean; more?: boolean };

export function stepStrip(values: (number | undefined)[] | null, cur: number, m: number, all: boolean, fmt: (v: number) => string, live?: number, max = STRIP_CELLS): StripCell[] {
  const vals = values ?? [live];
  const n = Math.max(m, vals.length);
  const out: StripCell[] = [];
  for (let i = 0; i < n; i++) {
    // A static value is step 1 only; later steps hold nothing yet.
    const v = values ? vals[i] : i === 0 ? live : undefined;
    out.push({ text: `${i + 1} · ${v === undefined ? '–' : fmt(v)}`, on: all || i === cur, ghost: v === undefined && i > 0 });
  }
  if (!all && cur >= n) out.push({ text: `${cur + 1} ?`, on: true, ghost: true });
  if (out.length <= max) return out;
  // Too many to read in a tile: a window around the current step, with
  // "+k" cells for the steps left out on either side.
  const at = all ? 0 : Math.min(cur, out.length - 1);
  const room = max - 1;
  const from = Math.max(0, Math.min(at - Math.floor((room - 1) / 2), out.length - room));
  let to = from + room;
  // One "+k" cell per hidden side; with both sides hidden the window gives one up.
  if (from > 0 && to < out.length) to--;
  const win = out.slice(from, to);
  const before = from > 0 ? [{ text: `+${from}`, on: false, ghost: false, more: true }] : [];
  const after = to < out.length ? [{ text: `+${out.length - to}`, on: false, ghost: false, more: true }] : [];
  return [...before, ...win, ...after];
}

/** "0 › 100" for the fixture sheet's Steps column. */
export function stepsText(values: (number | undefined)[] | null, fmt: (v: number) => string): string {
  if (!values) return '';
  return values.map((v) => (v === undefined ? '–' : fmt(v))).join(' › ');
}
