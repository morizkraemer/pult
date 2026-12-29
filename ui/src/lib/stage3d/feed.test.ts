import { describe, expect, it } from 'vitest';
import { Playout, readFrame } from './feed';

const F = 1 / 30;
const dmx = (...v: number[]) => new Map([[1, Uint8Array.from(v)]]);
const playout = () => { const p = new Playout(); p.flashing = new Map([[1, [{ at: 0, fine: null }]]]); return p; };
/** Plays frames (level per frame, each arriving `late` seconds late) to pictures `every` seconds; the levels drawn. */
function play(levels: number[], every: number, late: (i: number) => number = () => 0) {
  const p = playout(), out: number[] = [];
  let i = 0, shown = 0;
  for (let t = 0; t < levels.length * F + 0.5; t += every) {
    // Bunched frames arrive in order, right before the picture.
    while (i < levels.length && i * F + late(i) <= t) { p.push(i * F, dmx(levels[i]), t); i++; }
    const now = p.next(t);
    if (now) shown = now.get(1)![0];
    out.push(shown);
  }
  return out;
}
const flashes = (v: number[]) => v.filter((x, i) => x > 127 && (v[i - 1] ?? 0) <= 127).length;
/** A flash one frame long, every fifth frame. */
const strobe = Array.from({ length: 150 }, (_, i) => (i % 5 === 2 ? 255 : 0));

describe('frames for the 3D window', () => {
  it('draws every flash, evenly', () => {
    const v = play(strobe, 1 / 60);
    expect(flashes(v)).toBe(30);
    const at = v.flatMap((x, i) => (x > 127 && v[i - 1] <= 127 ? [i] : [])), gaps = at.slice(2).map((x, i) => x - at[i + 1]);
    expect(Math.max(...gaps) - Math.min(...gaps)).toBeLessThanOrEqual(2);
  });
  it('draws every flash when frames arrive in bunches', () => {
    // Held up for 130 ms, then four at once.
    expect(flashes(play(strobe, 1 / 60, (i) => (3 - (i % 4)) * F))).toBe(30);
  });
  it('draws every flash with fewer pictures than frames', () => {
    expect(flashes(play(strobe, 1 / 20))).toBe(30);
    expect(flashes(play(strobe, 1 / 13))).toBe(30);
  });
  it('shows a short dark too, and ends on the last frame', () => {
    const v = play([...Array.from({ length: 60 }, (_, i) => (i % 10 === 5 ? 0 : 255)), 0, 0, 255, 0], 1 / 15);
    expect(flashes(v.map((x) => 255 - x))).toBeGreaterThanOrEqual(6);
    expect(v[v.length - 1]).toBe(0);
  });
  it('moves nothing but light when frames share a picture', () => {
    const p = playout();
    p.push(0, dmx(0, 10), 0); p.next(1);
    for (let i = 1; i <= 5; i++) p.push(i * F, dmx(i === 1 ? 255 : 0, 10 + i), i * F);
    expect([...p.next(2)!.get(1)!]).toEqual([255, 12]);
    expect([...p.next(2)!.get(1)!]).toEqual([0, 13]);
  });
  it('carries on after pultd restarted or the window slept', () => {
    const p = playout();
    p.push(500, dmx(1), 10); p.push(0.1, dmx(2), 12);
    expect(p.next(12.05)!.get(1)![0]).toBe(2);
    p.push(20, dmx(3), 90);
    expect(p.next(90.05)!.get(1)![0]).toBe(3);
  });
  it('reads what pultd sends', () => {
    const b = new Uint8Array(8 + 2 * 514), v = new DataView(b.buffer);
    v.setFloat64(0, 1.5, true); v.setUint16(8, 1, true); b[10] = 7; v.setUint16(522, 300, true); b[524 + 511] = 9;
    const f = readFrame(b.buffer);
    expect([f.time, [...f.dmx.keys()], f.dmx.get(1)![0], f.dmx.get(300)![511]]).toEqual([1.5, [1, 300], 7, 9]);
  });
});
