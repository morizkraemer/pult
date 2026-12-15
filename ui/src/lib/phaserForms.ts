// MA3-style Forms for the phaser editor: tap a form, the edited attributes
// get new steps that draw it. Smooth forms are sampled and each step gets
// per-attribute Accel / Decel so the Hermite fades follow the true curve
// (the same trick that makes the engine's circle round).

import type { Phaser, PhaserStep } from './types';
import { cycleBeats, layerOf, layerValue, timeline } from './phaser';

export const FORMS = ['Circle', 'Sine', 'Cosine', 'Rectangle', 'Sawtooth', 'Figure 8', 'Line', 'Random'] as const;
export type Form = (typeof FORMS)[number];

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

/** Forms that draw a 2D figure: they need Pan and Tilt together. */
export const PAN_TILT_FORMS: readonly Form[] = ['Circle', 'Figure 8'];

/**
 * Steps for `form` on `attrs` around `mid` with amplitude `amp` (relative:
 * mid 0). Circle and Figure 8 draw on Pan + Tilt (one attribute alone gets
 * a sine); Rectangle on Pan + Tilt is a square. Every other form goes onto
 * each attribute alike (MA3: a generic shape lands on all the active
 * attributes), so Sine on Pan alone is a Pan-only sine.
 */
export function formSteps(form: Form, attrs: string[], mid: Record<string, number>, amp: number): PhaserStep[] {
  const two = attrs.includes('Pan') && attrs.includes('Tilt');
  const m = (x: string) => mid[x] ?? 0;
  const lin = (vals: number[], tr?: number[]) => vals.map((v, i) => ({
    values: Object.fromEntries(attrs.map((x) => [x, round(m(x) + v * amp)])), accel: 0, decel: 0,
    ...(tr ? { transition: tr[i] } : {}),
  })) as PhaserStep[];
  const sin = (t: number) => Math.sin(TAU * t);
  switch (form) {
    case 'Circle':
      if (!two) return formSteps('Sine', attrs, mid, amp);
      return smoothSteps({ Pan: (t) => m('Pan') + amp * sin(t), Tilt: (t) => m('Tilt') + amp * Math.cos(TAU * t) }, 4);
    // One attribute needs two steps: low and high, eased flat at both ends
    // (Accel/Decel -100 %), the MA3 two-step wave. Cosine starts high.
    case 'Sine':
      return lin([-1, 1]).map((s) => ({ ...s, accel: -1, decel: -1 }));
    case 'Cosine':
      return lin([1, -1]).map((s) => ({ ...s, accel: -1, decel: -1 }));
    case 'Figure 8':
      if (!two) return formSteps('Sine', attrs, mid, amp);
      return smoothSteps({ Pan: (t) => m('Pan') + amp * sin(t), Tilt: (t) => m('Tilt') + (amp / 2) * Math.sin(2 * TAU * t) }, 8);
    case 'Rectangle':
      if (two) {
        const c: [number, number][] = [[-1, 1], [1, 1], [1, -1], [-1, -1]];
        return c.map(([x, y]) => ({ values: { Pan: round(m('Pan') + x * amp), Tilt: round(m('Tilt') + y * amp) }, accel: 0, decel: 0 }));
      }
      return lin([1, -1], [0, 0]);
    case 'Sawtooth':
      // Ramp up linearly, then jump back.
      return lin([-1, 1], [1, 0]);
    case 'Line':
      return lin([-1, 1]).map((s) => ({ ...s, accel: -1, decel: -1 }));
    case 'Random': {
      const out: PhaserStep[] = [];
      for (let k = 0; k < 8; k++) {
        const values: Record<string, number> = {};
        for (const x of attrs) values[x] = round(m(x) + (Math.random() * 2 - 1) * amp);
        out.push({ values, accel: -1, decel: -1 });
      }
      return out;
    }
  }
}

/**
 * Applies a form to the edited attributes of `p` in the relative or
 * absolute layer. The cycle keeps its length in beats; attributes the form
 * does not touch keep their curve (sampled at the new steps).
 */
export function applyForm(p: Phaser, form: Form, attrs: string[], rel: boolean, amp?: number) {
  const mid: Record<string, number> = {};
  let swing = 0;
  for (const a of attrs) {
    const vals = p.steps.map((s) => layerOf(p, s, a, rel)).filter((v): v is number => v !== undefined);
    const lo = vals.length ? Math.min(...vals) : rel ? 0 : 0.5, hi = vals.length ? Math.max(...vals) : rel ? 0 : 0.5;
    mid[a] = rel ? 0 : (lo + hi) / 2;
    swing = Math.max(swing, (hi - lo) / 2);
  }
  const A = amp ?? (swing > 0.005 ? swing : rel ? 0.1 : 0.25);
  mergeSteps(p, formSteps(form, attrs, mid, A), attrs, rel);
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
      (out.ease ??= {})[a] = [sj.ease?.[a]?.[0] ?? sj.accel ?? -1, sd.ease?.[a]?.[1] ?? sd.decel ?? -1];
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
