import { describe, expect, it } from 'vitest';
import { cyclePosition, lengthsFromStarts, spreadSlot, stepStarts, value, wave } from './phaser';
import type { Phaser } from './types';

function ph(steps: number[], transition: number, width: number): Phaser {
  const p = wave(1, 't', 'Dimmer', 0, 1);
  p.steps = steps.map((v) => ({ values: { Dimmer: v } }));
  p.transition = transition;
  p.width = width;
  return p;
}

// Same cases as the engine's phaser tests.
describe('phaser maths', () => {
  it('two-step full transition is a smooth wave', () => {
    const p = ph([1, 0], 1, 1);
    expect(value(p, 'Dimmer', 0)).toBeCloseTo(1);
    expect(value(p, 'Dimmer', 0.25)).toBeCloseTo(0.5);
    expect(value(p, 'Dimmer', 0.5)).toBeCloseTo(0);
  });
  it('no transition is a chase, width cuts intensity', () => {
    expect(value(ph([1, 0, 0, 0], 0, 1), 'Dimmer', 0.3)).toBeCloseTo(0);
    expect(value(ph([1], 0, 0.25), 'Dimmer', 0.5)).toBeCloseTo(0);
  });
  it('narrow width is a smooth pulse, then off', () => {
    const p = ph([0, 1], 1, 0.5);
    expect(value(p, 'Dimmer', 0.125)).toBeCloseTo(0.5);
    expect(value(p, 'Dimmer', 0.25)).toBeCloseTo(1);
    expect(value(p, 'Dimmer', 0.375)).toBeCloseTo(0.5);
    expect(value(p, 'Dimmer', 0.8)).toBeCloseTo(0);
    let prev = value(p, 'Dimmer', 0)!;
    for (let k = 1; k <= 1000; k++) {
      const v = value(p, 'Dimmer', k / 1000)!;
      expect(Math.abs(v - prev)).toBeLessThan(0.02);
      prev = v;
    }
  });
  it('phase spreads over fixtures', () => {
    const p = ph([1, 0], 0, 1);
    expect(cyclePosition(p, 0, 1, 1, 4)).toBeCloseTo(0.25);
    expect(cyclePosition(p, 1.5, 2, 0, 4)).toBeCloseTo(0);
  });
  it('step lengths, overrides and curves', () => {
    const p = ph([1, 0], 0, 1);
    p.steps[0].length = 3;
    expect(stepStarts(p)).toEqual([0, 0.75]);
    expect(value(p, 'Dimmer', 0.8)).toBeCloseTo(0);
    const q = ph([1, 0], 1, 1);
    for (const s of q.steps) { s.curve_in = 'linear'; s.curve_out = 'linear'; }
    expect(value(q, 'Dimmer', 0.125)).toBeCloseTo(0.75);
    const r = ph([1, 0], 0, 1);
    r.steps[0].transition = 1;
    expect(value(r, 'Dimmer', 0.25)).toBeCloseTo(0.5);
  });
  it('size, blocks and wings', () => {
    const p = ph([1, 0], 0, 1);
    p.size = 0.5;
    expect(value(p, 'Dimmer', 0.1)).toBeCloseTo(0.5);
    p.steps = [{ values: { Pan: 0.2 } }, { values: { Pan: 0.8 } }];
    expect(value(p, 'Pan', 0.1)).toBeCloseTo(0.35);
    p.blocks = 2;
    expect([0, 1, 2, 3].map((k) => spreadSlot(p, k, 4)[0])).toEqual([0, 0, 1, 1]);
    p.blocks = 0; p.wings = 2;
    expect([0, 1, 2, 3, 4, 5].map((k) => spreadSlot(p, k, 6)[0])).toEqual([0, 1, 2, 2, 1, 0]);
  });
  it('lengths from starts round-trip', () => {
    const p = ph([1, 0, 0], 0, 1);
    p.steps.forEach((s, i) => (s.length = lengthsFromStarts([0, 0.2, 0.7])[i]));
    stepStarts(p).forEach((s, i) => expect(s).toBeCloseTo([0, 0.2, 0.7][i]));
  });
});
