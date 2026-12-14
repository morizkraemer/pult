import { describe, expect, it } from 'vitest';
import { parse, plan, type Context } from './commandline';
import { cssColor, darkText, joinColor, splitColor, symbolOf, withLook } from './appearance';
import type { Show } from './types';

const show = {
  format_version: 1, name: 'T', fixture_types: [], fixtures: [],
  groups: [{ id: 1, name: 'All', fixtures: [] }],
  presets: [{ id: 4, name: 'Red', kind: 'color', number: 1 }],
  sequences: [{ id: 5, name: 'Main', tracking: false, wrap: true, off_fade: 0, auto_start: true, auto_stop: true,
    cues: [1, 2].map((number) => ({ number, name: '', fade: 0, delay: 0, trigger: { kind: 'go' as const }, lines: [] })) }],
  executors: [{ id: 7, page: 1, slot: 3, assignment: { sequence: 5 }, fader: 'master' }],
  output: { artnet: [] },
  appearances: [{ id: 2, name: 'Warm', color: '#ff800080' }],
} as unknown as Show;
const ctx: Context = { show, selection: [], page: 1, selectedExecutor: null, selectedSequence: 5, presetKind: 'color' } as Context;
const run = (t: string) => plan(parse(t), ctx);

describe('Appearance commands (MA3)', () => {
  it('assigns to engine objects and ui objects', () => {
    const p = run('Assign Appearance 2 At Group 1');
    expect(p.commands).toEqual([{ cmd: 'edit', op: 'set_appearance', targets: [{ kind: 'group', id: 1 }], appearance: 2 }]);
    expect(run('Ap 2 At Preset 4.1').commands).toEqual([]); // no verb = open the editor
    expect(run('Assign Ap 2 At Preset 4.1').commands[0]).toMatchObject({ targets: [{ kind: 'preset', id: 4 }] });
    expect(run('Assign Appearance 2 At Executor 3').commands[0]).toMatchObject({ targets: [{ kind: 'sequence', id: 5 }] });
    expect(run('Assign Appearance 2 At Cue 2').commands[0]).toMatchObject({ targets: [{ kind: 'cue', sequence: 5, number: 2 }] });
    expect(run('Assign Appearance 2 At Macro 3').appearance).toEqual({ op: 'assign', look: 2, ui: [{ kind: 'macro', ids: [3] }] });
  });
  it('takes it off with 0 and refuses an unknown one', () => {
    expect(run('Assign Appearance 0 At Group 1').commands[0]).toMatchObject({ appearance: null });
    expect(() => run('Assign Appearance 9 At Group 1')).toThrow(/no appearance 9/);
  });
  it('edits, labels and deletes', () => {
    expect(run('Edit Appearance 3').pool).toEqual({ kind: 'appearance', op: 'edit', id: 3 });
    expect(run('Appearance 3').pool).toEqual({ kind: 'appearance', op: 'call', id: 3 });
    expect(run('Label Appearance 2 "Hot"').commands).toEqual([{ cmd: 'edit', op: 'rename', pool: 'appearance', id: 2, name: 'Hot' }]);
    expect(run('Delete Appearance 2').commands).toEqual([{ cmd: 'edit', op: 'delete_appearances', ids: [2] }]);
  });
});

describe('appearance helpers', () => {
  it('converts colours', () => {
    expect(cssColor('#ff000080')).toBe('rgba(255,0,0,0.502)');
    expect(cssColor('#ff000000')).toBeNull();
    expect(splitColor('#11223344')).toEqual({ hex: '#112233', a: 0x44 / 255 });
    expect(joinColor('#112233', 1)).toBe('#112233ff');
    expect(darkText({ id: 1, name: '', color: '#ffffffff' })).toBe(true);
    expect(darkText({ id: 1, name: '', color: '#202020ff' })).toBe(false);
  });
  it('finds symbols and sets looks', () => {
    expect(symbolOf('symbol:star')?.name).toBe('Star');
    expect(symbolOf('image:1')).toBeUndefined();
    expect(withLook([{ id: 1 }, { id: 2, appearance: 3 }], [2], null)).toEqual([{ id: 1 }, { id: 2 }]);
    expect(withLook([{ id: 1 }], [1], 4)).toEqual([{ id: 1, appearance: 4 }]);
  });
});

import { layoutElements } from './commandline';
describe('layout element addresses', () => {
  it('reads Layout 1.5 and Thru', () => {
    expect(layoutElements('1.5')).toEqual({ layout: 1, e: [5] });
    expect(layoutElements('2.3', '2.5')).toEqual({ layout: 2, e: [3, 4, 5] });
    expect(layoutElements('2.3', '5')).toEqual({ layout: 2, e: [3, 4, 5] });
    expect(() => layoutElements('1.2', '3.4')).toThrow();
  });
});
