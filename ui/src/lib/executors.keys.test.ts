import { describe, expect, it } from 'vitest';
import { keyFunctionsFor } from './executors';
import type { Show } from './types';

const show = { sequences: [{ id: 1 }, { id: 2, speed_master: 3 }, { id: 3, rate_master: 4 }] } as unknown as Show;
const ids = (...a: Parameters<typeof keyFunctionsFor>) => keyFunctionsFor(...a).map((f) => f.id);

describe('Speed1 / Rate1 keys (MA3)', () => {
  it('are on speed and rate masters', () => {
    expect(ids({ speed_master: 1 })).toContain('speed1');
    expect(ids('rate_master')).toContain('rate1');
  });
  it('are on a sequence only with a Speed / Rate fader', () => {
    expect(ids({ sequence: 1 }, show, 'master')).not.toContain('speed1');
    expect(ids({ sequence: 1 }, show, 'master')).not.toContain('rate1');
    expect(ids({ sequence: 1 }, show, 'speed')).toContain('speed1');
    expect(ids({ sequence: 1 }, show, 'rate')).toContain('rate1');
    // A speed / rate master the sequence follows is not reset (MA3).
    expect(ids({ sequence: 2 }, show, 'master')).not.toContain('speed1');
    expect(ids({ sequence: 3 }, show, 'master')).not.toContain('rate1');
  });
});

describe('Load / Goto keys (MA3)', () => {
  it('are on sequences only', () => {
    expect(ids({ sequence: 1 }, show, 'master')).toEqual(expect.arrayContaining(['load', 'goto']));
    expect(ids({ speed_master: 1 })).not.toContain('load');
    expect(ids('grand_master')).not.toContain('goto');
  });
});
