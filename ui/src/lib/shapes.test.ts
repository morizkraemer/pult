import { describe, expect, it } from 'vitest';
import { applyShape, curveName, inherited, linkShape, markOwn, resetToShape, shapeFrom, unlinkShape } from './shapes';
import { parse, plan, type Context } from './commandline';
import type { Phaser, Shape } from './types';

const snap: Shape = { id: 5, name: 'Snap', steps: [{ width: 1, transition: 0, accel: 0, decel: 0 }, { width: 1, transition: 0, accel: 0, decel: 0 }] };
const pulse: Shape = { id: 9, name: 'Pulse', steps: [{ width: 0.4, transition: 0, accel: 0, decel: 0 }, { width: 1.6, transition: 0, accel: 0, decel: 0 }] };
const wave = (): Phaser => ({ id: 1, name: '', bpm: 60, timing: 2, width: 0.5, transition: 1,
  steps: [0, 1].map((v) => ({ values: { Dimmer: v }, accel: -1, decel: -1 })) });

describe('MA3 shapes (mirror of shape.rs)', () => {
  it('links, replaces hand-set curves, and own values win', () => {
    const p = wave();
    p.steps[0].ease = { Dimmer: [2, 2] };
    linkShape(p, snap);
    expect(p.shape).toBe(5);
    expect(p.steps.map((s) => s.transition)).toEqual([0, 0]);
    expect(p.steps[0].ease).toBeUndefined();
    const before = structuredClone(p);
    p.steps[1].transition = 0.5;
    markOwn(before, p);
    expect(p.steps[1].own).toEqual(['transition']);
    expect(inherited(p, 1, 'transition')).toBe(false);
    expect(inherited(p, 1, 'width')).toBe(true);
    applyShape(p, snap);
    expect(p.steps[1].transition).toBe(0.5);
    resetToShape(p, snap);
    expect(p.steps[1].transition).toBe(0);
    unlinkShape(p);
    expect(p.shape).toBeUndefined();
  });
  it('repeats over more steps; Store Shape takes the steps', () => {
    const p = wave();
    p.steps.push(structuredClone(p.steps[0]), structuredClone(p.steps[1]));
    linkShape(p, pulse);
    expect(p.steps.map((s) => s.width)).toEqual([0.4, 1.6, 0.4, 1.6]);
    expect(shapeFrom(p, 13, 'Mine').steps[1]).toEqual({ width: 1.6, transition: 0, accel: 0, decel: 0 });
  });
  it('names curve presets', () => {
    expect(curveName({ accel: -1, decel: -1, transition: 1 })).toBe('Ease in + out');
    expect(curveName({ accel: 0.3, decel: -1, transition: 1 })).toBe('Custom');
  });
});

describe('command line', () => {
  const ctx: Context = { show: { executors: [], sequences: [], presets: [], groups: [], fixtures: [], shapes: [snap] } as never, selection: [], page: 1, selectedExecutor: null, presetKind: 'all' };
  const run = (t: string) => plan(parse(t), ctx);
  it('Shape n links, Edit / Store / Label / Delete Shape', () => {
    expect(run('Shape 5')).toEqual({ commands: [], pool: { kind: 'shape', op: 'call', id: 5 } });
    expect(run('Edit Shape 5')).toEqual({ commands: [], pool: { kind: 'shape', op: 'edit', id: 5 } });
    expect(run('Store Shape 13 "Kick"')).toEqual({ commands: [], pool: { kind: 'shape', op: 'store', id: 13, name: 'Kick' } });
    expect(run('Label Shape 5 "Hard"').commands).toEqual([{ cmd: 'edit', op: 'rename', pool: 'shape', id: 5, name: 'Hard' }]);
    expect(run('Delete Shape 5').commands).toEqual([{ cmd: 'edit', op: 'delete_shape', id: 5 }]);
  });
});

describe('Circle P/T shape', () => {
  it('keeps a circle round (sine eases per attribute, not a diamond)', async () => {
    const { circle, layerValue } = await import('./phaser');
    const sh: Shape = { id: 12, name: 'Circle P/T', attributes: ['Pan', 'Tilt'], sine: true,
      steps: Array.from({ length: 4 }, () => ({ width: 1, transition: 1, accel: -1, decel: -1 })) };
    const p = circle(0, '', 0.1);
    linkShape(p, sh);
    let lo = 1, hi = 0;
    for (let k = 0; k < 400; k++) {
      const x = k / 400, dp = layerValue(p, 'Pan', x, true)!, dt = layerValue(p, 'Tilt', x, true)!;
      const d = Math.hypot(dp, dt);
      lo = Math.min(lo, d); hi = Math.max(hi, d);
    }
    expect(lo).toBeGreaterThan(0.097);
    expect(hi).toBeLessThan(0.103);
  });
});
