// New steps for a phaser: a shape from the Shapes pool put on some of its
// attributes, and rotating a Pan / Tilt path. Rotated paths are sampled and
// each step gets per-attribute Accel / Decel so the Hermite fades follow the
// true curve (the same trick that makes the engine's circle round).

import type { Phaser, PhaserStep, Shape, ShapeStep } from './types';
import { linkShape } from './shapes';
import { cycleBeats, layerOf, layerValue, timeline } from './phaser';

type Fn = (t: number) => number;
const TAU = Math.PI * 2;
const clampE = (v: number) => Math.max(-1, Math.min(2, v));

/**
 * `n` steps sampling each attribute's function f(t) (t = 0..1 over the
 * cycle), eased per attribute: a step leaves with the slope f'(t) and
 * arrives with it too, as a cubic Hermite (pult-core phaser::fade).
 */
export function smoothSteps(fns: Record<string, Fn>, n: number): PhaserStep[] {
  const d = 1 / n, h = 1e-4;
  const deriv = (f: Fn, t: number) => (f(t + h) - f(t - h)) / (2 * h);
  return Array.from({ length: n }, (_, k) => {
    const t = k * d, values: Record<string, number> = {}, ease: Record<string, [number, number]> = {};
    for (const [a, f] of Object.entries(fns)) {
      const v = f(t), next = f(t + d) - v, prev = v - f(t - d), s = deriv(f, t) * d;
      values[a] = round(v);
      ease[a] = [Math.abs(next) < 1e-6 ? -1 : clampE(s / next - 1), Math.abs(prev) < 1e-6 ? -1 : clampE(s / prev - 1)];
    }
    return { values, accel: -1, decel: -1, ease };
  });
}
const round = (v: number) => Math.round(v * 10000) / 10000;

/** `n` random values that use the whole -1..1, so rolling again never shrinks the movement. */
function roll(n: number): number[] {
  const v = Array.from({ length: n }, () => Math.random()), lo = Math.min(...v), hi = Math.max(...v);
  return v.map((x) => (hi > lo ? ((x - lo) / (hi - lo)) * 2 - 1 : 0));
}

/** What the steps of `attrs` in one layer swing around, and how far. */
function swingOf(p: Phaser, attrs: string[], rel: boolean) {
  const mid: Record<string, number> = {};
  let swing = 0;
  for (const a of attrs) {
    const vals = p.steps.map((s) => layerOf(p, s, a, rel)).filter((v): v is number => v !== undefined);
    const lo = vals.length ? Math.min(...vals) : rel ? 0 : 0.5, hi = vals.length ? Math.max(...vals) : rel ? 0 : 0.5;
    mid[a] = rel ? 0 : (lo + hi) / 2;
    swing = Math.max(swing, (hi - lo) / 2);
  }
  return { mid, swing: swing > 0.005 ? swing : rel ? 0.1 : 0.25 };
}

/**
 * Puts a shape's steps on `attrs` of `p` (relative layer or absolute) and
 * links it. The cycle keeps its length in beats and attributes the shape is
 * not for keep their curve. A shape with its own movement (Circle) and
 * Random take the size and middle the attributes had; a curve goes between
 * the lowest and highest value.
 */
export function putShape(p: Phaser, sh: Shape, attrs: string[], rel: boolean) {
  const beats = cycleBeats(p) || p.steps.length || 1;
  if (sh.steps.some((s) => s.values)) {
    // Both layers are the shape's own (Sine -50: the low step under 0).
    if (p.mode === 'relative') toLayered(p);
    mergeSteps(p, sh.steps.map((s) => step(s, s.values ?? {})), attrs, false);
    mergeSteps(p, sh.steps.map((s) => step(s, s.relative ?? {})), attrs, true);
  } else {
    if (!rel && p.mode === 'relative') toLayered(p);
    const { mid, swing } = swingOf(p, attrs, rel);
    const size = Math.max(...sh.steps.flatMap((s) => Object.values(s.relative ?? {}).map(Math.abs)), 0) || 1;
    const rolled = sh.random ? Object.fromEntries(attrs.map((a) => [a, roll(sh.steps.length)])) : null;
    mergeSteps(p, sh.steps.map((s, i) => step(s, Object.fromEntries(attrs.map((a) => {
      const v = rolled ? rolled[a][i] : s.relative ? (s.relative[a] ?? 0) / size : i % 2 ? 1 : -1;
      return [a, round(mid[a] + v * swing)];
    })))), attrs, rel);
  }
  // The shape's steps share out the cycle, which stays as long as it was.
  p.measure = beats;
  linkShape(p, sh, attrs);
}
/** Takes `attrs` out of every step, so another phaser can move them. */
export function dropAttributes(p: Phaser, attrs: string[]) {
  for (const s of p.steps) for (const m of [s.values, s.relative, s.ease, s.free, s.free_rel, s.widths]) for (const a of attrs) if (m) delete m[a];
  for (const s of p.steps) for (const v of Object.values(s.fixtures ?? {})) for (const a of attrs) delete v[a];
}
const step = (s: ShapeStep, values: Record<string, number>): PhaserStep => ({
  values, accel: s.accel, decel: s.decel, ...(s.ease ? { ease: { ...s.ease } } : {}),
});

/** Turns a relative-mode phaser into an absolute one whose steps keep their values in the relative layer. */
export function toLayered(q: Phaser) {
  if (q.mode !== 'relative') return;
  for (const s of q.steps) { s.relative = { ...s.values, ...(s.relative ?? {}) }; s.values = {}; }
  q.mode = 'absolute';
}

/**
 * Rotates the Pan/Tilt shape of one layer by `deg` around its middle
 * (relative: around the base position). The rotated curve is sampled
 * again (more steps unless it is a quarter turn) with per-attribute eases.
 */
export function rotate(p: Phaser, deg: number, rel: boolean) {
  const r = (deg * Math.PI) / 180, c = Math.cos(r), s = Math.sin(r);
  // Size is applied when the phaser runs: the steps are read without it.
  const flat = { ...p, size: 1 };
  const pan = (t: number) => layerValue(flat, 'Pan', t, rel), tilt = (t: number) => layerValue(flat, 'Tilt', t, rel);
  if (pan(0) === undefined || tilt(0) === undefined) return;
  const N = 64;
  let cx = 0, cy = 0;
  if (!rel) { for (let k = 0; k < N; k++) { cx += pan(k / N)!; cy += tilt(k / N)!; } cx /= N; cy /= N; }
  const quarter = Math.abs(deg % 90) < 1e-6;
  const n = quarter ? p.steps.length : Math.max(16, p.steps.length * 4);
  const wrap = (t: number) => ((t % 1) + 1) % 1;
  const fns = {
    Pan: (t: number) => { const x = pan(wrap(t))! - cx, y = tilt(wrap(t))! - cy; return clampAbs(cx + x * c - y * s, rel); },
    Tilt: (t: number) => { const x = pan(wrap(t))! - cx, y = tilt(wrap(t))! - cy; return clampAbs(cy + x * s + y * c, rel); },
  };
  const starts = quarter ? timeline(p)[0] : null;
  const fresh = quarter
    ? p.steps.map((_, k) => smoothAt(fns, starts!, k))
    : smoothSteps(fns, n);
  mergeSteps(p, fresh, ['Pan', 'Tilt'], rel, starts ?? undefined);
}
const clampAbs = (v: number, rel: boolean) => (rel ? v : Math.max(0, Math.min(1, v)));

/** One step at starts[k] (uneven steps), eased like smoothSteps. */
function smoothAt(fns: Record<string, Fn>, starts: number[], k: number): PhaserStep {
  const n = starts.length, t = starts[k], tn = k + 1 < n ? starts[k + 1] : 1, tp = k > 0 ? starts[k - 1] : starts[n - 1] - 1, h = 1e-4;
  const values: Record<string, number> = {}, ease: Record<string, [number, number]> = {};
  for (const [a, f] of Object.entries(fns)) {
    const v = f(t), next = f(tn) - v, prev = v - f(tp), dv = (f(t + h) - f(t - h)) / (2 * h);
    values[a] = round(v);
    ease[a] = [Math.abs(next) < 1e-6 ? -1 : clampE((dv * (tn - t)) / next - 1), Math.abs(prev) < 1e-6 ? -1 : clampE((dv * (t - tp)) / prev - 1)];
  }
  return { values, accel: -1, decel: -1, ease };
}

/**
 * Puts `fresh` steps (values for `attrs`) into `p` in the given layer.
 * The cycle keeps its beats; other attributes are sampled from the old
 * curve where each new step starts. `starts` keeps uneven step timing.
 */
function mergeSteps(p: Phaser, fresh: PhaserStep[], attrs: string[], rel: boolean, starts?: number[]) {
  const own = rel && p.mode === 'relative';
  // The old curve, read without Size (it is applied when the phaser runs).
  const old = { ...p, size: 1 };
  const beats = cycleBeats(p) || p.steps.length || 1;
  const at = starts ?? fresh.map((_, k) => k / fresh.length);
  const others = new Set<string>();
  for (const s of p.steps) for (const k of [...Object.keys(s.values), ...Object.keys(s.relative ?? {})]) if (!attrs.includes(k)) others.add(k);
  const oldStarts = p.steps.length ? timeline(old)[0] : [];
  const oldAt = (x: number) => { let i = 0; for (let k = 0; k < oldStarts.length; k++) if (oldStarts[k] <= x + 1e-9) i = k; return i; };
  const keepAbs = rel && p.mode !== 'relative';
  const keepRel = !rel && p.mode !== 'relative';
  // A new step in the middle of an old fade: leave and arrive with the old
  // curve's slope there, so the fade keeps its form.
  const smoothOld = p.steps.every((s) => (s.transition ?? p.transition ?? 1) === 1);
  const easeOn = (a: string, k: number): [number, number] => {
    const rel = layerValue(old, a, 0, false) === undefined, h = 1e-4, n = at.length;
    const f = (t: number) => layerValue(old, a, ((t % 1) + 1) % 1, rel) ?? 0;
    const t = at[k], next = k + 1 < n ? at[k + 1] : 1 + at[0], prev = k > 0 ? at[k - 1] : at[n - 1] - 1;
    const e = (dv: number, dt: number, slope: number) => (Math.abs(dv) < 1e-6 ? -1 : round(clampE((slope * dt) / dv - 1)));
    return [e(f(next) - f(t), next - t, (f(t + h) - f(t)) / h), e(f(t) - f(prev), t - prev, (f(t) - f(t - h)) / h)];
  };
  const steps: PhaserStep[] = fresh.map((st, k) => {
    const out: PhaserStep = { values: {}, accel: st.accel, decel: st.decel, ...(st.transition !== undefined ? { transition: st.transition } : {}) };
    if (st.ease) out.ease = { ...st.ease };
    for (const [a, v] of Object.entries(st.values)) {
      if (own || !rel) out.values[a] = v;
      else (out.relative ??= {})[a] = v;
    }
    for (const a of others) {
      // Keep their Accel / Decel too, so a linear dimmer ramp stays linear
      // (the new steps would give them the form's ease).
      const j = oldAt(at[k]), exact = Math.abs(oldStarts[j] - at[k]) < 1e-6;
      const sj = p.steps[j], sd = exact ? sj : p.steps[(j + 1) % p.steps.length];
      (out.ease ??= {})[a] = smoothOld ? easeOn(a, k) : [sj.ease?.[a]?.[0] ?? sj.accel ?? -1, sd.ease?.[a]?.[1] ?? sd.decel ?? -1];
      const av = layerValue(old, a, at[k], false), rv = layerValue(old, a, at[k], true);
      if (p.mode === 'relative') { if (rv !== undefined) out.values[a] = round(rv); continue; }
      if (av !== undefined) out.values[a] = round(av);
      if (rv !== undefined) (out.relative ??= {})[a] = round(rv);
    }
    // The other layer of the edited attributes stays as it was at this point in the cycle.
    if (keepAbs || keepRel) {
      for (const a of attrs) {
        const v = layerValue(old, a, at[k], keepRel);
        if (v === undefined) continue;
        if (keepAbs) out.values[a] = round(v); else (out.relative ??= {})[a] = round(v);
      }
    }
    return out;
  });
  p.steps = steps;
  if (starts) steps.forEach((s, k) => (s.width = Math.max(0.001, ((k + 1 < starts.length ? starts[k + 1] : 1) - starts[k]) * beats)));
  else p.width = beats / steps.length;
  if (p.measure != null) p.measure = beats;
}
