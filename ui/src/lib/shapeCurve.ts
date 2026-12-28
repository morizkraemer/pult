// Sampling a shape as a curve (0 → 1 → 0 … over its steps), for the Shapes
// pool's mini curves and the Shape editor.
import { applyShape } from './shapes';
import { layerValue, timeline } from './phaser';
import { pathPicture, type Picture } from './presetPicture';
import type { Phaser, Shape } from './types';

/** A dimmer phaser whose steps alternate 0 / 1 with the shape's timing and curves. */
export function shapePhaser(sh: Shape): Phaser {
  const steps = sh.steps.length ? sh.steps : [{ width: 1, transition: 1, accel: -1, decel: -1 }];
  return {
    id: 0, name: '', bpm: 60, timing: 2, width: 1, transition: 1,
    steps: steps.map((s, i) => ({ values: { Dimmer: steps.length === 1 ? 1 : i % 2 ? 1 : 0 }, width: s.width, transition: s.transition, accel: s.accel, decel: s.decel })),
  };
}

/** SVG path of one cycle in a w × h box (pad px inside). */
export function shapePath(sh: Shape, w: number, h: number, pad = 2, n = 120): string {
  const p = shapePhaser(sh);
  let d = '';
  for (let k = 0; k <= n; k++) {
    const x = k / n, v = layerValue(p, 'Dimmer', Math.min(x, 0.99999), false) ?? 0;
    d += `${k ? 'L' : 'M'}${(pad + x * (w - 2 * pad)).toFixed(1)} ${(h - pad - v * (h - 2 * pad)).toFixed(1)}`;
  }
  return d;
}

/** Where each step starts (0..1) and its value (0 / 1). */
export function shapePoints(sh: Shape): { x: number; v: number }[] {
  const p = shapePhaser(sh), [s] = timeline(p);
  return p.steps.map((st, i) => ({ x: s[i], v: st.values.Dimmer }));
}

/** What a shape with its own values does: the Pan / Tilt path, or the dimmer's output (dark below 0). */
export function shapePicture(sh: Shape): Picture {
  if (sh.attributes?.includes('Dimmer')) {
    const p: Phaser = { ...shapePhaser(sh), steps: sh.steps.map((s) => ({ ...s, values: { Dimmer: (s.values?.Dimmer ?? 0) + (s.relative?.Dimmer ?? 0) } })) };
    const y = (x: number) => 100 - 100 * Math.max(0, layerValue(p, 'Dimmer', Math.min(x, 0.99999), false) ?? 0);
    return { kind: 'dimmer', level: 1, fill: `M0 100 ${Array.from({ length: 49 }, (_, k) => `L${((k * 100) / 48).toFixed(1)} ${y(k / 48).toFixed(1)}`).join('')} L100 100 Z` };
  }
  const p: Phaser = { id: 0, name: '', bpm: 60, timing: 2, mode: 'relative', width: 1, transition: 1, steps: sh.steps.map((s) => ({ ...s, values: s.relative ?? {}, relative: undefined })) };
  applyShape(p, sh);
  return pathPicture(p);
}
