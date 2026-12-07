import { describe, expect, it } from 'vitest';
import { rangeAt, valueText } from './channels';
import type { ChannelDef } from './types';

const wheel: ChannelDef = {
  attribute: 'ColorWheel', offset: 0, default: 0,
  ranges: [
    { from: 0, to: 9 / 255, name: 'Open', color: '#ffffff' },
    { from: 10 / 255, to: 20 / 255, name: 'Red', color: '#ff0000' },
  ],
};
const pan: ChannelDef = { attribute: 'Pan', offset: 0, default: 0.5, physical: [-270, 270] };

describe('channels', () => {
  it('names wheel slots and shows degrees', () => {
    expect(rangeAt(wheel, 15 / 255)?.name).toBe('Red');
    expect(valueText(wheel, 0)).toBe('Open');
    expect(valueText(wheel, 0.5)).toBe('50');
    expect(valueText(pan, 0.5)).toBe('0°');
    expect(valueText(pan, 1)).toBe('270°');
    expect(valueText(undefined, 0.25)).toBe('25');
  });
});
