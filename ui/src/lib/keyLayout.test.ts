import { describe, expect, it } from 'vitest';
import { keyRows, rowUnits, keyLayers } from './keyLayout';

describe('screen keyboard layout', () => {
  it('gives every row the same width, so every key is the same size', () => {
    for (const size of ['full', 'compact'] as const) {
      for (const layer of keyLayers) {
        const widths = keyRows(size, layer).map(rowUnits);
        expect(new Set(widths).size, `${size} ${layer}: ${widths}`).toBe(1);
        expect(widths[0]).toBe(size === 'full' ? 15 : 10);
      }
    }
  });
  it('types lower case letters and has OK, Space and the size key', () => {
    const full = keyRows('full', 'abc').flat();
    expect(full.find((k) => k.label === 'Q')?.text).toBe('q');
    for (const act of ['enter', 'space', 'size', 'back', 'shift', 'clear']) expect(full.some((k) => k.act === act)).toBe(true);
    const compact = keyRows('compact', 'abc').flat();
    for (const act of ['enter', 'space', 'size', 'back', 'shift', 'numbers']) expect(compact.some((k) => k.act === act)).toBe(true);
    expect(keyRows('compact', 'numbers')[0].map((k) => k.text).join('')).toBe('1234567890');
  });
});
