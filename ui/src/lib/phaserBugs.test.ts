// Bugs found in the phaser bug hunt of 8 Dec (docs/BUGS.md).
import { describe, expect, it } from 'vitest';
import { rotate } from './phaserForms';
import { circle, layerValue, motionEnd, setStarts, stepStarts, wave } from './phaser';

describe('phaser bug hunt', () => {
  it('moving a step in time keeps the rest before the measure ends', () => {
    // A pulse: two quarter-beat steps in a one-beat measure, then dark.
    const p = wave(1, '', 'Dimmer', 0, 1);
    p.width = 0.25;
    expect(motionEnd(p)).toBeCloseTo(0.5);
    const st = stepStarts(p);
    st[1] = 0.3;
    setStarts(p, st);
    expect(motionEnd(p)).toBeCloseTo(0.5);
    expect(layerValue(p, 'Dimmer', 0.8, false)).toBe(0);
  });

  it('steps that fill the cycle have no rest at the very end', () => {
    const p = wave(1, '', 'Dimmer', 1, 1);
    p.steps.push({ values: { Dimmer: 1 }, accel: -1, decel: -1 });
    p.width = 1 / 3;
    expect(motionEnd(p)).toBe(1);
    expect(layerValue(p, 'Dimmer', 0.9999999, false)).toBe(1);
  });

  it('rotating does not bake Size into the steps', () => {
    const p = circle(1, '');
    p.size = 0.5;
    rotate(p, 90, true);
    const r = Math.max(...p.steps.map((s) => Math.hypot(s.values.Pan, s.values.Tilt)));
    expect(r).toBeCloseTo(0.1, 3);
  });
});
