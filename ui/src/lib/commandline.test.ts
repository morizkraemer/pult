import { describe, expect, it } from 'vitest';
import { staticContent } from './presetSteps';
import { currentName, firstFreeSequence, numberedNames, parse, pressFunction, plan, shiftMoves, tokenize, type Context } from './commandline';
import { NO_MATRICKS, type Show } from './types';

const show: Show = {
  format_version: 1, name: 'T', fixture_types: [],
  fixtures: [1, 2, 3, 4, 5, 11, 12].map((id) => ({ id, name: `F${id}`, fixture_type: 't', mode: 'm', patch: null })),
  groups: [{ id: 1, name: 'All', fixtures: [1, 2, 3] }, { id: 2, name: 'Pars', fixtures: [11, 12] }],
  presets: [{ id: 4, name: 'Red', kind: 'color', content: staticContent() }, { id: 9, name: 'Wide', kind: 'beam', number: 2, content: staticContent() }],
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

describe('mixed selections', () => {
  it('takes fixtures out of a group and adds across kinds', () => {
    expect(run('Group 1 - Fixture 3').commands).toEqual([
      { cmd: 'select_group', group: 1, mode: 'add' }, { cmd: 'select', fixtures: [3], mode: 'remove' }]);
    expect(run('Group 1 + Fixture 4').commands[1]).toEqual({ cmd: 'select', fixtures: [4], mode: 'add' });
    expect(run('- Fixture 3').commands).toEqual([{ cmd: 'select', fixtures: [3], mode: 'remove' }]);
    expect(run('Fixture 4 - Group 2').commands[1]).toEqual({ cmd: 'select_group', group: 2, mode: 'remove' });
  });
});

describe('preset after a selection', () => {
  it('applies the preset without At (MA3), as a tapped preset tile does', () => {
    expect(run('Group 1 Preset 2.2').commands).toEqual([{ cmd: 'select_group', group: 1, mode: 'add' }, { cmd: 'apply_preset', preset: '2.2' }]);
    expect(run('Fixture 1 Thru 3 Preset 4.1').commands[1]).toEqual({ cmd: 'apply_preset', preset: '4.1' });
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
  it('has no Phaser pool: phasers are presets', () => {
    expect(() => run('Phaser 2')).toThrow();
  });
  it('Edit Preset opens a phaser preset in the editor', () => {
    const withPh = { ...show, presets: [...show.presets, { id: 12, name: 'Wave', kind: 'all' as const, number: 3, content: { id: 0, name: 'Wave', bpm: 60, steps: [{ values: { Dimmer: 1 } }, { values: { Dimmer: 0 } }] } }] };
    expect(plan(parse('Edit Preset 21.3'), ctx({ show: withPh }))).toEqual({ commands: [], editPhaser: 12 });
    // Without a phaser: its settings.
    expect(run('Edit Preset 4.4')).toEqual({ commands: [], editPreset: 4 });
  });
  it('Edit on an empty slot makes the empty object, then opens it (MA3)', () => {
    const made = (t: string, o?: Partial<Context>) => { const p = run(t, o); expect(p.created).toBe(true); return p; };
    // Empty whatever is selected.
    expect(made('Edit Group 5', { selection: [1, 2] }).commands).toEqual([{ cmd: 'edit', op: 'put_group', group: { id: 5, name: 'Group 5', fixtures: [] } }]);
    expect(run('Edit Group 1')).toMatchObject({ commands: [], pool: { kind: 'group', op: 'edit', id: 1 } });
    const p = made('Edit Preset 4.9');
    expect(p.editPreset).toBe(10);
    expect(p.commands[0]).toMatchObject({ op: 'put_preset', preset: { id: 10, kind: 'color', number: 9 } });
    const s = made('Edit Sequence 3');
    expect(s).toMatchObject({ editSequence: 3, selectSequence: 3 });
    expect(s.commands[0]).toMatchObject({ op: 'put_sequence', sequence: { id: 3, cues: [] } });
    expect(made('Edit MAtricks 2')).toMatchObject({ commands: [{ op: 'put_matricks' }], pool: { kind: 'matricks', op: 'edit', id: 2 } });
    expect(made('Edit Shape 2')).toMatchObject({ commands: [{ op: 'put_shape' }], pool: { kind: 'shape', op: 'edit', id: 2 } });
    expect(made('Edit Appearance 2')).toMatchObject({ commands: [{ op: 'put_appearance' }], pool: { kind: 'appearance', op: 'edit', id: 2 } });
    expect(made('Edit Page 4').commands).toEqual([{ cmd: 'edit', op: 'label_page', page: 4, name: '' }]);
    expect(() => run('Edit Page 2')).toThrow('no editor');
    // The screen makes these.
    expect(run('Edit Layout 2')).toEqual({ commands: [], pool: { kind: 'layout', op: 'edit', id: 2 } });
  });
  it('rejects unknown groups', () => {
    expect(() => run('Group 9')).toThrow('no group 9');
  });
});

describe('store', () => {
  it('stores a cue into the selected executor', () => {
    expect(run('Store Cue 4', { selectedExecutor: 7 }).commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 4 }]);
  });
  it('falls back to executor 1.1 as MA3 always has one selected', () => {
    expect(run('Store Cue 4').commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 4 }]);
    const bare = { ...show, executors: show.executors.filter((e) => e.id !== 7) };
    expect(() => run('Store Cue 4', { show: bare })).toThrow('select a sequence');
  });
  it('stores into the selected sequence, with or without an executor (MA3)', () => {
    expect(run('Store Cue 4', { selectedExecutor: 7, selectedSequence: 5 }).commands).toEqual([{ cmd: 'store_cue', sequence: 5, number: 4 }]);
    const bare = { ...show, executors: [] };
    expect(run('Store Cue 4', { show: bare, selectedSequence: 1 }).commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 4 }]);
  });
  it('selects a sequence with Select Sequence n or Sequence n, executor or not', () => {
    const bare = { ...show, executors: [] };
    expect(run('Select Sequence 1', { show: bare })).toEqual({ commands: [], selectSequence: 1 });
    expect(run('Sequence 1', { show: bare })).toEqual({ commands: [], selectSequence: 1 });
    expect(run('Sel Executor 1', {}).selectExecutor).toBeDefined();
    expect(() => run('Sequence 99')).toThrow('no sequence 99');
    expect(() => run('Select')).toThrow('Select needs');
  });
  it('Go with nothing typed plays a selected sequence on no executor', () => {
    expect(run('Go', { selectedSequence: 1 }).commands).toEqual([{ cmd: 'go', sequence: 1 }]);
  });
  it('asks with the Store options pop-up when the cue exists', () => {
    expect(run('Store Cue 2')).toEqual({ commands: [], storeAsk: { kind: 'cue', sequence: 1, number: 2 } });
    // Store, then a tap on a cue in the Cue sheet (the sheet adds "Sequence n Cue m").
    expect(run('Store Sequence 1 Cue 2').storeAsk).toEqual({ kind: 'cue', sequence: 1, number: 2 });
    expect(run('Store /remove Sequence 1 Cue 2').commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 2, mode: 'remove' }]);
    expect(run('Store Cue 2 /cueonly').storeAsk).toEqual({ kind: 'cue', sequence: 1, number: 2, cueOnly: true });
    expect(run('Store Cue 7 /skiptracked').commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 7, skip_tracked: true }]);
    expect(run('Store Cue 2 /skiptracked').storeAsk).toEqual({ kind: 'cue', sequence: 1, number: 2, skipTracked: true });
    // Store settings (hold Store): defaults for every Store, typed options win.
    const sd = (o: object) => ({ storeDefaults: { ifNotEmpty: 'ask' as const, cueOnly: false, shield: 'off' as const, skipTracked: false, ...o } });
    expect(run('Store Cue 7', sd({ skipTracked: true })).commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 7, skip_tracked: true }]);
    expect(run('Store Cue 7 /noskiptracked', sd({ skipTracked: true })).commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 7 }]);
    expect(run('Store Cue 7', sd({ cueOnly: true, shield: 'above_zero' })).commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 7, cue_only: true, shield: 'above_zero' }]);
    expect(run('Store Cue 2', sd({ ifNotEmpty: 'merge' })).commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 2, mode: 'merge' }]);
    expect(run('Store Cue 2', sd({ skipTracked: true })).storeAsk).toEqual({ kind: 'cue', sequence: 1, number: 2 });
    expect(run('Store Cue 2 /noskiptracked').storeAsk).toEqual({ kind: 'cue', sequence: 1, number: 2, skipTracked: false });
    expect(run('Store Cue 2 /remove /cueonly').commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 2, mode: 'remove', cue_only: true }]);
  });
  it('stores into the cue being edited', () => {
    expect(run('Store Cue', { editing: { sequence: 1, number: 3.5 } }).storeAsk).toEqual({ kind: 'cue', sequence: 1, number: 3.5 });
  });
  it('stores presets with a scope, asking when they exist', () => {
    expect(run('Store Preset 4.7', { storeDefaults: { ifNotEmpty: 'ask', cueOnly: false, shield: 'off', skipTracked: false, presetMode: 'global' } }).commands).toEqual([{ cmd: 'store_preset', preset: '4.7', scope: 'global' }]);
    expect(run('Store Preset 4.7 /universal', { storeDefaults: { ifNotEmpty: 'ask', cueOnly: false, shield: 'off', skipTracked: false, presetMode: 'global' } }).commands).toEqual([{ cmd: 'store_preset', preset: '4.7', scope: 'universal' }]);
    // An existing preset keeps its own mode: the default is not sent.
    expect(run('Store Preset 4.7', { storeDefaults: { source: 'output', ifNotEmpty: 'ask', cueOnly: false, shield: 'off', skipTracked: false } }).commands).toEqual([{ cmd: 'store_preset', preset: '4.7', output: true }]);
    expect(run('Store Preset 4.4', { storeDefaults: { ifNotEmpty: 'merge', cueOnly: false, shield: 'off', skipTracked: false, presetMode: 'global' } }).commands).toEqual([{ cmd: 'store_preset', preset: '4.4', mode: 'merge' }]);
    expect(run('Store Preset 4.7 /universal').commands).toEqual([{ cmd: 'store_preset', preset: '4.7', scope: 'universal' }]);
    expect(run('Store Preset 4.4 /global').storeAsk).toEqual({ kind: 'preset', preset: '4.4', scope: 'global' });
    expect(run('Store Preset 4.4 /overwrite').commands).toEqual([{ cmd: 'store_preset', preset: '4.4', mode: 'overwrite' }]);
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
  it('asks Create second cue or Merge when the executor\'s sequence holds one cue (MA3)', () => {
    const one = { ...show, sequences: [{ ...show.sequences[0], cues: [show.sequences[0].cues[0]] }] };
    expect(run('Store Executor 1', { show: one })).toEqual({ commands: [], storeAsk: { kind: 'cue', sequence: 1, number: 1, second: true } });
    expect(run('Store Sequence 1', { show: one }).storeAsk).toEqual({ kind: 'cue', sequence: 1, number: 1, second: true });
    expect(run('Store Executor 1 /CreateSecondCue', { show: one }).commands).toEqual([{ cmd: 'store_cue', sequence: 1 }]);
    expect(run('Store Executor 1 /c', { show: one }).commands).toEqual([{ cmd: 'store_cue', sequence: 1 }]);
    expect(run('Store Executor 1 /merge', { show: one }).commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 1, mode: 'merge' }]);
    // The pop-up's answer is remembered for that sequence (MA3).
    expect(run('Store Executor 1', { show: one, oneCueChoice: { 1: 'merge' } }).commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 1, mode: 'merge' }]);
    expect(run('Store Executor 1 /c', { show: one, oneCueChoice: { 1: 'merge' } }).commands).toEqual([{ cmd: 'store_cue', sequence: 1 }]);
    // More than one cue: the next whole cue, no question (MA3).
    expect(run('Store Executor 1').commands).toEqual([{ cmd: 'store_cue', sequence: 1 }]);
  });
  it('takes the lowest free sequence number for a new sequence, like MA3', () => {
    const seq = (id: number) => ({ ...show.sequences[0], id });
    const gaps = { ...show, sequences: [seq(1), seq(2), seq(5), seq(9)] };
    expect(run('Store Executor 5', { show: gaps }).commands[0]).toEqual({ cmd: 'store_cue', sequence: 3 });
    expect(run('Store Executor 5', { show: { ...show, sequences: [seq(4)] } }).commands[0]).toEqual({ cmd: 'store_cue', sequence: 1 });
    expect(firstFreeSequence([])).toBe(1);
    expect(firstFreeSequence([seq(3), seq(1), seq(2)])).toBe(4);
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
  it('loads a cue (MA3 Load)', () => {
    expect(run('Load Cue 3.5', { selectedExecutor: 7 }).commands).toEqual([{ cmd: 'load', sequence: 1, number: 3.5 }]);
    expect(run('Load Sequence 1 Cue 2').commands).toEqual([{ cmd: 'load', sequence: 1, number: 2 }]);
    expect(() => run('Load Sequence 1 Cue 99')).toThrow();
  });
  it('stores cues in either word order, or the next cue', () => {
    expect(run('Store Sequence 1 Cue 7').commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 7 }]);
    expect(run('Store Cue 7 Sequence 1').commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 7 }]);
    expect(run('Store Cue', { selectedExecutor: 7 }).commands).toEqual([{ cmd: 'store_cue', sequence: 1 }]);
    expect(run('Store Sequence 2').commands).toEqual([{ cmd: 'store_cue', sequence: 2 }]);
  });
  it('deletes cues with point numbers and ranges', () => {
    // Sequence first (the Cue sheet's Delete + tap) is still the cue, never the sequence.
    expect(run('Delete Sequence 1 Cue 3.5').commands).toEqual([{ cmd: 'edit', op: 'delete_cue', sequence: 1, number: 3.5 }]);
    expect(run('Update Sequence 1 Cue 2').commands).toEqual([{ cmd: 'update', sequence: 1, cue: 2 }]);
    expect(run('Edit Sequence 1 Cue 2').editCue).toEqual({ sequence: 1, number: 2 });
    // Edit Sequence alone: its settings pop-up (MA3 Settings), and it becomes the selected one.
    expect(run('Edit Sequence 1')).toMatchObject({ editSequence: 1, selectSequence: 1 });
    // MA3 OffCue: its fade is the sequence's off fade.
    const off = [{ cmd: 'edit', op: 'update_sequence', id: 1, off_fade: 3 }];
    expect(run('Sequence 1 Cue "OffCue" CueFade 3').commands).toEqual(off);
    expect(run('Sequence 1 Cue "OffCue" Fade 3').commands).toEqual(off);
    expect(run('Set Sequence 1 Property "OffFade" 3').commands).toEqual(off);
    expect(run('Edit Sequence 1').editCue).toBeUndefined();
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
  it('labels executors, cues and fixtures as MA3 does', () => {
    expect(run('Label Executor 1.1 Intro').commands).toEqual([{ cmd: 'edit', op: 'rename', pool: 'sequence', id: 1, name: 'Intro' }]);
    expect(() => run('Label Executor 2.3 X')).toThrow('holds no sequence');
    expect(run('Label Cue 2 Verse').commands).toEqual([{ cmd: 'edit', op: 'update_cue', sequence: 1, number: 2, name: 'Verse' }]);
    expect(run('Label Sequence 1 Cue 3.5 "Drop"').commands).toEqual([{ cmd: 'edit', op: 'update_cue', sequence: 1, number: 3.5, name: 'Drop' }]);
    expect(() => run('Label Cue 9 X')).toThrow('no such cue');
    expect(run('Label Fixture 2 Spot').commands[0]).toMatchObject({ op: 'put_fixture', fixture: { id: 2, name: 'Spot', fixture_type: 't' } });
    expect(run('Label Fixture 1 Thru 3 "Spot 1"').commands.map((c) => (c.fixture as { name: string }).name)).toEqual(['Spot 1', 'Spot 2', 'Spot 3']);
    expect(numberedNames('Wash', 2)).toEqual(['Wash', 'Wash']);
    // Sequence then a name that starts with Cue but no number stays a name.
    expect(run('Label Sequence 1 Cue sheet').commands[0]).toMatchObject({ op: 'rename', pool: 'sequence', name: 'Cue sheet' });
  });
  it('takes Layout as an object (MA3 Layouts pool)', () => {
    expect(run('Layout 2').pool).toEqual({ kind: 'layout', op: 'call', id: 2 });
    expect(run('Lay 2').pool).toEqual({ kind: 'layout', op: 'call', id: 2 });
    expect(run('Store Layout 3 "Stage"').pool).toEqual({ kind: 'layout', op: 'store', id: 3, name: 'Stage' });
    expect(run('Delete Layout 1 Thru 2').pool).toEqual({ kind: 'layout', op: 'delete', ids: [1, 2] });
    expect(run('Label Layout 2 Front truss').pool).toEqual({ kind: 'layout', op: 'label', id: 2, name: 'Front truss' });
    expect(currentName(ctx({ show: { ...show, ui: { layouts: [{ id: 2, name: 'Stage', items: [] }] } } }), 'Layout 2')).toBe('Stage');
  });
  it('finds the current name for the Label pop-up', () => {
    const c = ctx();
    expect(currentName(c, 'Group 2')).toBe('Pars');
    expect(currentName(c, 'Executor 1.1')).toBe('Main');
    expect(currentName(c, 'Fixture 11')).toBe('F11');
    expect(currentName(c, 'Sequence 1 Cue 2')).toBe('');
    expect(currentName(c, 'Macro 3')).toBeUndefined();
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
    const pv = (t: string) => plan(parse(t), ctx).pool;
    expect(pv('View 3')).toEqual({ kind: 'view', op: 'call', id: 3 });
    expect(pv('Store View 5 "Busk"')).toEqual({ kind: 'view', op: 'store', id: 5, name: 'Busk' });
    expect(pv('Store View')).toEqual({ kind: 'view', op: 'store' });
    expect(pv('Delete View 2 Thru 4')).toEqual({ kind: 'view', op: 'delete', ids: [2, 3, 4] });
    expect(pv('Label View 2 "Cues"')).toEqual({ kind: 'view', op: 'label', id: 2, name: 'Cues' });
    expect(v('Assign View 2 At ViewButton 1.4')).toEqual({ op: 'assign', id: 2, screen: 1, button: 4 });
    expect(v('Assign View 2 At ViewButton 6')).toEqual({ op: 'assign', id: 2, button: 6 });
  });
  it('Move / Copy ViewButton moves the view to another button', () => {
    expect(v('Move ViewButton 1.3 At 1.5')).toEqual({ op: 'moveButton', from: { screen: 1, button: 3 }, to: { screen: 1, button: 5 } });
    expect(v('Move ViewButton 3 At ViewButton 2.5')).toEqual({ op: 'moveButton', from: { button: 3 }, to: { screen: 2, button: 5 } });
    expect(v('Copy ViewButton 1.3 At 7')).toEqual({ op: 'copyButton', from: { screen: 1, button: 3 }, to: { button: 7 } });
    expect(() => plan(parse('Move ViewButton 1.3'), ctx)).toThrow(/At/);
  });
  it('MA3 Lock / Unlock / Edit View', () => {
    expect(v('Lock View 3')).toEqual({ op: 'lock', ids: [3], lock: true });
    expect(v('Unlock View 2 Thru 3')).toEqual({ op: 'lock', ids: [2, 3], lock: false });
    expect(plan(parse('Edit View 4'), ctx).pool).toEqual({ kind: 'view', op: 'edit', id: 4 });
    expect(() => plan(parse('Lock Group 1'), ctx)).toThrow(/views/);
  });
  it('Lock / Unlock presets by address, also a range', () => {
    expect(run('Lock Preset 4.4').commands).toEqual([{ cmd: 'edit', op: 'lock', pool: 'preset', id: 4, lock: true }]);
    expect(run('Unlock Preset 1 Thru 5', { presetKind: 'beam' }).commands).toEqual([{ cmd: 'edit', op: 'lock', pool: 'preset', id: 9, lock: false }]);
    expect(() => run('Lock Preset 4.99')).toThrow(/no preset/);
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

describe('fans and macros', () => {
  it('At 0 Thru 100 fans', () => {
    expect(run('Fixture 1 Thru 3 At 0 Thru 100').commands).toEqual([
      { cmd: 'select', fixtures: [1, 2, 3], mode: 'add' },
      { cmd: 'fan_attribute', attribute: 'Dimmer', from: 0, to: 1 },
    ]);
    expect(run('At Full Thru 0').commands).toEqual([{ cmd: 'fan_attribute', attribute: 'Dimmer', from: 1, to: 0 }]);
  });
  it('executors exist only on surfaces', () => {
    const surf = { ...show, ui: { ...(show as { ui?: object }).ui, controllers: [{ id: 'faders', name: 'Faders', number: 1, device: '', touch: true, sections: [],
      ctls: [{ id: 'f0', kind: 'fader', x: 0, y: 0 }, { id: 'k0', kind: 'key', x: 0, y: 1 }] }] } } as never;
    expect(run('Assign Sequence 1 At Executor 1.101', { show: surf }).commands[0]).toMatchObject({ op: 'assign', slot: 101 });
    expect(() => run('Assign Sequence 1 At Executor 1.102', { show: surf })).toThrow(/no surface/);
  });
  it('copy and move executors; the key goes along', () => {
    const btn = { ...show, executors: [...show.executors, { id: 30, page: 1, slot: 101, assignment: { sequence: 1 }, fader: 'master', keys: ['temp'] }] } as never;
    for (const t of ['Move Executor 1.101 Executor 1.3', 'Move Executor 1.101 At Executor 1.3', 'Move Executor 101 At 3']) {
      expect(run(t, { show: btn }).commands[0]).toEqual({ cmd: 'edit_batch', edits: [
        { op: 'assign', page: 1, slot: 3, assignment: { sequence: 1 }, fader: 'master', keys: ['temp'] },
        { op: 'clear_slot', page: 1, slot: 101 }] });
    }
    // Same kind keeps the keys; Copy leaves the source.
    expect(run('Copy Executor 1.101 At 2.110', { show: btn }).commands[0]).toEqual({ cmd: 'edit_batch', edits: [
      { op: 'assign', page: 2, slot: 110, assignment: { sequence: 1 }, fader: 'master', keys: ['temp'] }] });
    expect(run('Move Executor 1.101 At 1.1', { show: btn }).copyAsk).toEqual({ target: 'Executor 1.1', options: ['swap'] });
    expect(() => run('Move Executor 1.101', { show: btn })).toThrow(/At Executor/);
  });

  it('macro commands', () => {
    expect(run('Macro 3').pool).toEqual({ kind: 'macro', op: 'call', id: 3 });
    expect(run('Store Macro 4').pool).toEqual({ kind: 'macro', op: 'store', id: 4 });
    expect(run('Edit Macro 4').pool).toEqual({ kind: 'macro', op: 'edit', id: 4 });
    expect(run('Edit Executor 1').editExecutor).toBe(7);
    expect(run('Assign Sequence 1 At Executor 2.109').commands[0]).toMatchObject({ op: 'assign', page: 2, slot: 109 });
    expect(run('Delete Macro 1 Thru 2').pool).toEqual({ kind: 'macro', op: 'delete', ids: [1, 2] });
    expect(run('Label Macro 2 "Blue"').pool).toEqual({ kind: 'macro', op: 'label', id: 2, name: 'Blue' });
    expect(run('Label Group 2 Full stage').commands[0].name).toBe('Full stage');
    expect(run('Label Group 2 T bar').commands[0].name).toBe('T bar');
    expect(run('Label Group 2 MA wash').commands).toEqual([{ cmd: 'edit', op: 'rename', pool: 'group', id: 2, name: 'MA wash' }]);
  });
});

describe('cue editing and programmer modes', () => {
  it('edits, copies, moves and updates cues', () => {
    expect(run('Edit Cue 2').editCue).toEqual({ sequence: 1, number: 2 });
    expect(() => run('Edit Cue 9')).toThrow('no cue 9');
    expect(run('Copy Cue 2 At 5').commands).toEqual([{ cmd: 'edit', op: 'copy_cue', sequence: 1, number: 2, to: 5 }]);
    // Onto an existing cue: ask, or merge/overwrite with the option (MA3).
    expect(run('Copy Cue 2 At 1')).toEqual({ commands: [], copyAsk: { target: 'Cue 1', options: ['merge', 'overwrite'] } });
    expect(run('Copy Cue 2 At 1 /Merge').commands).toEqual([{ cmd: 'edit', op: 'copy_cue', sequence: 1, number: 2, to: 1, mode: 'merge' }]);
    expect(run('Copy Cue 2 At Cue 1 /overwrite').commands).toEqual([{ cmd: 'edit', op: 'copy_cue', sequence: 1, number: 2, to: 1, mode: 'overwrite' }]);
    expect(run('Move Cue 3.5 At 4').commands).toEqual([{ cmd: 'edit', op: 'renumber_cue', sequence: 1, number: 3.5, to: 4 }]);
    // Ranges keep their spacing; moving up runs from the last cue down (MA3).
    const rn = (n: number, to: number) => ({ op: 'renumber_cue', sequence: 1, number: n, to });
    const nums = show.sequences[0].cues.map((c) => c.number).sort((a, b) => a - b);
    expect(run(`Move Cue ${nums[0]} Thru At ${nums[0] + 1}`).commands).toEqual([{ cmd: 'edit_batch', edits: [...nums].reverse().map((n) => rn(n, n + 1)) }]);
    expect(run(`Move Cue ${nums[0]} Thru ${nums[nums.length - 1]} At ${nums[0] + 10}`).commands).toEqual([{ cmd: 'edit_batch', edits: [...nums].reverse().map((n) => rn(n, n + 10)) }]);
    expect(run(`Move Cue ${nums[0]} Thru At 0.5`).commands).toEqual([{ cmd: 'edit_batch', edits: nums.map((n) => rn(n, Math.round((n - nums[0] + 0.5) * 1000) / 1000)) }]);
    expect(() => run(`Move Cue ${nums[1]} Thru At ${nums[0]}`)).toThrow('in the way');
    expect(run('Update Cue 2').commands).toEqual([{ cmd: 'update', sequence: 1, cue: 2 }]);
  });
  it('copies and moves cues across sequences (MA3 Copy Cue)', () => {
    const cue = (number: number) => ({ number, name: '', fade: 0, delay: 0, trigger: { kind: 'go' as const }, lines: [] });
    const two: Show = { ...show, sequences: [show.sequences[0], { ...show.sequences[0], id: 2, name: 'B', cues: [1, 12].map(cue) }] };
    const r2 = (text: string) => plan(parse(text), ctx({ show: two }));
    const cc = (number: number, to: number, extra = {}) => ({ op: 'copy_cue', sequence: 1, number, to, to_sequence: 2, ...extra });
    // Moriz's line: open Thru onto a taken cue 1 asks, then merges; the rest fit before cue 12.
    expect(r2('Copy Sequence 1 Cue 1 Thru At Sequence 2 Cue 1')).toEqual({ commands: [], copyAsk: { target: 'Sequence 2 Cue 1', options: ['merge', 'overwrite'] } });
    expect(r2('Copy Sequence 1 Cue 1 Thru At Sequence 2 Cue 1 /Merge').commands).toEqual([{ cmd: 'edit_batch', edits: [cc(2, 2), cc(3.5, 3.5), cc(1, 1, { mode: 'merge' })] }]);
    // Spacing kept; squeezed by tens before the next cue (MA3: 11, 11.1, 11.3 style).
    expect(r2('Copy Cue 1 Thru 3.5 At Sequence 2 Cue 5').commands).toEqual([{ cmd: 'edit_batch', edits: [cc(1, 5), cc(2, 6), cc(3.5, 7.5)] }]);
    expect(r2('Copy Cue 1 Thru 3.5 At Sequence 2 Cue 10').commands).toEqual([{ cmd: 'edit_batch', edits: [cc(1, 10), cc(2, 10.1), cc(3.5, 10.25)] }]);
    // + lists out of order and reversed ranges: whole steps.
    expect(r2('Copy Cue 3.5 + 1 At Sequence 2 Cue 20').commands).toEqual([{ cmd: 'edit_batch', edits: [cc(3.5, 20), cc(1, 21)] }]);
    expect(r2('Copy Cue 3.5 Thru 1 At Sequence 2 Cue 20').commands).toEqual([{ cmd: 'edit_batch', edits: [cc(1, 20), cc(2, 21), cc(3.5, 22)] }]);
    // At Sequence n alone keeps the numbers; At Cue n Sequence m works too.
    expect(r2('Copy Cue 2 At Sequence 2').commands).toEqual([{ cmd: 'edit', ...cc(2, 2) }]);
    expect(r2('Copy Cue 2 At Cue 30 Sequence 2').commands).toEqual([{ cmd: 'edit', ...cc(2, 30) }]);
    // Same sequence ranges copy too.
    expect(r2('Copy Cue 1 Thru 2 At 5').commands).toEqual([{ cmd: 'edit_batch', edits: [
      { op: 'copy_cue', sequence: 1, number: 1, to: 5 }, { op: 'copy_cue', sequence: 1, number: 2, to: 6 }] }]);
    // Move to another sequence = copy there, delete here; a taken cue is an error.
    expect(r2('Move Cue 2 Thru 3.5 At Sequence 2 Cue 4').commands).toEqual([{ cmd: 'edit_batch', edits: [
      cc(2, 4), cc(3.5, 5.5), { op: 'delete_cue', sequence: 1, number: 2 }, { op: 'delete_cue', sequence: 1, number: 3.5 }] }]);
    expect(() => r2('Move Cue 1 At Sequence 2')).toThrow('taken');
    expect(() => r2('Copy Cue 1 Thru 3.5 At Sequence 2 Cue 11.999')).toThrow('do not fit');
    expect(() => r2('Copy Cue 1 At Sequence 9 Cue 1')).toThrow('no sequence 9');
  });
  it('toggles Blind, Highlight and Freeze', () => {
    expect(run('Blind').commands).toEqual([{ cmd: 'blind', on: true }]);
    expect(run('Blind', { modes: { blind: true } }).commands).toEqual([{ cmd: 'blind', on: false }]);
    expect(run('Highlight').commands).toEqual([{ cmd: 'highlight', on: true }]);
    expect(run('Freeze').commands).toEqual([{ cmd: 'freeze', on: true }]);
  });
  it('previews a cue and sets programmer time', () => {
    expect(run('Preview Cue 2').commands).toEqual([{ cmd: 'preview', sequence: 1, cue: 2 }]);
    expect(run('Preview', { modes: { preview: true } }).commands).toEqual([{ cmd: 'preview', sequence: null }]);
    expect(run('ProgTime 2.5').commands).toEqual([{ cmd: 'programmer_fade', seconds: 2.5 }]);
    expect(run('ProgTime').commands).toEqual([{ cmd: 'programmer_fade', seconds: 0 }]);
  });
});

describe('programming depth', () => {
  const typed: Show = {
    ...show,
    fixture_types: [{ id: 't', manufacturer: '', name: 'T', modes: [{ name: 'm', footprint: 3, channels: [
      { attribute: 'Dimmer', offset: 0, default: 0 }, { attribute: 'Pan', offset: 1, default: 0.5 }, { attribute: 'Tilt', offset: 2, default: 0.5 }] }] }],
    sequences: [{ ...show.sequences[0], tracking: true }],
  };
  const r = (text: string, o: Partial<Context> = {}) => plan(parse(text), ctx({ show: typed, ...o }));

  it('Attribute "Pan" At 50 sets that attribute, any case', () => {
    expect(r('Fixture 1 Attribute "pan" At 50').commands).toEqual([
      { cmd: 'select', fixtures: [1], mode: 'add' }, { cmd: 'set_attribute', attribute: 'Pan', value: 0.5 }]);
    expect(r('Attribute Tilt At 0 Thru 100').commands).toEqual([{ cmd: 'fan_attribute', attribute: 'Tilt', from: 0, to: 1 }]);
    expect(() => r('Attribute "Zoom" At 50')).toThrow(/no attribute/);
  });
  it('Release, At Release and Attribute … At Release', () => {
    expect(r('Release').commands).toEqual([{ cmd: 'release', attributes: [] }]);
    expect(r('Fixture 2 Release').commands).toEqual([{ cmd: 'select', fixtures: [2], mode: 'add' }, { cmd: 'release', attributes: [] }]);
    expect(r('Attribute "Pan" At Release').commands).toEqual([{ cmd: 'release', attributes: ['Pan'] }]);
  });
  it('Invert and Align', () => {
    expect(r('Invert').commands).toEqual([{ cmd: 'invert' }]);
    expect(r('Group 1 Invert').commands).toEqual([{ cmd: 'select_group', group: 1, mode: 'add' }, { cmd: 'invert' }]);
    const m = { ...NO_MATRICKS, align: 'rise' as const };
    expect(r('Align', { matricks: m }).commands).toEqual([{ cmd: 'set_matricks', matricks: { ...m, align: 'fall' } }]);
    expect(r('Align ><', { matricks: m }).commands).toEqual([{ cmd: 'set_matricks', matricks: { ...m, align: 'edges' } }]);
    expect(r('Align off', { matricks: m }).commands[0]).toMatchObject({ matricks: { align: 'off' } });
    // MA3 `/` fan (Moriz's Align hunt, 9 Dec).
    expect(r('Align /', { matricks: m }).commands[0]).toMatchObject({ matricks: { align: 'fan' } });
    expect(r('Align', { matricks: { ...m, align: 'off' } }).commands[0]).toMatchObject({ matricks: { align: 'fan' } });
  });
  it('AlignTransition by name, number, Next and Previous', () => {
    const m = { ...NO_MATRICKS, align: 'rise' as const };
    const to = (t: string, from: 'linear' | 'slow' | 'fast' = 'linear') => r(t, { matricks: { ...m, align_transition: from } }).commands;
    expect(to('AlignTransition "Sinus"')).toEqual([{ cmd: 'set_matricks', matricks: { ...m, align_transition: 'sinus' } }]);
    expect(to('Alignt 3')[0]).toMatchObject({ matricks: { align: 'rise', align_transition: 'fast' } });
    expect(to('AlignTransition Slow')[0]).toMatchObject({ matricks: { align_transition: 'slow' } });
    expect(to('AlignTransition Next', 'fast')[0]).toMatchObject({ matricks: { align_transition: 'linear' } });
    expect(to('AlignTransition Previous', 'slow')[0]).toMatchObject({ matricks: { align_transition: 'sinus' } });
    expect(() => to('AlignTransition "Curvy"')).toThrow(/no align transition/);
    // Align itself keeps the transition.
    expect(r('Align <', { matricks: { ...m, align_transition: 'slow' } }).commands[0]).toMatchObject({ matricks: { align: 'rise', align_transition: 'slow' } });
  });
  it('If narrows a selection', () => {
    expect(r('Fixture 1 Thru 12 If Group 1').commands).toEqual([{ cmd: 'select', fixtures: [1, 2, 3], mode: 'add' }]);
    expect(r('If Group 2', { selection: [1, 11, 12] }).commands).toEqual([{ cmd: 'select', fixtures: [11, 12], mode: 'replace' }]);
    expect(r('Group 1 If 2 Thru 5 At 50').commands).toEqual([
      { cmd: 'select', fixtures: [2, 3], mode: 'add' }, { cmd: 'set_attribute', attribute: 'Dimmer', value: 0.5 }]);
    expect(() => r('If Group 2', { selection: [1] })).toThrow(/no fixtures/);
  });
  it('Fade and Delay, with fans', () => {
    expect(r('Fade 3').commands).toEqual([{ cmd: 'programmer_timing', from: 3 }]);
    expect(r('Delay 0 Thru 2').commands).toEqual([{ cmd: 'programmer_timing', delay: true, from: 0, to: 2 }]);
    expect(r('Fixture 1 Thru 3 At 100 Fade 2').commands).toEqual([
      { cmd: 'select', fixtures: [1, 2, 3], mode: 'add' }, { cmd: 'set_attribute', attribute: 'Dimmer', value: 1 },
      { cmd: 'programmer_timing', from: 2 }]);
    expect(r('Fade').commands).toEqual([{ cmd: 'programmer_timing' }]);
  });
  it('Phase per fixture (MA3 Change Phase)', () => {
    expect(r('Phase 0 Thru 270').commands).toEqual([{ cmd: 'phaser_phase', op: { spread: { from: 0, to: 270 } } }]);
    expect(r('Fixture 1 Thru 3 Phase 90').commands).toEqual([
      { cmd: 'select', fixtures: [1, 2, 3], mode: 'add' }, { cmd: 'phaser_phase', op: { spread: { from: 90, to: 90 } } }]);
    expect(r('Phase Reset').commands).toEqual([{ cmd: 'phaser_phase', op: 'reset' }]);
    expect(() => r('Phase')).toThrow(/degrees/);
  });
  it('Cook cues and sequences (MA3 recipes)', () => {
    expect(r('Cook Cue 2').commands).toEqual([{ cmd: 'edit', op: 'cook', sequence: 1, number: 2 }]);
    expect(r('Cook Sequence 1').commands).toEqual([{ cmd: 'edit', op: 'cook', sequence: 1 }]);
    expect(() => r('Cook')).toThrow();
  });
  it('Block and Unblock cues (tracking only)', () => {
    expect(r('Block Cue 2').commands).toEqual([{ cmd: 'edit', op: 'block_cue', sequence: 1, number: 2 }]);
    expect(r('Unblock Cue 1 Thru 2').commands).toEqual([
      { cmd: 'edit', op: 'unblock_cue', sequence: 1, number: 1 }, { cmd: 'edit', op: 'unblock_cue', sequence: 1, number: 2 }]);
    expect(() => run('Block Cue 2')).toThrow(/does not track/);
  });
  it('Set Cue … Property: Assert, Release, Break (MA3)', () => {
    expect(r('Set Cue 2 Property "Assert" "X-Assert"').commands).toEqual([{ cmd: 'edit', op: 'update_cue', sequence: 1, number: 2, assert: 'x_assert' }]);
    expect(r('Set Cue 1 Thru 2 Property Release Yes').commands).toEqual([
      { cmd: 'edit', op: 'update_cue', sequence: 1, number: 1, release: true }, { cmd: 'edit', op: 'update_cue', sequence: 1, number: 2, release: true }]);
    expect(r('Set Sequence 1 Cue 2 "Break" "Position + Color"').commands).toEqual([{ cmd: 'edit', op: 'update_cue', sequence: 1, number: 2, break: ['position', 'color'] }]);
    expect(r('Set Cue 2 Property Break All').commands[0]).toMatchObject({ break: [] });
    expect(r('Set Cue 2 Property Break None').commands[0]).toMatchObject({ break: null });
    expect(() => r('Set Cue 2 Property Assert Maybe')).toThrow(/None, Assert or X-Assert/);
    expect(() => run('Set Cue 2 Property Assert Assert')).toThrow(/does not track/);
  });
  it('Set Sequence … Property', () => {
    expect(run('Set Sequence 1 Property "OffWhenOverridden" "On"').commands).toEqual([{ cmd: 'edit', op: 'update_sequence', id: 1, off_when_overridden: true }]);
    expect(run('Set Sequence 1 Property Tracking').commands).toEqual([{ cmd: 'edit', op: 'update_sequence', id: 1, tracking: true }]);
    expect(run('Set Sequence 1 "Priority" High').commands).toEqual([{ cmd: 'edit', op: 'update_sequence', id: 1, priority: 'high' }]);
    expect(() => run('Set Sequence 1 Property Colour Red')).toThrow(/knows/);
  });
  it('store filters', () => {
    expect(r('Store Cue 9 /color /position').commands).toEqual([{ cmd: 'store_cue', sequence: 1, number: 9, filter: ['color', 'position'] }]);
    expect(r('Store Cue 2 /dimmer').storeAsk).toEqual({ kind: 'cue', sequence: 1, number: 2, filter: ['dimmer'] });
  });
});

describe('executor pages', () => {
  const paged: Show = {
    ...show,
    pages: [{ number: 2, name: 'Band' }],
    executors: [...show.executors, { id: 9, page: 1, slot: 5, assignment: 'grand_master', fader: 'master', fixed: true }],
  };
  const r = (text: string, o: Partial<Context> = {}) => plan(parse(text), ctx({ show: paged, ...o }));
  it('changes page by number, name and step', () => {
    expect(r('Page 2').commands).toEqual([{ cmd: 'page', page: 2 }]);
    expect(r('Page "band"').commands).toEqual([{ cmd: 'page', page: 2 }]);
    expect(r('Page +', { page: 4 }).commands).toEqual([{ cmd: 'page', page: 5 }]);
    expect(r('Page -', { page: 1 }).commands).toEqual([{ cmd: 'page', page: 1 }]);
    expect(() => r('Page "Nope"')).toThrow(/no page called/);
    expect(() => r('Page 0')).toThrow(/page must be/);
  });
  it('labels, stores, copies, moves and deletes pages', () => {
    expect(r('Label Page 3 "Encore"').commands).toEqual([{ cmd: 'edit', op: 'label_page', page: 3, name: 'Encore' }]);
    expect(r('Store Page 4').commands).toEqual([{ cmd: 'edit', op: 'label_page', page: 4, name: '' }]);
    expect(r('Copy Page 1 At 3').commands).toEqual([{ cmd: 'edit', op: 'copy_page', from: 1, to: 3 }]);
    expect(r('Move Page 2 At Page 6').commands).toEqual([{ cmd: 'edit', op: 'move_page', from: 2, to: 6 }]);
    expect(r('Delete Page 2').commands).toEqual([{ cmd: 'edit', op: 'delete_page', page: 2 }]);
  });
  it('Fix toggles executors, and Fixture keeps Fi / F', () => {
    expect(r('Fix Executor 1').commands).toEqual([{ cmd: 'edit', op: 'fix_executor', page: 1, slot: 1 }]);
    expect(r('Fix Executor 1.1 Thru 1.5 /on').commands).toEqual([
      { cmd: 'edit', op: 'fix_executor', page: 1, slot: 1, on: true }, { cmd: 'edit', op: 'fix_executor', page: 1, slot: 5, on: true }]);
    expect(r('Fi 1').commands).toEqual([{ cmd: 'select', fixtures: [1], mode: 'add' }]);
  });
  it('a fixed executor answers to its slot on every page', () => {
    // On page 2, Executor 5 is page 1's fixed grand master.
    expect(r('Fix Executor 5', { page: 2 }).commands).toEqual([{ cmd: 'edit', op: 'fix_executor', page: 1, slot: 5 }]);
    expect(r('Executor 5', { page: 7 }).selectExecutor).toBe(9);
  });
});

describe('Copy and Move of pool objects (Swipey Copy / Move)', () => {
  it('groups and sequences go to the engine by id', () => {
    expect(run('Copy Group 1 At Group 5').commands).toEqual([{ cmd: 'edit', op: 'copy_pool_item', pool: 'group', from: 1, to: 5 }]);
    expect(run('Move Group 2 At 7').commands).toEqual([{ cmd: 'edit', op: 'move_pool_item', pool: 'group', from: 2, to: 7 }]);
    expect(run('Move Sequence 1 At Sequence 3').commands).toEqual([{ cmd: 'edit', op: 'move_pool_item', pool: 'sequence', from: 1, to: 3 }]);
    expect(() => run('Copy Group 1')).toThrow(/Copy Group <n> At <n>/);
  });
  it('a preset is named by address and moves within its pool', () => {
    expect(run('Move Preset 4.4 At Preset 4.9').commands).toEqual([{ cmd: 'edit', op: 'move_pool_item', pool: 'preset', from: 4, to: 9 }]);
    expect(run('Copy Preset 5.2 At 6').commands).toEqual([{ cmd: 'edit', op: 'copy_pool_item', pool: 'preset', from: 9, to: 6 }]);
    expect(() => run('Move Preset 4.4 At Preset 5.1')).toThrow(/stays in its pool/);
    expect(() => run('Move Preset 4.8 At 9')).toThrow(/no preset/);
    expect(run('Copy Preset 4.4 At 4.12').commands).toEqual([{ cmd: 'edit', op: 'copy_pool_item', pool: 'preset', from: 4, to: 12 }]);
    expect(run('Move Preset 4.4 At 4.10').commands).toEqual([{ cmd: 'edit', op: 'move_pool_item', pool: 'preset', from: 4, to: 10 }]);
    expect(() => run('Move Preset 4.4 At 5.1')).toThrow(/stays in its pool/);
  });
  it('views and macros stay on the screen side', () => {
    expect(run('Move View 2 At View 6').pool).toEqual({ kind: 'view', op: 'move', id: 2, to: 6 });
    expect(run('Copy Macro 1 At 3').pool).toEqual({ kind: 'macro', op: 'copy', id: 1, to: 3 });
  });
});

describe('Copy … /Into (Layout busking)', () => {
  it('goes to the engine as copy_into, presets by id', () => {
    expect(run('Copy Group 1 At 2 /Into').commands).toEqual([{ cmd: 'edit', op: 'copy_into', pool: 'group', from: 1, to: 2 }]);
    expect(run('Copy Preset 4.4 At 5.2 /Into').commands).toEqual([{ cmd: 'edit', op: 'copy_into', pool: 'preset', from: 4, to: 9 }]);
    expect(run('Copy MAtricks 4 At 20 /Into').commands).toEqual([{ cmd: 'edit', op: 'copy_into', pool: 'matricks', from: 4, to: 20 }]);
    expect(() => run('Copy Preset 4.4 At 7.7 /Into')).toThrow(/no preset 7.7/);
  });
});

describe('Copy / Move several pool objects (MA3 Thru, +)', () => {
  const g = (from: number, to: number, mode?: string) => ({ op: 'copy_pool_item', pool: 'group', from, to, ...(mode ? { mode } : {}) });
  const mv = (from: number, to: number) => ({ op: 'move_pool_item', pool: 'group', from, to });
  it('groups: Thru, + lists, open Thru keep spacing', () => {
    expect(run('Copy Group 1 Thru 2 At 10').commands).toEqual([{ cmd: 'edit_batch', edits: [g(2, 11), g(1, 10)] }]);
    expect(run('Copy Group 1 + 2 At Group 10').commands).toEqual([{ cmd: 'edit_batch', edits: [g(2, 11), g(1, 10)] }]);
    expect(run('Move Group 1 Thru At 5')).toEqual({ commands: [{ cmd: 'edit_batch', edits: [mv(1, 5), mv(2, 6)] }], follow: { kind: 'group', moves: [['1', '5'], ['2', '6']] } });
  });
  it('Copy onto taken slots asks once; Move shifts', () => {
    expect(run('Copy Group 1 Thru 2 At 2')).toEqual({ commands: [], copyAsk: { target: 'Group 2', options: ['merge', 'overwrite'] } });
    expect(run('Copy Group 1 Thru 2 At 2 /Overwrite').commands).toEqual([{ cmd: 'edit_batch', edits: [g(2, 3), g(1, 2, 'overwrite')] }]);
    expect(run('Move Group 1 Thru 2 At 2').follow).toEqual({ kind: 'group', moves: [['2', '3'], ['1', '2']] });
    expect(() => run('Move Group 3 + 4 At 5')).toThrow(/no Group 3/);
  });
  it('presets stay in one pool', () => {
    const many = { ...show, presets: [1, 2, 3, 4, 5].map((n) => ({ id: 20 + n, name: `C${n}`, kind: 'color', number: n })) } as never;
    expect(run('Move Preset 4.1 Thru 4.3 At 4.11', { show: many })).toEqual({ commands: [{ cmd: 'edit_batch', edits: [
      { op: 'move_pool_item', pool: 'preset', from: 21, to: 11 }, { op: 'move_pool_item', pool: 'preset', from: 22, to: 12 }, { op: 'move_pool_item', pool: 'preset', from: 23, to: 13 }] }],
    follow: { kind: 'preset', moves: [['4.1', '4.11'], ['4.2', '4.12'], ['4.3', '4.13']] } });
    expect(run('Move Preset 4.4 Thru At 4.20', { show: many }).follow?.moves).toEqual([['4.4', '4.20'], ['4.5', '4.21']]);
    expect(run('Copy Preset 4.1 + 4.3 At Preset 4.10', { show: many }).commands[0]).toEqual({ cmd: 'edit_batch', edits: [
      { op: 'copy_pool_item', pool: 'preset', from: 23, to: 12 }, { op: 'copy_pool_item', pool: 'preset', from: 21, to: 10 }] });
    expect(run('Copy Preset 4.1 Thru 4.2 At 4.5', { show: many }).copyAsk?.target).toBe('Preset 4.5');
    expect(() => run('Move Preset 4.1 + 5.2 At 4.9', { show: many })).toThrow(/one pool/);
    expect(() => run('Move Preset 4.1 Thru 4.2 At 5.9', { show: many })).toThrow(/stays in its pool/);
  });
  it('views and macros go to the screen with every id', () => {
    const pools = { view: [{ id: 1 }, { id: 2 }, { id: 3 }] };
    expect(run('Move View 1 Thru 2 At 6', { pools }).pool).toEqual({ kind: 'view', op: 'move', id: 1, to: 6, ids: [1, 2] });
    expect(run('Copy View 1 + 3 At 2', { pools }).copyAsk).toEqual({ target: 'View 2', options: ['overwrite'] });
  });
});

describe('Copy / Move onto a taken slot (MA3)', () => {
  it('Copy asks Merge or Overwrite, and runs with the option', () => {
    expect(run('Copy Group 1 At Group 2')).toEqual({ commands: [], copyAsk: { target: 'Group 2', options: ['merge', 'overwrite'] } });
    expect(run('Copy Group 1 At Group 2 /Merge').commands).toEqual([{ cmd: 'edit', op: 'copy_pool_item', pool: 'group', from: 1, to: 2, mode: 'merge' }]);
    const two = { ...show, presets: [...show.presets, { id: 10, name: 'Blue', kind: 'color', number: 1 }] } as never;
    expect(run('Copy Preset 4.1 At 4.4', { show: two }).copyAsk?.target).toBe('Preset 4.4');
    expect(run('Move Preset 4.1 At 4.4', { show: two }).commands).toEqual([{ cmd: 'edit_batch', edits: [
      { op: 'move_pool_item', pool: 'preset', from: 4, to: 5 }, { op: 'move_pool_item', pool: 'preset', from: 10, to: 4 }] }]);
    expect(run('Copy Preset 5.2 At Preset 5.2').commands).toEqual([{ cmd: 'edit', op: 'copy_pool_item', pool: 'preset', from: 9, to: 2 }]);
    expect(run('Copy View 1 At 2', { pools: { view: [{ id: 1 }, { id: 2 }] } }).copyAsk).toEqual({ target: 'View 2', options: ['overwrite'] });
    expect(run('Copy View 1 At 2 /overwrite', { pools: { view: [{ id: 1 }, { id: 2 }] } }).pool).toEqual({ kind: 'view', op: 'copy', id: 1, to: 2, overwrite: true });
    expect(() => run('Copy Group 1 At 2 /swap')).toThrow(/use \/merge or \/overwrite/);
  });
  it('Move shifts what is there one slot on', () => {
    expect(shiftMoves([1, 2, 3], 1, 2, 4)).toEqual([[3, 4], [2, 3], [1, 2]]);
    expect(shiftMoves([1, 2, 3, 5], 5, 2, 6)).toEqual([[3, 4], [2, 3], [5, 2]]);
    expect(shiftMoves([2, 3, 4, 5], 5, 2, 6)).toEqual([[5, 6], [4, 5], [3, 4], [2, 3], [6, 2]]);
    expect(shiftMoves([1, 4], 1, 2, 5)).toEqual([[1, 2]]);
    const mv = (from: number, to: number) => ({ op: 'move_pool_item', pool: 'group', from, to });
    expect(run('Move Group 2 At Group 1').commands).toEqual([{ cmd: 'edit_batch', edits: [mv(2, 3), mv(1, 2), mv(3, 1)] }]);
  });
  it('executors: Copy overwrites, Move swaps', () => {
    expect(run('Copy Executor 1.1 At Executor 2.3').copyAsk).toEqual({ target: 'Executor 2.3', options: ['overwrite'] });
    expect(run('Move Executor 1.1 At Executor 2.3').copyAsk).toEqual({ target: 'Executor 2.3', options: ['swap'] });
    const sw = run('Move Executor 1.1 At Executor 2.3 /swap').commands[0] as unknown as { edits: { page: number; slot: number; assignment: unknown }[] };
    expect(sw.edits.map((e) => [e.page, e.slot, e.assignment])).toEqual([[2, 3, { sequence: 1 }], [1, 1, 'grand_master']]);
  });
});

describe('Stomp (MA3)', () => {
  it('stops phasers on the selection, on named fixtures or on a feature group', () => {
    expect(run('Stomp').commands).toEqual([{ cmd: 'stomp', attributes: [] }]);
    expect(run('Stom Fixture 1 Thru 3').commands).toEqual([{ cmd: 'stomp', fixtures: [1, 2, 3], attributes: [] }]);
    expect(run('Stomp Group 2').commands).toEqual([{ cmd: 'stomp', fixtures: [11, 12], attributes: [] }]);
    expect(run('Group 2 Stomp').commands).toEqual([{ cmd: 'stomp', fixtures: [11, 12], attributes: [] }]);
    expect(run('Stomp FeatureGroup "Position"').commands).toEqual([{ cmd: 'stomp', attributes: ['Pan', 'Tilt'] }]);
    expect(() => run('Stomp FeatureGroup "Nope"')).toThrow('no feature group');
  });
});

describe('selection grid lines', () => {
  const r = (t: string) => plan(parse(t), ctx());
  it('Down, Up, Grid cursor and mode', () => {
    expect(r('Down').commands).toEqual([{ cmd: 'select_down' }]);
    expect(r('up').commands).toEqual([{ cmd: 'select_up' }]);
    expect(r('Grid 0 / 2').commands).toEqual([{ cmd: 'set_grid_cursor', x: 0, y: 2, z: 0 }]);
    expect(r('Grid 1 2 3').commands).toEqual([{ cmd: 'set_grid_cursor', x: 1, y: 2, z: 3 }]);
    expect(r('GridStore').commands).toEqual([{ cmd: 'grid_store' }]);
    expect(r('Grid "New Line"').commands).toEqual([{ cmd: 'set_grid_cursor', mode: 'new_line' }]);
    expect(r('Off Fixture 3').commands).toEqual([{ cmd: 'select', fixtures: [3], mode: 'remove' }]);
  });
});

describe('selection grid areas', () => {
  const at = (t: string) => plan(parse(t), ctx()).commands[0];
  it('reads both MA3 forms', () => {
    const want = { cmd: 'set_grid_cursor', x: 2, y: 2, z: 0, to: [4, 4, 0] };
    expect(at('Grid 2/2 Thru 4/4')).toEqual(want);
    expect(at('grid 2 thru 4 / 2 thru 4')).toEqual(want);
    expect(at('Grid 1 Thru 3 / 2')).toEqual({ cmd: 'set_grid_cursor', x: 1, y: 2, z: 0, to: [3, 2, 0] });
    expect(at('Grid 0 / 1 Thru 2')).toEqual({ cmd: 'set_grid_cursor', x: 0, y: 1, z: 0, to: [0, 2, 0] });
    expect(at('Grid 0 Thru 3 / 1 Thru 2 / 1')).toEqual({ cmd: 'set_grid_cursor', x: 0, y: 1, z: 1, to: [3, 2, 1] });
    expect(at('Grid 0 Thru 3')).toEqual({ cmd: 'set_grid_cursor', x: 0, y: 0, z: 0, to: [3, 0, 0] });
  });
  it('refuses what is no area', () => {
    expect(() => at('Grid 1 / 2 / 3 / 4')).toThrow();
    expect(() => at('Grid 1 Thru 2 Thru 3 / 1')).toThrow();
  });
});

describe('programmer steps (MA3)', () => {
  it('moves the step bar', () => {
    expect(run('Next Step').commands).toEqual([{ cmd: 'phaser_step', move: 'next' }]);
    expect(run('Prev Step').commands).toEqual([{ cmd: 'phaser_step', move: 'prev' }]);
    expect(run('Step 3').commands).toEqual([{ cmd: 'phaser_step', move: { goto: 3 } }]);
    expect(run('Step All').commands).toEqual([{ cmd: 'phaser_step', move: 'all' }]);
    expect(run('Group 2 Step 2').commands).toEqual([{ cmd: 'select_group', group: 2, mode: 'add' }, { cmd: 'phaser_step', move: { goto: 2 } }]);
  });
  it('deletes a step', () => {
    expect(run('Delete Step 2').commands).toEqual([{ cmd: 'phaser_step', move: { goto: 2 } }, { cmd: 'step_edit', op: 'delete' }]);
    expect(() => run('Delete Step All')).toThrow();
    expect(() => run('Step')).toThrow();
  });
  it('puts presets into their own steps while Step is held', () => {
    expect(run('Group 1 Preset 4.1', { stepped: true }).commands[1]).toEqual({ cmd: 'apply_preset_stepped', preset: '4.1' });
    expect(run('Preset 4.1', { stepped: true }).commands).toEqual([{ cmd: 'apply_preset_stepped', preset: '4.1' }]);
  });
  it('keeps Preset and Store short forms', () => {
    expect(run('Pre 4.1').commands).toEqual([{ cmd: 'apply_preset', preset: '4.1' }]);
  });
});

describe('MA3 Store Default / At Default', () => {
  it('parses and plans', () => {
    expect(parse('Store Default').storeDefault).toBe(true);
    const ctx = { show: { fixtures: [], fixture_types: [], groups: [], presets: [], sequences: [], executors: [] } } as unknown as Context;
    expect(plan(parse('Store Default'), ctx).commands).toEqual([{ cmd: 'store_default', remove: false }]);
    expect(plan(parse('Store Default /Remove'), ctx).commands).toEqual([{ cmd: 'store_default', remove: true }]);
    expect(parse('At Default').at).toEqual({ default: true });
  });
});

describe('MA3 split cue timing (CueFade in/out)', () => {
  const upd = (o: Record<string, unknown>) => ({ cmd: 'edit', op: 'update_cue', sequence: 1, ...o });
  it('reads in/out, in only, out only and a linked single time', () => {
    expect(run('Cue 2 CueFade 0/5').commands).toEqual([upd({ number: 2, fade: 0, out_fade: 5 })]);
    expect(run('Cue 2 CueFade 3/').commands).toEqual([upd({ number: 2, fade: 3 })]);
    expect(run('Cue 2 CueFade /3').commands).toEqual([upd({ number: 2, out_fade: 3 })]);
    expect(run('Cue 2 CueFade 7').commands).toEqual([upd({ number: 2, fade: 7, out_fade: null })]);
    expect(run('Cue 2 CueFade 6 / 12').commands).toEqual([upd({ number: 2, fade: 6, out_fade: 12 })]);
  });
  it('takes Fade / Delay / Time after a cue, and cue ranges', () => {
    expect(run('Cue 2 Fade 0/5').commands).toEqual([upd({ number: 2, fade: 0, out_fade: 5 })]);
    expect(run('Cue 1 Thru 2 Time 2/4').commands).toEqual([upd({ number: 1, fade: 2, out_fade: 4 }), upd({ number: 2, fade: 2, out_fade: 4 })]);
    expect(run('Cue 3.5 CueDelay 1/').commands).toEqual([upd({ number: 3.5, delay: 1 })]);
    expect(run('Cue 2 Fade 0/5 Delay 0/1').commands).toEqual([upd({ number: 2, fade: 0, out_fade: 5, delay: 0, out_delay: 1 })]);
  });
  it('explains a missing time and leaves programmer Fade alone', () => {
    expect(() => run('Cue 2 CueFade')).toThrow('needs a time');
    expect(run('Fixture 1 Fade 2').commands).toContainEqual({ cmd: 'programmer_timing', from: 2 });
  });
});

describe('function keys (MA3 / dot2: one function keyword at a time)', () => {
  it('a second press of the same key does not stack', () => {
    expect(pressFunction('Delete', 'Delete')).toBe('Delete');
    expect(pressFunction('Store', 'Store')).toBe('Store');
    expect(pressFunction('Copy', 'Copy')).toBe('Copy');
  });
  it('another function key replaces the pending one', () => {
    expect(pressFunction('Delete', 'Store')).toBe('Store');
    expect(pressFunction('Store', 'Move')).toBe('Move');
    expect(pressFunction('Edit', 'Release')).toBe('Release');
    expect(pressFunction('del', 'Copy')).toBe('Copy');
  });
  it('Assign Assign gives Label (MA3)', () => {
    expect(pressFunction('Assign', 'Assign')).toBe('Label');
  });
  it('appends after objects or on an empty line', () => {
    expect(pressFunction('', 'Delete')).toBe('Delete');
    expect(pressFunction('Fixture 1', 'Release')).toBe('Fixture 1 Release');
    expect(pressFunction('Store Cue 1', 'Delete')).toBe('Store Cue 1 Delete');
    expect(pressFunction('Fixture', 'Store')).toBe('Fixture Store');
  });
});

describe('speed masters (MA3 Master 3.x)', () => {
  it('assigns a speed master to an executor', () => {
    expect(run('Assign Master 3.2 At Executor 1.5').commands).toEqual([
      { cmd: 'edit', op: 'assign', page: 1, slot: 5, assignment: { speed_master: 2 }, fader: 'master' }]);
  });
  it('sets a speed master by BPM or fader level', () => {
    expect(run('Master 3.1 At BPM 128').commands).toEqual([{ cmd: 'speed_bpm', master: 1, bpm: 128 }]);
    expect(run('Set Master 3.2 Property "BPMSource" "Link"').commands).toEqual([{ cmd: 'bpm_source', master: 2, source: 'link' }]);
    expect(run('Set Master 3.2 Property BPMSource Manual').commands).toEqual([{ cmd: 'bpm_source', master: 2, source: 'manual' }]);
    expect(() => run('Set Master 3.2 Property "BPMSource" "MIDI"')).toThrow(/Manual or Link/);
    expect(run('Master 3.4 At 100').commands).toEqual([{ cmd: 'speed_level', master: 4, value: 1 }]);
  });
  it('learns on a master', () => {
    expect(run('Learn Master 3.16').commands).toEqual([{ cmd: 'learn', master: 16 }]);
  });
  it('resets speed and rate (MA3 Speed1 / Rate1)', () => {
    expect(run('Speed1 Master 3.2').commands).toEqual([{ cmd: 'speed1', master: 2 }]);
    expect(run('Spee Executor 1.5').commands).toEqual([{ cmd: 'speed1', page: 1, slot: 5 }]);
    expect(run('Rate1 Master 3.1').commands).toEqual([{ cmd: 'rate1', master: 1 }]);
    expect(run('Rate1').commands).toEqual([{ cmd: 'rate1' }]);
    expect(() => run('Speed1 Group 1')).toThrow(/Speed1 Master/);
  });
  it('refuses other master categories and numbers', () => {
    expect(() => run('Master 2.1 At 50')).toThrow(/speed masters/);
    expect(() => run('Master 3.17 At 50')).toThrow(/3.1 to 3.16/);
    expect(() => run('Master 3 At 50')).toThrow(/Master 3.1/);
  });
});

describe('MAtricks pool (MA3 Store MAtricks n, MAtricks n)', () => {
  const show = { fixtures: [], groups: [], presets: [], sequences: [], executors: [] } as unknown as Show;
  const ctx = { show, page: 1 } as unknown as Context;
  it('calls, stores, labels and deletes', () => {
    expect(plan(parse('MAtricks 3'), ctx).pool).toEqual({ kind: 'matricks', op: 'call', id: 3 });
    expect(plan(parse('Store MAtricks 2'), ctx).pool).toEqual({ kind: 'matricks', op: 'store', id: 2 });
    expect(() => plan(parse('Label MAtricks 2 "Wings"'), ctx)).toThrow(/no MAtricks 2/);
    const two = { ...ctx, show: { ...show, matricks: [{ id: 2, name: '', matricks: {} }] } } as unknown as Context;
    expect(plan(parse('Label MAtricks 2 "Wings"'), two).commands).toEqual([{ cmd: 'edit', op: 'rename', pool: 'matricks', id: 2, name: 'Wings' }]);
    expect(plan(parse('Delete MAtricks 1 Thru 3'), ctx).commands).toEqual([{ cmd: 'edit', op: 'delete_matricks', ids: [1, 2, 3] }]);
  });
});

describe('Copy / Move MAtricks (like the other pools)', () => {
  const mx = { ...NO_MATRICKS };
  const show = { fixtures: [], groups: [], presets: [], sequences: [], executors: [], matricks: [{ id: 3, name: 'W', matricks: mx }, { id: 6, name: 'B', matricks: mx }] } as unknown as Show;
  const ctx = { show, page: 1 } as unknown as Context;
  it('moves onto an empty slot, shifts on a taken one, copy asks to overwrite', () => {
    expect(plan(parse('Move MAtricks 3 At MAtricks 7'), ctx).commands).toEqual([{ cmd: 'edit', op: 'move_pool_item', pool: 'matricks', from: 3, to: 7 }]);
    expect(plan(parse('Copy MAtricks 3 At 7'), ctx).commands).toEqual([{ cmd: 'edit', op: 'copy_pool_item', pool: 'matricks', from: 3, to: 7 }]);
    expect(plan(parse('Move MAtricks 3 At MAtricks 6'), ctx).commands[0]).toMatchObject({ cmd: 'edit_batch' });
    expect(plan(parse('Copy MAtricks 3 At 6'), ctx).copyAsk).toEqual({ target: 'MAtricks 6', options: ['overwrite'] });
    expect(plan(parse('Copy MAtricks 3 At 6 /Overwrite'), ctx).commands[0]).toMatchObject({ op: 'copy_pool_item', mode: 'overwrite' });
    expect(() => plan(parse('Move MAtricks 4 At 9'), ctx)).toThrow('no MAtricks 4');
  });
});

describe('Copy / Move Layout elements', () => {
  it('Copy Layout 1.3 Thru 1.8 At Layout 2', () => {
    expect(plan(parse('Copy Layout 1.3 Thru 1.8 At Layout 2'), ctx()).layout).toEqual({ op: 'copyElements', move: false, from: [{ layout: 1, e: [3, 4, 5, 6, 7, 8] }], to: 2 });
    expect(plan(parse('Copy Layout 1.3 + 1.5 At 2'), ctx()).layout).toEqual({ op: 'copyElements', move: false, from: [{ layout: 1, e: [3] }, { layout: 1, e: [5] }], to: 2 });
    expect(plan(parse('Move Layout 1.2 At Layout 3'), ctx()).layout).toMatchObject({ op: 'copyElements', move: true, to: 3 });
    expect(() => plan(parse('Copy Layout 1.3'), ctx())).toThrow();
  });
});

describe('Delete Sequence asks before it changes the stage output (MA3)', () => {
  const two = { ...show, sequences: [...show.sequences, { ...show.sequences[0], id: 2, name: 'Idle' }, { ...show.sequences[0], id: 3, name: 'Chase' }] };
  it('asks for a sequence on an executor or running, lists only those', () => {
    expect(run('Delete Sequence 1', { show: two })).toEqual({ commands: [], deleteAsk: { sequences: [{ id: 1, name: 'Main', executors: ['1.1'], running: false }] } });
    expect(run('Delete Sequence 1 Thru 3', { show: two, running: [3] }).deleteAsk?.sequences.map((s) => s.id)).toEqual([1, 3]);
  });
  it('deletes straight away when nothing plays it, or with /force or /NoConfirmation', () => {
    expect(run('Delete Sequence 2', { show: two }).commands).toEqual([{ cmd: 'edit', op: 'delete_sequence', id: 2 }]);
    for (const o of ['force', 'NoConfirmation', 'nc'])
      expect(run(`Delete Sequence 1 /${o}`, { show: two }).commands).toEqual([{ cmd: 'edit', op: 'delete_sequence', id: 1, force: true }]);
  });
});

describe('Output On / Off', () => {
  it('switches the DMX output, so macros can', () => {
    expect(run('Output Off').commands).toEqual([{ cmd: 'output', on: false }]);
    expect(run('output on').commands).toEqual([{ cmd: 'output', on: true }]);
  });
});
