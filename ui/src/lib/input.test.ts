import { describe, expect, it } from 'vitest';
import { axisValue, controlLabel, gamepadChanges } from './input';

describe('controller input', () => {
  it('labels controls', () => {
    expect(controlLabel({ type: 'cc', channel: 1, number: 4 })).toBe('CC 4 · ch 1');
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
