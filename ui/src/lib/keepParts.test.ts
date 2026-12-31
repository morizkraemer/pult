import { expect, test } from 'vitest';
import { keepParts } from './keepParts';

test('a turned value keeps the selection and lines, not the values', () => {
  const at = (dim: number, selection = [1, 2]) => ({ selection, lines: [{ content: { preset: 3 } }], values: { 1: { Dimmer: dim } }, step: null as number | null });
  const prev = at(0.1), next = keepParts(prev, at(0.2));
  expect(next.selection).toBe(prev.selection);
  expect(next.lines).toBe(prev.lines);
  expect(next.values).toEqual({ 1: { Dimmer: 0.2 } });
  const other = keepParts(prev, at(0.1, [2, 1]));
  expect(other.selection).toEqual([2, 1]);
  expect(other.values).toBe(prev.values);
  expect(keepParts(undefined, prev)).toBe(prev);
});
