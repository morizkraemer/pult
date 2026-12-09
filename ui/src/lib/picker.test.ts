import { describe, expect, it } from 'vitest';
import { PULT_BOOK, hexOf, hsbRgb, kelvinRgb, parseGels, pickerSize, rgbHsb, wheelPairs, type WheelInfo } from './picker';

describe('picker colour maths', () => {
  it('HSB and RGB round trip', () => {
    expect(hsbRgb([0, 1, 1])).toEqual([1, 0, 0]);
    expect(hexOf(hsbRgb([240, 1, 1]))).toBe('#0000ff');
    for (const h of [[30, 0.5, 0.8], [200, 1, 1], [330, 0.2, 0.5]] as const) {
      const back = rgbHsb(hsbRgb([...h]));
      back.forEach((v, i) => expect(v).toBeCloseTo(h[i], 3));
    }
  });
  it('Kelvin: warm is red-heavy, daylight near white, high K blue-heavy', () => {
    const t = kelvinRgb(3200), d = kelvinRgb(6500), b = kelvinRgb(10000);
    expect(t[0]).toBeGreaterThan(t[2]);
    expect(Math.max(...d)).toBeCloseTo(1, 2);
    expect(Math.min(...d)).toBeGreaterThan(0.85);
    expect(b[2]).toBeGreaterThan(b[0]);
  });
  it('Pult book has whites and 28 stage colours with unique keys', () => {
    expect(PULT_BOOK.filter((g) => /^P\d\d$/.test(g.key))).toHaveLength(28);
    expect(new Set(PULT_BOOK.map((g) => g.key)).size).toBe(PULT_BOOK.length);
  });
  it('sizes', () => {
    expect(pickerSize(700, 400)).toBe('L');
    expect(pickerSize(400, 250)).toBe('M');
    expect(pickerSize(250, 180)).toBe('S');
  });
});

describe('gel import', () => {
  it('reads CSV with and without a number', () => {
    const g = parseGels('number,name,hex\nL106,Primary Red,#ff0000\nDeep Blue;0000ff\n');
    expect(g).toEqual([{ key: 'L106', name: 'Primary Red', rgb: [1, 0, 0] }, { key: '', name: 'Deep Blue', rgb: [0, 0, 1] }]);
  });
  it('reads JSON lists and {gels}', () => {
    expect(parseGels('[{"name":"Amber","color":"#ffbf00","number":"R21"}]')[0]).toMatchObject({ key: 'R21', name: 'Amber' });
    expect(parseGels('{"gels":[{"name":"Green","rgb":[0,255,0]}]}')[0].rgb).toEqual([0, 1, 0]);
    expect(parseGels('{bad')).toEqual([]);
  });
});

describe('wheel pairs', () => {
  const w = (attr: string, slots: [string, [number, number, number]][]): WheelInfo =>
    ({ type: 't', typeName: 'T', attr, slots: slots.map(([name, rgb], index) => ({ name, rgb, value: index / 10, index })) } as unknown as WheelInfo);
  it('finds the product closest to the target and skips open+open', () => {
    const a = w('ColorWheel', [['Open', [1, 1, 1]], ['Yellow', [1, 1, 0]]]);
    const b = w('Color2', [['Open', [1, 1, 1]], ['Magenta', [1, 0, 1]]]);
    const p = wheelPairs(a, b, [1, 0, 0]);
    expect(p[0].a.name).toBe('Yellow');
    expect(p[0].b.name).toBe('Magenta');
    expect(p.some((x) => x.a.name === 'Open' && x.b.name === 'Open')).toBe(false);
  });
});
