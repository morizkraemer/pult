import { describe, expect, it } from 'vitest';
import { circle, cycleBeats, cyclePosition, layerValue, rate, setStarts, spreadSlot, stepStarts, unitPosition, unitSteps, value, wave } from './phaser';
import type { Phaser } from './types';

/** One cycle a beat (Measure 1); `width` = share of it the steps fill (as the engine tests). */
function ph(steps: number[], transition: number, width: number): Phaser {
  const p = wave(1, 't', 'Dimmer', 0, 1);
  p.steps = steps.map((v) => ({ values: { Dimmer: v } }));
  p.transition = transition;
  p.measure = 1;
  p.width = width / steps.length;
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
  it('width in beats and measure', () => {
    const p = ph([1, 0], 0, 1);
    p.steps[0].width = 0.75;
    p.steps[1].width = 0.25;
    expect(stepStarts(p)).toEqual([0, 0.75]);
    expect(value(p, 'Dimmer', 0.8)).toBeCloseTo(0);
    const q = wave(1, 'q', 'Dimmer', 0, 1);
    q.measure = null; q.width = 1; q.steps[0].width = 2;
    expect(cycleBeats(q)).toBe(3);
    expect(rate(q)).toBeCloseTo(1 / 3);
    const r = ph([1, 0], 1, 1);
    for (const s of r.steps) { s.accel = 0; s.decel = 0; }
    expect(value(r, 'Dimmer', 0.125)).toBeCloseTo(0.75);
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
  it('starts round-trip through widths', () => {
    const p = ph([1, 0, 0], 0, 1);
    setStarts(p, [0, 0.2, 0.7]);
    stepStarts(p).forEach((s, i) => expect(s).toBeCloseTo([0, 0.2, 0.7][i]));
  });
  it('the position circle keeps its radius', () => {
    const p = circle(0, '', 0.1);
    expect(p.mode).toBe('relative');
    expect(p.bpm).toBe(20);
    for (let k = 0; k < 400; k++) {
      const x = k / 400, a = value(p, 'Pan', x)!, b = value(p, 'Tilt', x)!;
      expect(Math.hypot(a, b)).toBeGreaterThan(0.097);
      expect(Math.hypot(a, b)).toBeLessThan(0.103);
    }
  });
  it('relative layer on an absolute phaser', () => {
    const p = ph([0.2, 0.2], 0, 1);
    p.steps[0].relative = { Tilt: 0.1 };
    expect(layerValue(p, 'Tilt', 0.1, true)).toBeCloseTo(0.1);
    expect(layerValue(p, 'Tilt', 0.1, false)).toBeUndefined();
  });
  it('own phase per fixture wins over the spread', () => {
    const p = ph([1, 0], 0, 1);
    expect(unitPosition(p, { phase: { '1': 180 } }, 1, 0, 4, 0, 1)).toBeCloseTo(0.5);
    expect(unitPosition(p, { phase: {} }, 2, 1, 4, 0, 1)).toBeCloseTo(0.25);
  });
});

describe('unit values by fixture type', () => {
  it('reads a step\'s per-type value for a unit of that type', () => {
    const p = { ...wave(1, 't', 'Dimmer', 0, 1), steps: [{ values: { Dimmer: 0.2 }, types: { viper: { Dimmer: 0.9 } } }, { values: { Dimmer: 0.4 } }] } as Phaser;
    expect(unitSteps(p, 'Dimmer', 1, 'viper')).toEqual([0.9, 0.4]);
    expect(unitSteps(p, 'Dimmer', 1, 'other')).toEqual([0.2, 0.4]);
  });
});
