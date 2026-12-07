import { describe, expect, it, vi } from 'vitest';
import { latest, summed } from './frame';

describe('frame throttles', () => {
  it('latest sends only the last value per frame, flush sends at once', async () => {
    const sent: number[] = [];
    const l = latest((v: number) => sent.push(v));
    l.push(0.1); l.push(0.2); l.push(0.3);
    expect(sent).toEqual([]);
    await new Promise((r) => setTimeout(r, 30));
    expect(sent).toEqual([0.3]);
    l.push(0.5); l.flush();
    expect(sent).toEqual([0.3, 0.5]);
    await new Promise((r) => setTimeout(r, 30));
    expect(sent).toEqual([0.3, 0.5]);
  });
  it('summed adds deltas up', async () => {
    const send = vi.fn();
    const s = summed(send);
    s.push(0.01); s.push(0.02); s.push(-0.005);
    await new Promise((r) => setTimeout(r, 30));
    expect(send).toHaveBeenCalledTimes(1);
    expect(send.mock.calls[0][0]).toBeCloseTo(0.025);
  });
});
