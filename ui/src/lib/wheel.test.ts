import { describe, expect, it } from 'vitest';
import { wheelClicks } from './wheel';

const ev = (deltaY: number, o: Partial<WheelEvent> = {}) => ({ deltaX: 0, deltaY, deltaMode: 0, shiftKey: false, ...o });

describe('wheelClicks', () => {
  it('a slow scroll is half a click per event, up is positive', () => {
    expect(wheelClicks(ev(-4), true)).toBe(0.5);
    expect(wheelClicks(ev(1), true)).toBe(-0.5);
  });
  it('a quicker scroll on a Mac gives more, smoothly, up to a limit', () => {
    expect(wheelClicks(ev(-21), true)).toBe(1.5);
    expect(wheelClicks(ev(1431), true)).toBe(-4);
  });
  it('elsewhere one notch is one click, joined notches all count', () => {
    expect(wheelClicks(ev(-100), false)).toBe(1);
    expect(wheelClicks(ev(-300), false)).toBe(3);
    expect(wheelClicks(ev(-3, { deltaMode: 1 }), false)).toBe(1);
  });
  it('Shift works when macOS sends it sideways; sideways alone does nothing', () => {
    expect(wheelClicks(ev(0, { deltaX: -4, shiftKey: true }), true)).toBe(10);
    expect(wheelClicks(ev(0, { deltaX: -40 }), true)).toBe(0);
  });
});
