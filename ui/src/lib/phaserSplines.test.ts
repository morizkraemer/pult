import { describe, expect, it } from 'vitest';
import { layerValue, place } from './phaser';
import type { Phaser } from './types';

const base = (steps: Phaser['steps']): Phaser => ({ id: 0, name: '', steps, bpm: 60, timing: 2, width: 1, transition: 1 });

describe('MA3 Free splines and Direction (mirror of phaser.rs)', () => {
  it('bends an axis that does not change: two stacked points make a circle', () => {
    const k = 0.4 / 3;
    const p = base([
      { values: { Pan: 0.5, Tilt: 0.4 }, accel: -1, decel: -1, free: { Pan: [k, -k] } },
      { values: { Pan: 0.5, Tilt: 0.6 }, accel: -1, decel: -1, free: { Pan: [-k, k] } },
    ]);
    let lo = 1, hi = 0;
    for (let i = 0; i < 200; i++) {
      const x = i / 200, dp = layerValue(p, 'Pan', x, false)! - 0.5, dt = layerValue(p, 'Tilt', x, false)! - 0.5;
      const d = Math.hypot(dp, dt);
      lo = Math.min(lo, d); hi = Math.max(hi, d);
    }
    expect(lo).toBeGreaterThan(0.085);
    expect(hi).toBeLessThan(0.115);
  });
  it('alternates 1-2-3-2-1', () => {
    const p = base([0, 0.5, 1].map((v) => ({ values: { Dimmer: v } })));
    p.transition = 0; p.direction = 'alternate';
    const seq = [0.05, 0.25, 0.45, 0.55, 0.75, 0.95].map((c) => layerValue(p, 'Dimmer', place(p, c), false));
    expect(seq).toEqual([0, 0.5, 1, 1, 0.5, 0]);
  });
  it('runs backwards', () => {
    const p = base([{ values: { Dimmer: 0 } }, { values: { Dimmer: 1 } }]);
    p.direction = 'backward';
    expect(place(p, 0.25)).toBeCloseTo(0.75);
  });
});
