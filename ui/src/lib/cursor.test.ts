import { describe, expect, it } from 'vitest';
import { notches, stepIndex } from './cursor.svelte';

describe('list cursor', () => {
  it('steps and clamps without wrapping', () => {
    expect(stepIndex(3, 1, 10)).toBe(4);
    expect(stepIndex(9, 1, 10)).toBe(9);
    expect(stepIndex(0, -1, 10)).toBe(0);
    expect(stepIndex(2, 10, 10)).toBe(9);
    expect(stepIndex(-1, 1, 10)).toBe(0);
    expect(stepIndex(-1, -1, 10)).toBe(9);
    expect(stepIndex(0, 1, 0)).toBe(-1);
  });
  it('a macOS wheel click (few px) is one step, alone or fast', () => {
    expect(notches(0, 4, 500)).toEqual({ steps: 1, rest: 0 });
    expect(notches(0, -4, 500)).toEqual({ steps: -1, rest: 0 });
    expect(notches(0, 4, 20, true)).toEqual({ steps: 1, rest: 0 });
    expect(notches(0, 4, 20, false).steps).toBe(0);
  });
  it('one mouse notch is one step, trackpad deltas add up', () => {
    expect(notches(0, 100)).toEqual({ steps: 1, rest: 0 });
    expect(notches(0, -100)).toEqual({ steps: -1, rest: 0 });
    expect(notches(0, 53)).toEqual({ steps: 1, rest: 0 });
    expect(notches(0, 300)).toEqual({ steps: 3, rest: 0 });
    let a = notches(0, 20); expect(a.steps).toBe(0);
    a = notches(a.rest, 20); expect(a.steps).toBe(0);
    a = notches(a.rest, 20); expect(a).toEqual({ steps: 1, rest: 10 });
  });
});
