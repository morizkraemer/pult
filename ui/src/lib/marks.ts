// MA3 value markers (manual: Colors > Markers; Encoder bar > Feature group
// control bar): what kind of data the programmer holds for each attribute,
// so the encoder bar can mark feature groups, layers and tiles in the
// layer colours. Red absolute, mauve relative, cyan from a preset, purple
// phaser, green individual fade, orange individual delay.
import type { FixtureId, Programmer, Show } from './types';
import { programmerAttributes } from './attributes';
import { expandUnits, parseFid } from './fixtureId';
import { attributes, movesAbsolute, presetPhaser } from './phaser';

export type MarkKind = 'abs' | 'rel' | 'preset' | 'phaser' | 'fade' | 'delay';
export const MARK_ORDER: MarkKind[] = ['abs', 'rel', 'preset', 'phaser', 'fade', 'delay'];
export const MARK_COLOR: Record<MarkKind, string> = {
  abs: '#e58b7f', rel: '#c792c4', preset: '#4fd6ea', phaser: '#b79be8', fade: '#7fb383', delay: '#e0a050',
};
export const MARK_LABEL: Record<MarkKind, string> = {
  abs: 'absolute', rel: 'relative', preset: 'from a preset', phaser: 'phaser', fade: 'own fade', delay: 'own delay',
};

/** unit → attribute → kinds of programmer data on it. */
export type Marks = Map<FixtureId, Map<string, Set<MarkKind>>>;

/** The unit is the fixture `key` or one of its cells. */
const ownedBy = (id: FixtureId, key: string) => String(id) === key || String(id).startsWith(`${key}.`);

export function programmerMarks(show: Show, prog: Programmer | undefined): Marks {
  const out: Marks = new Map();
  if (!prog) return out;
  const add = (id: FixtureId, a: string, k: MarkKind) => {
    let m = out.get(id);
    if (!m) out.set(id, (m = new Map()));
    let s = m.get(a);
    if (!s) m.set(a, (s = new Set()));
    s.add(k);
  };
  for (const line of prog.lines) {
    const c = line.content;
    if ('release' in c) continue;
    // Which units and attributes the line gives (presets: only where the
    // preset holds a value for the unit), the same rule as the red values.
    const touched = programmerAttributes(show, [line], {});
    let kinds: (a: string) => MarkKind[] = () => ['abs'];
    if ('preset' in c) {
      const p = show.presets.find((x) => x.id === c.preset);
      const ph = p ? presetPhaser(p) : null;
      const moving = new Set(ph ? attributes(ph).filter((a) => movesAbsolute(ph, a)) : []);
      kinds = (a) => (moving.has(a) ? ['preset', 'phaser'] : ['preset']);
    } else if ('phaser' in c) {
      const ph = c.phaser;
      kinds = (a) => {
        const k: MarkKind[] = [ph.mode === 'relative' ? 'rel' : 'abs'];
        if (ph.steps.some((s) => s.relative?.[a] !== undefined)) k.push('rel');
        if (ph.steps.length > 1) k.push('phaser');
        return k;
      };
    }
    for (const [id, attrs] of touched) for (const a of attrs) for (const k of kinds(a)) add(id, a, k);
    for (const [key, t] of Object.entries(line.timing ?? {})) {
      for (const [id, attrs] of touched) {
        if (!ownedBy(id, key)) continue;
        for (const a of attrs) {
          if (t.fade) add(id, a, 'fade');
          if (t.delay) add(id, a, 'delay');
        }
      }
    }
  }
  for (const [key, vals] of Object.entries(prog.values)) {
    const u = parseFid(key);
    if (u !== undefined) for (const a of Object.keys(vals)) add(u, a, 'abs');
  }
  // Programmer timing (Fade / Delay layers): per fixture, on every
  // attribute the programmer holds for it.
  for (const [key, t] of Object.entries(prog.timing ?? {})) {
    if (!t.fade && !t.delay) continue;
    for (const [id, attrs] of out) {
      if (!ownedBy(id, key)) continue;
      for (const s of attrs.values()) {
        if (t.fade) s.add('fade');
        if (t.delay) s.add('delay');
      }
    }
  }
  return out;
}

/** Kinds over some attributes, of some fixtures (every fixture when `ids` is undefined). */
export function marksOver(show: Show, marks: Marks, attrs: Iterable<string>, ids?: FixtureId[]): Set<MarkKind> {
  const out = new Set<MarkKind>();
  const want = new Set(attrs);
  if (ids === undefined) {
    for (const m of marks.values()) for (const [a, s] of m) if (want.has(a)) s.forEach((k) => out.add(k));
    return out;
  }
  for (const a of want) for (const id of expandUnits(show, ids, a)) marks.get(id)?.get(a)?.forEach((k) => out.add(k));
  return out;
}

export const sortKinds = (s: Set<MarkKind>) => MARK_ORDER.filter((k) => s.has(k));
