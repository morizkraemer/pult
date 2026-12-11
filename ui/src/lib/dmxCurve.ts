// MA3 DMX curves, mirrored from crates/pult-core/src/dmx_curve.rs (keep in
// step): what a value becomes on DMX output. Used to draw curves and show
// the DMX a fader position sends.

import type { CurveShape, DmxCurve, Fixture, Mode } from './types';

function shapeAt(s: CurveShape, x: number): number {
  switch (s.kind) {
    case 'linear': return x;
    case 'square': return x * x;
    case 'inverse_square': return Math.sqrt(x);
    case 's_curve': return x * x * (3 - 2 * x);
    case 'points': {
      const p = s.points;
      if (!p.length) return x;
      if (x <= p[0][0]) return p[0][1];
      for (let i = 1; i < p.length; i++) {
        const [x0, y0] = p[i - 1], [x1, y1] = p[i];
        if (x <= x1) return x1 <= x0 ? y1 : y0 + ((y1 - y0) * (x - x0)) / (x1 - x0);
      }
      return p[p.length - 1][1];
    }
  }
}

const clamp = (v: number) => Math.min(1, Math.max(0, v));

/** Output 0..1 for a value 0..1. */
export function applyCurve(c: DmxCurve, v: number): number {
  const x = clamp(v);
  if (x <= 0 && c.zero_off) return 0;
  return clamp(c.min + (c.max - c.min) * clamp(shapeAt(c.shape, x)));
}

export function isMonotonic(c: DmxCurve): boolean {
  let last = applyCurve(c, 0);
  for (let i = 1; i <= 256; i++) {
    const y = applyCurve(c, i / 256);
    if (y + 1e-6 < last) return false;
    last = y;
  }
  return true;
}

/** SVG path of the curve in a w × h box (y up). */
export function curvePath(c: DmxCurve, w: number, h: number, n = 96): string {
  let d = '';
  for (let i = 0; i <= n; i++) {
    const x = i / n;
    d += `${i ? 'L' : 'M'}${(x * w).toFixed(1)},${(h - applyCurve(c, x) * h).toFixed(1)}`;
  }
  return d;
}

/** Which curve an attribute of a fixture uses and where it comes from. */
export function curveOf(f: Fixture, mode: Mode | undefined, attr: string): { id: number; from: 'fixture' | 'type' } | null {
  const own = f.dmx_curves?.[attr];
  if (own != null) return { id: own, from: 'fixture' };
  const t = mode?.dmx_curves?.[attr];
  return t != null ? { id: t, from: 'type' } : null;
}

export const SHAPES: { kind: CurveShape['kind']; label: string }[] = [
  { kind: 'linear', label: 'Linear' },
  { kind: 'square', label: 'Square' },
  { kind: 'inverse_square', label: 'Inverse square' },
  { kind: 's_curve', label: 'S-curve' },
  { kind: 'points', label: 'Custom' },
];
