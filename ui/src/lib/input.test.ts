import { describe, expect, it } from 'vitest';
import { axisValue, behaviourLabel, controlLabel, gamepadChanges, targetLabel } from './input';

describe('controller input', () => {
  it('labels controls and targets', () => {
    expect(controlLabel({ type: 'cc', channel: 1, number: 4 })).toBe('CC 4 · ch 1');
    expect(targetLabel({ kind: 'executor_fader', slot: 5 })).toBe('Executor 5 · Fader');
    expect(targetLabel({ kind: 'executor_fader', slot: 5, page: 2 })).toBe('Executor 5 · Fader · page 2');
    expect(targetLabel({ kind: 'key', key: 'Please' })).toBe('Key · Please');
  });
  it('describes behaviour', () => {
    const b = { device: 'x', control: { type: 'cc', channel: 1, number: 0 } as const, target: { kind: 'executor_fader', slot: 1 } as const };
    expect(behaviourLabel(b, false)).toBe('Absolute, pick-up');
    expect(behaviourLabel(b, true)).toBe('Absolute, motor');
  });
  it('sends only gamepad changes, sticks with a dead zone', () => {
    expect(axisValue(0.05)).toBe(0);
    expect(axisValue(0.731)).toBe(0.74);
    const first = gamepadChanges([0, 1], [0.01], undefined);
    expect(first.length).toBe(3);
    expect(gamepadChanges([0, 1], [0.05], { buttons: [0, 1], axes: [0] })).toEqual([]);
    expect(gamepadChanges([1, 1], [0.5], { buttons: [0, 1], axes: [0] })).toEqual([
      { control: { type: 'button', index: 0 }, value: 1 },
      { control: { type: 'axis', index: 0 }, value: 0.5 },
    ]);
  });
});
