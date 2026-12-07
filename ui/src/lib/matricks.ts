// TS port of pult-core matricks.rs, for previews. Keep the two in step.

import type { Align, Matricks } from './types';

const block = (m: Matricks) => Math.max(1, m.blocks);

/** Selection indexes in MAtricks order (Shuffle). Same xorshift as the engine (u64). */
export function order(m: Matricks, n: number): number[] {
  const out = Array.from({ length: n }, (_, i) => i);
  if (!m.shuffle) return out;
  const M = (1n << 64n) - 1n;
  let s = BigInt(m.shuffle) & M;
  for (let i = n - 1; i >= 1; i--) {
    s ^= (s << 13n) & M;
    s ^= s >> 7n;
    s ^= (s << 17n) & M;
    const j = Number(s % BigInt(i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

export function stepCount(m: Matricks, n: number): number {
  const units = Math.ceil(n / block(m));
  return m.interleave > 1 ? Math.min(units, m.interleave) : units;
}

/** Next/Prev step of the fixture at MAtricks position k. */
export function stepOf(m: Matricks, k: number): number {
  const unit = Math.floor(k / block(m));
  return m.interleave > 1 ? unit % m.interleave : unit;
}

/** Fan position 0..1 of n active fixtures (Blocks, Groups, Wings). */
export function positions(m: Matricks, n: number): number[] {
  const b = block(m);
  const units = Math.ceil(n / b);
  return Array.from({ length: n }, (_, k) => {
    let i = Math.floor(k / b);
    let cnt = units;
    if (m.groups > 1) { i %= m.groups; cnt = Math.min(cnt, m.groups); }
    if (m.wings > 1 && cnt > 0) {
      const part = Math.ceil(cnt / m.wings);
      const wing = Math.floor(i / part), kk = i % part;
      i = wing % 2 === 1 ? part - 1 - kk : kk;
      cnt = part;
    }
    return cnt <= 1 ? 0 : i / (cnt - 1);
  });
}

export function weight(a: Align, t: number): number {
  switch (a) {
    case 'off': return 1;
    case 'rise': return t;
    case 'fall': return 1 - t;
    case 'edges': return Math.abs(2 * t - 1);
    case 'centre': return 1 - Math.abs(2 * t - 1);
  }
}

export const ALIGNS: { id: Align; sym: string; name: string }[] = [
  { id: 'off', sym: 'Off', name: 'no fan' }, { id: 'rise', sym: '<', name: 'ramp up' }, { id: 'fall', sym: '>', name: 'ramp down' },
  { id: 'edges', sym: '><', name: 'edges most' }, { id: 'centre', sym: '<>', name: 'centre most' },
];
