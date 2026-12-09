import { describe, expect, it } from 'vitest';
import { groupOf, orderAttributes } from './attributes';

describe('feature groups', () => {
  it('follows the engine for imported names', () => {
    expect(groupOf('ColorSub_C').name).toBe('Color');
    expect(groupOf('CTC').name).toBe('Color');
    expect(groupOf('Color2').name).toBe('Color');
    expect(groupOf('Color2WheelSpin').name).toBe('Color');
    expect(groupOf('Gobo2').name).toBe('Gobo');
    expect(groupOf('Quadray 1').name).toBe('Beam');
  });
  it('orders by group, then known order, then name', () => {
    expect(orderAttributes(['Quadray 1', 'CTC', 'ColorSub_C', 'Tilt', 'Pan', 'Dimmer', 'Gobo2', 'Gobo', 'Zoom']))
      .toEqual(['Dimmer', 'Pan', 'Tilt', 'Gobo', 'Gobo2', 'ColorSub_C', 'CTC', 'Quadray 1', 'Zoom']);
  });
});
