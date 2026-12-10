import { describe, expect, it } from 'vitest';
import { padSlot, place, ringTag, rings } from './ring.svelte';
import type { Show } from './types';

describe('controller rings', () => {
  it('maps pads row by row on the button grid', () => {
    const r = { device: 'd', origin: 111, cols: 4, rows: 4 };
    expect(padSlot(r, 0, 8)).toBe(111);
    expect(padSlot(r, 5, 8)).toBe(120);
    expect(padSlot(r, 15, 8)).toBe(138);
  });
  it('keeps a moved ring on the grid', () => {
    expect(place(-1, -3, 4, 8)).toBe(101);
    expect(place(2, 7, 4, 8)).toBe(101 + 16 + 4);
  });
  it('lists set-up rings and devices with ring pads, with tags and colours', () => {
    const show = { input: { bindings: [{ device: 'APC mini mk2', control: { type: 'note', channel: 1, number: 0 }, target: { kind: 'ring_pad', index: 0 } }],
      rings: [{ device: 'Traktor Kontrol F1', origin: 117, cols: 4, rows: 4 }] } } as unknown as Show;
    const list = rings(show);
    expect(list.map((r) => [r.tag, r.origin, r.color])).toEqual([['F1', 117, '#ff4a3d'], ['APC', 101, '#3da5ff']]);
    expect(ringTag('Launchpad X')).toBe('LX');
  });
});
