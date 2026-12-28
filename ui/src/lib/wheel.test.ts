import { describe, expect, it } from 'vitest';
import { wheelClicks } from './wheel';

const ev = (deltaY: number, o: Partial<WheelEvent> = {}) => ({ deltaX: 0, deltaY, deltaMode: 0, shiftKey: false, ...o });

describe('wheelClicks', () => {
  it('a slow scroll is one click per event, up is positive', () => {
    expect(wheelClicks(ev(-4), true)).toBe(1);
    expect(wheelClicks(ev(1), true)).toBe(-1);
  });
  it('a quick scroll on a Mac gives more, up to a limit', () => {
    expect(wheelClicks(ev(-60), true)).toBe(6);
    expect(wheelClicks(ev(2000), true)).toBe(-10);
  });
  it('elsewhere one notch is one click, joined notches all count', () => {
    expect(wheelClicks(ev(-120), false)).toBe(1);
    expect(wheelClicks(ev(-360), false)).toBe(4);
    expect(wheelClicks(ev(-3, { deltaMode: 1 }), false)).toBe(1);
  });
  it('Shift works when macOS sends it sideways; sideways alone does nothing', () => {
    expect(wheelClicks(ev(0, { deltaX: -4, shiftKey: true }), true)).toBe(10);
    expect(wheelClicks(ev(0, { deltaX: -40 }), true)).toBe(0);
  });
});
