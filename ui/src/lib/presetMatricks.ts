// A preset that keeps MAtricks and fades (MA3 recipe preset without a group).
// Mock-up, branch only: the engine keeps the MAtricks (Preset.spread.matricks)
// but does not play them on fixed values yet; `follows` lives in the UI map.
import { engine } from './engine.svelte';
import { isOff } from './matricks';
import { matricksText } from './recipe';
import { toMatricks, type Matricks, type Preset, type Show } from './types';

export function presetMatricks(p: Preset | undefined): Matricks | undefined {
  if (!p?.spread?.matricks) return undefined;
  const m = toMatricks(p.spread.matricks);
  // The engine keeps f32: 0.8 comes back as 0.800000011920929.
  for (const a of [m.x, m.y, m.z]) for (const k of ["fade", "delay", "speed", "phase"] as const) { const v = a[k]; if (v) a[k] = [+v[0].toFixed(2), +v[1].toFixed(2)]; }
  return isOff(m) ? undefined : m;
}
export function presetMatricksText(p: Preset | undefined): string {
  const m = presetMatricks(p);
  if (!m) return '';
  const t = matricksText({ ...m, fade: m.x.fade, delay: m.x.delay });
  const r = (n: string, v: [number, number] | null | undefined) => (v ? `${n} ${v[0]} → ${v[1]}` : '');
  return [t, r('Speed', m.x.speed), r('Phase', m.x.phase)].filter(Boolean).join(' · ');
}
type Follows = Record<string, number>;
const map = (show: Show | null | undefined) => ((show?.ui as Record<string, unknown> | undefined)?.presetFollows ?? {}) as Follows;
/** The preset whose values this one uses (it follows changes to it). */
export const followed = (show: Show | null | undefined, p: Preset): Preset | undefined => show?.presets.find((x) => x.id === map(show)[p.id]);
export function follow(p: Preset, id: number | null) {
  const next = { ...map(engine.show) };
  if (id === null) delete next[p.id]; else next[p.id] = id;
  engine.fire({ cmd: 'set_ui', key: 'presetFollows', value: next } as never);
}
