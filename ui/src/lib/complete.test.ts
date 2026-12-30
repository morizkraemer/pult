import { describe, expect, it } from 'vitest';
import { complete, type Pools } from './complete';
const p = { show: { groups: [{ id: 1, name: 'Spots' }, { id: 2, name: 'Back spots' }, { id: 12, name: 'Movers' }], sequences: [{ id: 1, name: 'Main', cues: [{ number: 1.5, name: 'Intro' }] }], fixtures: [], presets: [], executors: [] }, macros: [{ id: 3, name: 'Blackout' }], views: [], sequence: 1 } as unknown as Pools;
const w = (l: string, m = false) => complete(l, p, m).list.map((x) => x.word);
describe('complete', () => {
  it('offers keywords first, short forms too', () => { expect(w('gr')).toEqual(['Group']); expect(w('sto')[0]).toBe('Store'); expect(w('seq')).toEqual(['Sequence']); expect(w('')).toEqual([]); });
  it('offers the pool after an object, by number or name', () => { expect(w('Group ')).toEqual(['1', '2', '12']); expect(w('Group 1')).toEqual(['1', '12']); expect(w('Group back')).toEqual(['2']); expect(w('Group 1 Thru ')).toEqual(['1', '2', '12']); expect(w('Go Cue ')).toEqual(['1.5']); expect(w('Macro bl')).toEqual(['3']); });
  it('goes on after a number, a verb and At', () => { expect(w('Group 1 ')[0]).toBe('At'); expect(w('Store ')[0]).toBe('Group'); expect(w('Group 1 At f')[0]).toBe('Full'); });
  it('stays quiet when the word is complete or in quotes', () => { expect(w('Group')).toEqual([]); expect(w('Label Group 1 "Gr')).toEqual([]); });
  it('knows Wait only in macros', () => { expect(w('wai')).toEqual([]); expect(w('wai', true)).toEqual(['Wait']); });
});
