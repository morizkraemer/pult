import { expect, it } from 'vitest';
import { keepIn } from './movable';

it('a pop-up moves freely but its title bar stays in reach', () => {
  expect(keepIn(100, 50, 0, 800)).toBe(50);
  expect(keepIn(100, -500, 0, 800)).toBe(-100);
  expect(keepIn(100, 5000, 0, 800)).toBe(700);
});
