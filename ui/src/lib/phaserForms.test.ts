import { describe, expect, it } from 'vitest';
import { applyForm, formSteps, rotate } from './phaserForms';
import { circle, cycleBeats, layerValue, value, wave } from './phaser';

const radius = (p: ReturnType<typeof circle>, rel = true) => {
  let lo = 9, hi = 0;
  for (let k = 0; k < 400; k++) {
    const r = Math.hypot(layerValue(p, 'Pan', k / 400, rel)!, layerValue(p, 'Tilt', k / 400, rel)!);
    lo = Math.min(lo, r); hi = Math.max(hi, r);
  }
  return [lo, hi];
};

describe('phaser forms', () => {
  it('circle form is round and keeps the beats', () => {
    const p = wave(1, '', 'Pan', 0, 0);
    p.mode = 'relative';
    p.steps.forEach((s) => (s.values.Tilt = 0));
    const beats = cycleBeats(p);
    applyForm(p, 'Circle', ['Pan', 'Tilt'], true, 0.1);
    const [lo, hi] = radius(p);
    expect(lo).toBeGreaterThan(0.097); expect(hi).toBeLessThan(0.103);
    expect(cycleBeats(p)).toBeCloseTo(beats);
  });
  it('relative form on an absolute phaser goes into the relative layer', () => {
    const p = wave(1, '', 'Dimmer', 0, 1);
    p.steps.forEach((s) => { s.values.Pan = 0.5; s.values.Tilt = 0.5; });
    applyForm(p, 'Circle', ['Pan', 'Tilt'], true, 0.1);
    expect(layerValue(p, 'Pan', 0, false)).toBeCloseTo(0.5);
    expect(layerValue(p, 'Tilt', 0, true)).toBeCloseTo(0.1);
    expect(value(p, 'Dimmer', 0)).toBeCloseTo(0);
  });
  it('rotating a circle keeps it round', () => {
    for (const deg of [90, 30]) {
      const p = circle(0, '', 0.1);
      rotate(p, deg, true);
      const [lo, hi] = radius(p);
      expect(lo).toBeGreaterThan(0.096); expect(hi).toBeLessThan(0.104);
    }
  });
  it('figure 8 crosses the middle twice', () => {
    const p = circle(0, '', 0.1);
    applyForm(p, 'Figure 8', ['Pan', 'Tilt'], true, 0.1);
    expect(p.steps.length).toBe(8);
    expect(Math.abs(value(p, 'Tilt', 0.25)!)).toBeLessThan(0.01);
    expect(value(p, 'Tilt', 0.125)!).toBeCloseTo(0.05, 2);
  });
  it('sine on Pan alone is two steps on Pan only', () => {
    const st = formSteps('Sine', ['Pan'], {}, 0.1);
    expect(st.length).toBe(2);
    expect(st.every((s) => Object.keys(s.values).join() === 'Pan')).toBe(true);
    expect(st.map((s) => s.values.Pan)).toEqual([-0.1, 0.1]);
  });
  it('sine on a Pan-only phaser adds no Tilt', () => {
    const p = wave(1, '', 'Pan', -0.1, 0.1);
    p.mode = 'relative';
    applyForm(p, 'Sine', ['Pan'], true);
    expect(p.steps.length).toBe(2);
    expect(p.steps.some((s) => s.values.Tilt !== undefined || s.relative?.Tilt !== undefined)).toBe(false);
  });
  it('circle on one attribute falls back to a sine', () => {
    expect(formSteps('Circle', ['Dimmer'], { Dimmer: 0.5 }, 0.5).length).toBe(2);
  });
});
