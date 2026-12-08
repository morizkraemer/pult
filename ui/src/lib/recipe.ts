// MA3 recipe lines (pult-core recipe.rs): a cue line's own MAtricks and
// fade / delay fans, worked out over the target's current fixtures. Must
// stay in step with CueLine::live in Rust.

import { positionsOf, units } from './matricks';
import { NO_MATRICKS, type CueLine, type FixtureId, type LineMatricks, type Matricks, type Show } from './types';

export const targetFixtures = (show: Show, l: CueLine): FixtureId[] =>
  'group' in l.target ? [...(show.groups.find((g) => g.id === (l.target as { group: number }).group)?.fixtures ?? [])] : [...l.target.fixtures];

const asMatricks = (m: LineMatricks): Matricks => ({ ...NO_MATRICKS, ...m, align: 'off', axis: 'x' });

/** Is the line a recipe (follows a group, a preset or its own MAtricks)? */
export const isRecipe = (l: CueLine) => 'group' in l.target || 'preset' in l.content || !!l.matricks;

/** MAtricks that change nothing are left off the line. */
export function isOff(m: LineMatricks | undefined): boolean {
  if (!m) return true;
  const n = (v?: number) => (v ?? 0) <= 1;
  return n(m.blocks) && n(m.groups) && n(m.wings) && n(m.interleave) && !m.shuffle && !m.fade && !m.delay;
}

const round = (v: number) => Math.round(Math.min(600, Math.max(0, v)) * 1000) / 1000;

export interface FanRow { fixture: FixtureId; pos: number; fade?: number; delay?: number }

/** Each target fixture with its fan position and the fade / delay it gets
 * from the line (own per-fixture timing first, then the fan). */
export function lineFan(show: Show, l: CueLine): FanRow[] {
  const ids = targetFixtures(show, l);
  const m = asMatricks(l.matricks ?? {});
  const pos = positionsOf(m, units(m, ids.map((_, k) => [k, 0] as [number, number])));
  const fan = (r: [number, number] | undefined, t: number) => (r ? round(r[0] + (r[1] - r[0]) * t) : undefined);
  return ids.map((f, i) => {
    const own = l.timing?.[String(f)];
    return { fixture: f, pos: pos[i], fade: own?.fade ?? fan(l.matricks?.fade, pos[i]), delay: own?.delay ?? fan(l.matricks?.delay, pos[i]) };
  });
}

/** Short text for the MAtricks column: "Wings 2 · Delay 0 → 2". */
export function matricksText(m: LineMatricks | undefined, short = false): string {
  if (!m) return '';
  const out: string[] = [];
  const w = (k: 'blocks' | 'groups' | 'wings', name: string) => { if ((m[k] ?? 0) > 1) out.push(`${name} ${m[k]}`); };
  w('blocks', 'Blocks'); w('groups', 'Groups'); w('wings', 'Wings');
  if (m.shuffle) out.push('Shuffle');
  const r = (x: [number, number]) => (x[0] === x[1] ? `${x[0]}` : `${x[0]} → ${x[1]}`);
  if (m.fade) out.push(`${short ? 'F' : 'Fade'} ${r(m.fade)}`);
  if (m.delay) out.push(`${short ? 'D' : 'Delay'} ${r(m.delay)}`);
  return out.join(' · ');
}
