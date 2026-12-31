import { describe, it, expect } from 'vitest';
import { rows, LAST, nameOf, fits } from './keyboardMap';

describe('keyboard picture', () => {
  it('rows fill the same width and no name comes twice', () => {
    for (const l of ['us', 'de'] as const) {
      const r = rows(l);
      for (const row of r.slice(1)) expect(row.reduce((n, c) => n + c.w, 0)).toBe(15);
      const names = [...r.flat(), ...LAST].filter((c) => !c.fixed && !c.code.startsWith('Shift')).map((c) => nameOf(c.code, l));
      expect(new Set(names).size).toBe(names.length);
    }
  });
  it('a press that only the other keyboard has switches the picture', () => {
    expect(fits('us', 'KeyY', 'z')).toBe('de');
    expect(fits('de', 'KeyY', 'y')).toBe('us');
    expect(fits('de', 'KeyA', 'a')).toBe('de');
    expect(fits('us', 'KeyQ', 'a')).toBe('us');
  });
});
