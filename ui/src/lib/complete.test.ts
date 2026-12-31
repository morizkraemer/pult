import { describe, expect, it } from 'vitest';
import { check, complete, ghost, inline, writeOut, type Pools } from './complete';
const p = { show: { groups: [{ id: 1, name: 'Spots' }, { id: 2, name: 'Back spots' }, { id: 12, name: 'Movers' }], sequences: [{ id: 1, name: 'Main', cues: [{ number: 1.5, name: 'Intro' }] }], fixtures: [], presets: [], executors: [] }, macros: [{ id: 3, name: 'Blackout' }], views: [], sequence: 1 } as unknown as Pools;
const w = (l: string, m = false) => complete(l, p, m).list.map((x) => x.word);
describe('complete', () => {
  it('offers keywords first, short forms too', () => { expect(w('gr')).toEqual(['Group']); expect(w('sto')[0]).toBe('Store'); expect(w('seq')).toEqual(['Sequence']); expect(w('')).toEqual([]); });
  it('offers the pool after an object, by number or name', () => { expect(w('Group 1')).toEqual(['1', '12']); expect(w('Group back')).toEqual(['2']); expect(w('Group 1 Thru 1')).toEqual(['1', '12']); expect(w('Go Cue 1')).toEqual(['1.5']); expect(w('Macro bl')).toEqual(['3']); });
  it('goes on after a number, a verb and At', () => { expect(w('Group 1 a')[0]).toBe('At'); expect(w('Store g')[0]).toBe('Group'); expect(w('Group 1 At f')[0]).toBe('Full'); });
  it('stays quiet when the word is complete or in quotes', () => { expect(w('Group')).toEqual([]); expect(w('Label Group 1 "Gr')).toEqual([]); });
  it('knows Wait only in macros', () => { expect(w('wai')).toEqual([]); expect(w('wai', true)).toEqual(['Wait']); });
  it('shows the rest of the word inline', () => {
    expect(ghost('St', { word: 'Store' })).toEqual({ rest: 'ore', swap: false });
    expect(ghost('seq', { word: 'Sequence' })).toEqual({ rest: 'uence', swap: false });
    expect(ghost('ba', { word: '2', name: 'Back spots' })).toEqual({ rest: '2', swap: true });
    expect(ghost('1', { word: '1', name: 'Spots' })).toEqual({ rest: '', swap: false });
  });
  it('skips a keyword typed in full, keeps a number for its name', () => {
    expect(inline('Go', complete('Go', p).list).map((x) => x.word)).not.toContain('Go');
    expect(inline('1', complete('Group 1', p).list).map((x) => x.word)).toEqual(['1', '12']);
  });
  it('suggests nothing before a word is started', () => { for (const l of ['', 'Store ', 'Group ', 'Group 1 ', 'Group 1 At ']) expect(w(l)).toEqual([]); });
  it('writes a short form out in full on Space', () => {
    const o = (l: string, m = false) => writeOut(l, p, m);
    expect(o('del ')).toBe('Delete '); expect(o('Delete g ')).toBe('Delete Group '); expect(o('dele ')).toBe('Delete '); expect(o('Group 1 t ')).toBe('Group 1 Thru '); expect(o('Group 1 At f ')).toBe('Group 1 At Full '); expect(o('At g ')).toBe('At Group '); expect(o('pa ')).toBe('Page ');
    expect(o('wai ', true)).toBe('Wait ');
    // Several keywords start with it, a name, a number, inside quotes, still typing: as typed.
    for (const l of ['s ', 'Group ba ', 'Group 1 ', 'Label Group 1 "go ', 'Label Group 1 st ', 'del', 'Set Sequence 1 Property "OffFade" ']) expect(o(l)).toBe(l);
  });
  it('shows the word that Space writes', () => {
    for (const s of ['pa', 'st', 'del', 'c', 'g', 'e', 'co', 'mo', 'la', 'ma', 'up']) expect(`${w(s)[0]} `).toBe(writeOut(`${s} `, p));
  });
  it('knows which words are valid', () => {
    const bad = (l: string, m = false) => check(l, p, m).filter((x) => !x.ok).map((x) => x.text);
    for (const l of ['del', 'dele', 'Delete Group 1', '1 Thru', 'Group 1+3 At 50', 'Label Group 1 Front wash', 'Store Group 4 "Front', 'Go Cue 5 Fade 2', 'Attribute Pan At 10', 'Output on', 'Store Cue 1 /merge', 'Phase 0 Thru 270', 'Set Cue 1 Property "Assert" "Assert"']) expect([l, bad(l)]).toEqual([l, []]);
    expect(bad('s')).toEqual(['s']); expect(bad('Group ba')).toEqual(['ba']); expect(bad('Grup 1 At 50')).toEqual(['Grup']); expect(bad('Fixture 1 Thru x')).toEqual(['x']); expect(bad('Delete Store')).toEqual(['Store']);
    expect(bad('dele Group 1')).toEqual(['dele']); expect(bad('Wait 1')).toEqual(['Wait']); expect(bad('Wait 1', true)).toEqual([]);
    expect(check('Group  1 ', p).map((x) => x.text).join('')).toBe('Group  1 ');
  });
});
