import { expect, test } from 'vitest';
import { share } from './share';

const copy = <T>(v: T): T => JSON.parse(JSON.stringify(v));
const snap = () => ({ time: 1, dmx: { 1: [0, 0, 255] }, state: { page: 1, programmer: { step: null as number | null, selection: [1, '2.1'], lines: [{ content: { preset: 3 } }], values: { 1: { Dimmer: 0.1 } } } } });

test('nothing changed: the same object', () => {
  const a = snap();
  expect(share(a, copy(a))).toBe(a);
});

test('a turned value keeps everything else', () => {
  const a = snap(), b = copy(a);
  b.time = 2; b.state.programmer.values[1].Dimmer = 0.2;
  const want = copy(b), s = share(a, b);
  expect(s).toEqual(want);
  expect(s.state.programmer.selection).toBe(a.state.programmer.selection);
  expect(s.state.programmer.lines).toBe(a.state.programmer.lines);
  expect(s.dmx).toBe(a.dmx);
  expect(s.state.programmer.values).not.toBe(a.state.programmer.values);
  expect(a.state.programmer.values[1].Dimmer).toBe(0.1);
});

test('lists: other order, length and items by id', () => {
  const a = { presets: [{ id: 1, v: [1] }, { id: 2, v: [2] }, { id: 3, v: [3] }], sel: [1, 2] };
  const s = share(a, { presets: [{ id: 1, v: [1] }, { id: 9, v: [9] }, { id: 2, v: [2] }, { id: 3, v: [4] }], sel: [2, 1] });
  expect(s).toEqual({ presets: [{ id: 1, v: [1] }, { id: 9, v: [9] }, { id: 2, v: [2] }, { id: 3, v: [4] }], sel: [2, 1] });
  expect(s.presets[0]).toBe(a.presets[0]);
  expect(s.presets[2]).toBe(a.presets[1]);
  expect(share(a, { ...copy(a), presets: copy(a.presets).slice(0, 2) }).presets).toHaveLength(2);
  expect(share(a, { ...copy(a), presets: copy(a.presets).reverse() }).presets.map((p) => p.id)).toEqual([3, 2, 1]);
});

test('keys that come, go or turn null', () => {
  expect(share({ a: 1, b: 2 }, { a: 1 })).toEqual({ a: 1 });
  expect(share({ a: 1 } as object, { a: 1, b: null })).toEqual({ a: 1, b: null });
  expect(share({ a: { b: 1 } } as object, { a: null })).toEqual({ a: null });
  expect(share({ a: [] } as object, { a: {} })).toEqual({ a: {} });
  expect(share(null, { a: 1 })).toEqual({ a: 1 });
});
