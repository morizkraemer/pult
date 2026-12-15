import { describe, expect, it } from 'vitest';
import { cueStack } from './execDisplay';

const show = { sequences: [{ id: 1, wrap: true, cues: [{ number: 1, name: 'A' }, { number: 2, name: 'B' }, { number: 3, name: 'C' }] }] } as any;
const view = (pb: any) => ({ sequence: 1, playback: pb }) as any;

describe('cueStack', () => {
  it('wraps round to the first cues', () => {
    expect(cueStack(show, view({ cue_number: 3 })).map((r) => r.number)).toEqual([3, 1, 2]);
  });
  it('shows the cue a fader fade comes from above the current one', () => {
    const rows = cueStack(show, view({ cue_number: 2, crossfade: 0.3, from_cue_number: 1 }));
    expect(rows.map((r) => [r.number, !!r.from, r.progress ?? null])).toEqual([[1, true, null], [2, false, 0.3], [3, false, null]]);
  });
  it('no fade: no from row', () => {
    expect(cueStack(show, view({ cue_number: 2, from_cue_number: 1 })).map((r) => r.number)).toEqual([2, 3, 1]);
  });
});
