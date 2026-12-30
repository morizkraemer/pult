// The MAtricks a preset plays with: fade and delay fanned over the fixtures it
// is called on, and where a phaser puts them (engine: Preset.matricks).
import { isOff } from './matricks';
import { matricksText } from './recipe';
import { toMatricks, type Matricks, type Preset } from './types';

/** As set in the preset, also when it changes nothing yet; a phaser preset stored without a fade or delay keeps them with its spread. */
export function setMatricks(p: Preset | undefined): Matricks | undefined {
  const own = p?.matricks ?? p?.spread?.matricks;
  if (!own) return undefined;
  const m = toMatricks(own);
  // The engine keeps f32: 0.8 comes back as 0.800000011920929.
  for (const a of [m.x, m.y, m.z]) for (const k of ['fade', 'delay', 'speed', 'phase'] as const) { const v = a[k]; if (v) a[k] = [+v[0].toFixed(2), +v[1].toFixed(2)]; }
  return m;
}
/** The preset's MAtricks when they do something. */
export function presetMatricks(p: Preset | undefined): Matricks | undefined {
  const m = setMatricks(p);
  return m && !isOff(m) ? m : undefined;
}
export function presetMatricksText(p: Preset | undefined): string {
  const m = presetMatricks(p);
  if (!m) return '';
  const t = matricksText({ ...m, fade: m.x.fade, delay: m.x.delay });
  const r = (n: string, v: [number, number] | null | undefined) => (v ? `${n} ${v[0]} → ${v[1]}` : '');
  return [t, r('Speed', m.x.speed), r('Phase', m.x.phase)].filter(Boolean).join(' · ');
}

const places = (m: Matricks | undefined) => m && JSON.stringify(m, (k, v) => (k === 'fade' || k === 'delay' || k === 'speed' ? undefined : v));
/** New MAtricks for a preset. The places a phaser was stored with stay while only its times change. */
export function withMatricks(p: Preset, m: Matricks | null): Partial<Preset> {
  const stay = m && p.spread && places(m) === places(setMatricks(p));
  return stay ? { matricks: m } : { matricks: m, spread: null };
}
