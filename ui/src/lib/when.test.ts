import { expect, it } from 'vitest';
import { when } from './when';

it('names a saved time by day', () => {
  const now = new Date(2026, 11, 30, 21, 40);
  const at = (...a: [number, number, number, number, number]) => when(new Date(...a).getTime() / 1000, now);
  expect(at(2026, 11, 30, 0, 5)).toBe('Today 00:05');
  expect(at(2026, 11, 29, 23, 40)).toBe('Yesterday 23:40');
  expect(at(2026, 8, 30, 5, 14)).toBe('30 Sep 05:14');
  expect(at(2025, 11, 25, 9, 0)).toBe('25 Dec 2025');
  expect(when(null)).toBe('');
});
