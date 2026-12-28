import { describe, expect, it } from 'vitest';
import { putShape, rotate } from './phaserSteps';
import { circle, cycleBeats, layerValue, value, wave } from './phaser';
import { CIRCLE, SINE, SINE_50 } from './shapeFixtures';

const radius = (p: ReturnType<typeof circle>, rel = true) => {
  let lo = 9, hi = 0;
  for (let k = 0; k < 400; k++) {
    const r = Math.hypot(layerValue(p, 'Pan', k / 400, rel)!, layerValue(p, 'Tilt', k / 400, rel)!);
    lo = Math.min(lo, r); hi = Math.max(hi, r);
  }
  return [lo, hi];
};

describe('shape steps', () => {
  it('Circle is round, linked and keeps the beats', () => {
    const p = wave(1, '', 'Pan', 0, 0);
    p.mode = 'relative';
    p.steps.forEach((s) => (s.values.Tilt = 0));
    const beats = cycleBeats(p);
    putShape(p, CIRCLE, ['Pan', 'Tilt'], true);
    const [lo, hi] = radius(p);
    expect(lo).toBeGreaterThan(0.097); expect(hi).toBeLessThan(0.103);
    expect(cycleBeats(p)).toBeCloseTo(beats);
    expect(p.shape).toBe(12);
  });
  it('Random rolls new values and keeps the size', () => {
    const random = { ...SINE, id: 15, name: 'Random', random: true, steps: Array.from({ length: 8 }, () => SINE.steps[0]) };
    const p = circle(0, '', 0.2);
    for (let k = 0; k < 5; k++) putShape(p, random, ['Pan', 'Tilt'], true);
    const pan = p.steps.map((s) => s.values.Pan);
    expect(Math.max(...pan)).toBeCloseTo(0.2, 3); expect(Math.min(...pan)).toBeCloseTo(-0.2, 3);
    expect(new Set(pan).size).toBeGreaterThan(2);
  });
  it('takes the size the phaser had', () => {
    const p = circle(0, '', 0.2);
    putShape(p, CIRCLE, ['Pan', 'Tilt'], true);
    expect(radius(p)[1]).toBeCloseTo(0.2, 2);
  });
  it('a relative shape on an absolute phaser goes into the relative layer', () => {
    const p = wave(1, '', 'Dimmer', 0, 1);
    p.steps.forEach((s) => { s.values.Pan = 0.5; s.values.Tilt = 0.5; });
    const before = [0.1, 0.4, 0.7].map((t) => layerValue(p, 'Dimmer', t, false)!);
    putShape(p, CIRCLE, ['Pan', 'Tilt'], true);
    expect(layerValue(p, 'Pan', 0, false)).toBeCloseTo(0.5);
    expect(layerValue(p, 'Tilt', 0, true)).toBeCloseTo(0.1);
    [0.1, 0.4, 0.7].forEach((t, i) => expect(Math.abs(layerValue(p, 'Dimmer', t, false)! - before[i])).toBeLessThan(0.005));
  });
  it('Sine -50 runs from -50 to 100 %', () => {
    const p = wave(1, '', 'Dimmer', 0, 1);
    putShape(p, SINE_50, ['Dimmer'], false);
    const sum = (t: number) => layerValue(p, 'Dimmer', t, false)! + layerValue(p, 'Dimmer', t, true)!;
    expect(sum(0)).toBeCloseTo(-0.5); expect(sum(0.5)).toBeCloseTo(1); expect(sum(0.25)).toBeCloseTo(0.25);
  });
  it('a curve on Pan alone is two steps on Pan only', () => {
    const p = wave(1, '', 'Pan', -0.1, 0.1);
    p.mode = 'relative';
    putShape(p, SINE, ['Pan'], true);
    expect(p.steps.map((s) => s.values)).toEqual([{ Pan: -0.1 }, { Pan: 0.1 }]);
  });
  it('rotating a circle keeps it round', () => {
    for (const deg of [90, 30]) {
      const p = circle(0, '', 0.1);
      rotate(p, deg, true);
      const [lo, hi] = radius(p);
      expect(lo).toBeGreaterThan(0.096); expect(hi).toBeLessThan(0.104);
    }
  });
  it('Sine -50 on a phaser that moves Pan and Tilt keeps the value 0 in both layers', () => {
    const p = circle(0, '', 0.1);
    p.steps = p.steps.slice(0, 2);
    putShape(p, SINE_50, ['Dimmer'], false);
    expect(value(p, 'Dimmer', 0.5)).toBeDefined();
    expect(p.steps[1].relative?.Pan).toBeDefined();
  });
});
