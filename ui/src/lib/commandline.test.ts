import { describe, expect, it } from 'vitest';
import { parse, plan, tokenize, type Context } from './commandline';
import type { Show } from './types';

const show: Show = {
  format_version: 1, name: 'T', fixture_types: [], phasers: [],
  fixtures: [1, 2, 3, 4, 5, 11, 12].map((id) => ({ id, name: `F${id}`, fixture_type: 't', mode: 'm', patch: null })),
  groups: [{ id: 1, name: 'All', fixtures: [1, 2, 3] }, { id: 2, name: 'Pars', fixtures: [11, 12] }],
  presets: [{ id: 4, name: 'Red', kind: 'color' }, { id: 9, name: 'Wide', kind: 'beam', number: 2 }],
  sequences: [{ id: 1, name: 'Main', tracking: false, wrap: true, off_fade: 0, auto_start: true, auto_stop: true,
    cues: [1, 2, 3.5].map((number) => ({ number, name: '', fade: 0, delay: 0, trigger: { kind: 'go' as const }, lines: [] })) }],
  executors: [{ id: 7, page: 1, slot: 1, assignment: { sequence: 1 }, fader: 'master' },
    { id: 8, page: 2, slot: 3, assignment: 'grand_master', fader: 'master' }],
  output: { artnet: [] },
};
const ctx = (o: Partial<Context> = {}): Context => ({ show, selection: [], page: 1, selectedExecutor: null, presetKind: 'all', ...o });
const run = (text: string, o?: Partial<Context>) => plan(parse(text), ctx(o));

describe('tokenize', () => {
  it('splits plus and minus between numbers', () => {
    expect(tokenize('Fixture 1+3-2')).toEqual(['Fixture', '1', '+', '3', '-', '2']);
    expect(tokenize('Go+ Executor 1')).toEqual(['Go+', 'Executor', '1']);
    expect(tokenize('Label Group 1 "Front wash"')).toEqual(['Label', 'Group', '1', '"Front wash']);
  });
});

describe('selection', () => {
  it('adds a fixture range to the selection', () => {
    expect(run('Fixture 1 Thru 3').commands).toEqual([{ cmd: 'select', fixtures: [1, 2, 3], mode: 'add' }]);
  });
  it('removes minus fixtures from the selection', () => {
    expect(run('Fixture 1 Thru 4 - 2').commands).toEqual([
      { cmd: 'select', fixtures: [1, 3, 4], mode: 'add' }, { cmd: 'select', fixtures: [2], mode: 'remove' }]);
    expect(run('Fixture - 2').commands).toEqual([{ cmd: 'select', fixtures: [2], mode: 'remove' }]);
  });
  it('treats a bare number as a fixture', () => {
    expect(run('3 At 50').commands).toEqual([
      { cmd: 'select', fixtures: [3], mode: 'add' }, { cmd: 'set_attribute', attribute: 'Dimmer', value: 0.5 }]);
  });
  it('adds groups as groups, so they stay recipes', () => {
    expect(run('Group 2 At Full').commands).toEqual([
      { cmd: 'select_group', group: 2, mode: 'add' }, { cmd: 'set_attribute', attribute: 'Dimmer', value: 1 }]);
    expect(run('Group 1 + 2 - 1').commands.map((c) => c.mode)).toEqual(['add', 'add', 'remove']);
    expect(run('Group 1 + Group 2').commands.map((c) => c.group)).toEqual([1, 2]);
    expect(run('Fixture 1 - Fixture 2').commands).toEqual([
      { cmd: 'select', fixtures: [1], mode: 'add' }, { cmd: 'select', fixtures: [2], mode: 'remove' }]);
  });
  it('applies presets by pool address; a bare number is in the current pool', () => {
    expect(run('g 1 at p 4').commands).toEqual([{ cmd: 'select_group', group: 1, mode: 'add' }, { cmd: 'apply_preset', preset: '21.4' }]);
    expect(run('Preset 3', { presetKind: 'color' }).commands).toEqual([{ cmd: 'apply_preset', preset: '4.3' }]);
    expect(run('Preset 4.11').commands).toEqual([{ cmd: 'apply_preset', preset: '4.11' }]);
    expect(run('Group 1 At Preset 2.3').commands[1]).toEqual({ cmd: 'apply_preset', preset: '2.3' });
  });
  it('applies phasers', () => {
    expect(run('Phaser 2').commands).toEqual([{ cmd: 'apply_phaser', phaser: 2 }]);
  });
  it('opens a phaser in the editor', () => {
    const withPh = { ...show, phasers: [{ id: 2, name: 'Wave', bpm: 60, steps: [{ values: { Dimmer: 1 } }] }] };
    expect(plan(parse('Edit Phaser 2'), ctx({ show: withPh }))).toEqual({ commands: [], editPhaser: 2 });
    expect(() => run('Edit Phaser 3')).toThrow('empty');
  });
  it('rejects unknown groups', () => {
    expect(() => run('Group 9')).toThrow('no group 9');
  });
});

describe('store', () => {
  it('stores a cue into the selected executor', () => {
    expect(run('Store Cue 4', { selectedExecutor: 7 }).commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 4 }]);
  });
  it('needs a target sequence', () => {
    expect(() => run('Store Cue 4')).toThrow('select an executor');
  });
  it('takes /merge and a name', () => {
    expect(run('Store Cue 2 Sequence 1 /merge "Chorus"').commands).toEqual([
      { cmd: 'store_cue', sequence: 1, number: 2, mode: 'merge', name: 'Chorus' }]);
  });
  it('creates and assigns a sequence on an empty executor', () => {
    expect(run('Store Executor 5').commands).toEqual([
      { cmd: 'store_cue', sequence: 2 },
      { cmd: 'edit', op: 'assign', page: 1, slot: 5, assignment: { sequence: 2 }, fader: 'master' }]);
  });
  it('stores presets at an address without a kind', () => {
    expect(run('Store Preset 4.12 "Lime"').commands).toEqual([{ cmd: 'store_preset', preset: '4.12', name: 'Lime' }]);
  });
  it('updates running cues, a sequence or a preset', () => {
    expect(run('Update').commands).toEqual([{ cmd: 'update' }]);
    expect(run('Update Executor 1').commands).toEqual([{ cmd: 'update', sequence: 1 }]);
    expect(run('Update Preset 4.4').commands).toEqual([{ cmd: 'update_preset', preset: '4.4' }]);
  });
  it('stores presets with the current kind', () => {
    expect(run('Store Preset 9', { presetKind: 'color' }).commands).toEqual([{ cmd: 'store_preset', preset: '4.9' }]);
    expect(run('Store Preset 9 /position').commands[0].preset).toBe('2.9');
    expect(run('Store Preset 5.3', { presetKind: 'color' }).commands[0].preset).toBe('5.3');
  });
});

describe('playback and edits', () => {
  it('addresses executors by slot or page.slot', () => {
    expect(run('Go Executor 1').commands).toEqual([{ cmd: 'executor_go', page: 1, slot: 1 }]);
    expect(run('Off Executor 2.3').commands).toEqual([{ cmd: 'executor_off', page: 2, slot: 3 }]);
  });
  it('goes to a cue by number', () => {
    expect(run('Goto Cue 3.5', { selectedExecutor: 7 }).commands).toEqual([{ cmd: 'goto', sequence: 1, cue: 2 }]);
    expect(run('Goto Sequence 1 Cue 2').commands).toEqual([{ cmd: 'goto', sequence: 1, cue: 1 }]);
    expect(run('Goto Cue 2 Sequence 1').commands).toEqual([{ cmd: 'goto', sequence: 1, cue: 1 }]);
  });
  it('stores cues in either word order, or the next cue', () => {
    expect(run('Store Sequence 1 Cue 7').commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 7 }]);
    expect(run('Store Cue 7 Sequence 1').commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 7 }]);
    expect(run('Store Cue', { selectedExecutor: 7 }).commands).toEqual([{ cmd: 'store_cue', sequence: 1 }]);
    expect(run('Store Sequence 2').commands).toEqual([{ cmd: 'store_cue', sequence: 2 }]);
  });
  it('deletes cues with point numbers and ranges', () => {
    expect(run('Delete Cue 3.5 Sequence 1').commands).toEqual([{ cmd: 'edit', op: 'delete_cue', sequence: 1, number: 3.5 }]);
    expect(run('Delete Cue 2 Thru 4 Sequence 1').commands.map((c) => c.number)).toEqual([2, 3.5]);
  });
  it('selects an executor', () => {
    expect(run('Executor 1')).toEqual({ commands: [], selectExecutor: 7 });
  });
  it('assigns a sequence', () => {
    expect(run('Assign Sequence 1 At Executor 2.4').commands).toEqual([
      { cmd: 'edit', op: 'assign', page: 2, slot: 4, assignment: { sequence: 1 }, fader: 'master' }]);
  });
  it('deletes and labels', () => {
    expect(run('Delete Group 1 Thru 2').commands.map((c) => c.id)).toEqual([1, 2]);
    expect(run('Label Preset 4 "Deep red"', { presetKind: 'color' }).commands).toEqual([{ cmd: 'edit', op: 'rename', pool: 'preset', id: 4, name: 'Deep red' }]);
    expect(run('Label Preset 5.2 "Wider"').commands[0].id).toBe(9);
    expect(run('Delete Preset 5.2').commands).toEqual([{ cmd: 'edit', op: 'delete_preset', id: 9 }]);
  });
  it('takes an unquoted name after Label', () => {
    expect(run('Label Group 2 Front wash').commands).toEqual([{ cmd: 'edit', op: 'rename', pool: 'group', id: 2, name: 'Front wash' }]);
  });
  it('explains unknown words', () => {
    expect(() => parse('Fixture 1 Blah')).toThrow('unknown word "Blah"');
  });
});

describe('views', () => {
  const ctx = { show: { executors: [], sequences: [], presets: [], groups: [], fixtures: [] } as never, selection: [], page: 1, selectedExecutor: null, presetKind: 'color' as const };
  const v = (t: string) => plan(parse(t), ctx).view;
  it('plans view commands for the screen', () => {
    expect(v('View 3')).toEqual({ op: 'recall', id: 3 });
    expect(v('Store View 5 "Busk"')).toEqual({ op: 'store', id: 5, name: 'Busk' });
    expect(v('Store View')).toEqual({ op: 'store' });
    expect(v('Delete View 2 Thru 4')).toEqual({ op: 'delete', ids: [2, 3, 4] });
    expect(v('Label View 2 "Cues"')).toEqual({ op: 'label', id: 2, name: 'Cues' });
    expect(v('Assign View 2 At ViewButton 1.4')).toEqual({ op: 'assign', id: 2, screen: 1, button: 4 });
    expect(v('Assign View 2 At ViewButton 6')).toEqual({ op: 'assign', id: 2, button: 6 });
  });
});

describe('cells and patch', () => {
  const strip = {
    id: 'showtec/sunstrip-active', manufacturer: 'Showtec', name: 'Sunstrip Active',
    modes: [{ name: '10 Channel', footprint: 10, channels: Array.from({ length: 10 }, (_, i) => ({ attribute: 'Dimmer', offset: i, default: 0, cell: i + 1 })) }],
  };
  const cshow: Show = { ...show, fixture_types: [strip], fixtures: [...show.fixtures, { id: 301, name: 'Strip', fixture_type: strip.id, mode: '10 Channel', patch: null }] };
  const crun = (text: string) => plan(parse(text), ctx({ show: cshow }));
  it('selects cells', () => {
    expect(crun('Fixture 301.3').commands).toEqual([{ cmd: 'select', fixtures: ['301.3'], mode: 'add' }]);
    expect(crun('301.1 Thru 301.3').commands[0].fixtures).toEqual(['301.1', '301.2', '301.3']);
    expect(crun('301.8 Thru 12').commands[0].fixtures).toEqual(['301.8', '301.9', '301.10']);
    expect(crun('301 Thru 301.2').commands[0].fixtures).toEqual(['301.1', '301.2']);
    expect(crun('Fixture 301').commands[0].fixtures).toEqual([301]);
    expect(crun('Fixture 301.1 Thru 301.4 - 301.2').commands[0].fixtures).toEqual(['301.1', '301.3', '301.4']);
    expect(() => crun('Fixture 301.11')).toThrow(/no fixture/);
    expect(() => crun('Fixture 301.1 Thru 302.2')).toThrow(/one fixture/);
    expect(() => crun('Delete Fixture 301.2')).toThrow(/whole fixture/);
  });
  it('stages a patch', () => {
    expect(crun('Fixture 301 Patch 1.15')).toEqual({ commands: [], patch: { fixtures: [301], address: { universe: 1, address: 15 } } });
    expect(crun('Fixture 1 Thru 3 Patch 2.101').patch).toEqual({ fixtures: [1, 2, 3], address: { universe: 2, address: 101 } });
    expect(crun('Fixture 4 Patch -').patch).toEqual({ fixtures: [4], address: null });
    expect(() => crun('Fixture 301 Patch 1.600')).toThrow(/512/);
    expect(() => crun('Fixture 99 Patch 1.1')).toThrow(/no fixture 99/);
    expect(() => crun('Group 1 Patch 1.1')).toThrow();
  });
});
