import { describe, expect, it } from 'vitest';
import { pageList, runningRows } from './executors';
import type { Show, Snapshot } from './types';

const ex = (id: number, page: number, slot: number, sequence: number, fixed = false) =>
  ({ id, page, slot, assignment: { sequence }, ...(fixed ? { fixed } : {}) });
const show = {
  pages: [{ number: 3, name: 'Band' }],
  sequences: [{ id: 1, name: 'Intro' }, { id: 2, name: 'Wash' }, { id: 5, name: 'Strobe' }],
  executors: [ex(1, 1, 1, 1), ex(2, 2, 1, 2), ex(3, 1, 5, 5, true)],
} as unknown as Show;
const pb = (sequence: number) => ({ sequence, cue_index: 0, cue_number: 1, cue_name: '', next_cue_number: null, next_cue_name: null, paused: false, releasing: false, flash: false });
const snap = { state: { page: 2, faders: { 1: 0.5 } }, playbacks: [pb(5), pb(1)] } as unknown as Snapshot;

describe('pages pool', () => {
  it('lists used, named and current pages and pads to min', () => {
    const l = pageList(show, snap, 5);
    expect(l.map((p) => p.number)).toEqual([1, 2, 3, 4, 5]);
    expect(l[0]).toMatchObject({ executors: 2, running: 2, runningNames: ['Intro', 'Strobe'] });
    expect(l[2]).toMatchObject({ name: 'Band', executors: 0, running: 0 });
  });
});

describe('running playbacks', () => {
  it('sorts by executor and marks what this page reaches', () => {
    const r = runningRows(show, snap);
    expect(r.map((x) => [x.exec, x.here])).toEqual([['1.1', false], ['1.5', true]]);
    expect(r[0].level).toBe(0.5);
  });
});

import { buttonExecutors, pageExecutors } from './executors';

describe('button executors', () => {
  const s = { ...show, executors: [...show.executors, ex(9, 2, 101, 2), ex(10, 1, 104, 1, true)] } as unknown as Show;
  it('stay out of the fader executors', () => {
    expect(pageExecutors(s, snap, 2, 10).length).toBe(10);
  });
  it('list 101 up, fixed ones on every page', () => {
    const b = buttonExecutors(s, snap, 2, 101, 4);
    expect(b.map((v) => v.exec?.id ?? null)).toEqual([9, null, null, 10]);
    expect(b[3].running).toBe(true);
  });
});
