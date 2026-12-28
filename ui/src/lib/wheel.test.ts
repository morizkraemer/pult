import { describe, expect, it } from 'vitest';
import { wheelClicks } from './wheel';

const ev = (deltaY: number, o: Partial<WheelEvent> = {}) => ({ deltaX: 0, deltaY, deltaMode: 0, shiftKey: false, ...o });

describe('wheelClicks', () => {
  it('on a Mac every event counts the same, up is positive', () => {
    expect(wheelClicks(ev(-4), true)).toBe(1.75);
    expect(wheelClicks(ev(200), true)).toBe(-1.75);
  });
  it('elsewhere joined notches all count', () => {
    expect(wheelClicks(ev(-120), false)).toBe(1.75);
    expect(wheelClicks(ev(-240), false)).toBe(3.5);
    expect(wheelClicks(ev(-3, { deltaMode: 1 }), false)).toBe(1.75);
  });
  it('Shift works when macOS sends it sideways; sideways alone does nothing', () => {
    expect(wheelClicks(ev(0, { deltaX: -4, shiftKey: true }), true)).toBe(10);
    expect(wheelClicks(ev(0, { deltaX: -40 }), true)).toBe(0);
  });
});
