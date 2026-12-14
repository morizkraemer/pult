import { describe, expect, it } from 'vitest';
import { bindingsFor, fromTemplate, pickSurface, readControllers, surfaceExecs, surfaceGrid, surfaceOf, TEMPLATES, type Controller } from './controllers';
import type { Show } from './types';

const tpl = (id: string, dev = '', number = 1) => fromTemplate(TEMPLATES.find((t) => t.id === id)!, dev ? [dev] : [], number);
const at = (c: Controller, x: number, y: number) => c.ctls.find((k) => k.x === x && k.y === y)!;

describe('surfaces', () => {
  it('F1 as surface 1: knobs 101-104, pads 105-120, faders with Stop 121-124 (like the engine defaults)', () => {
    const c = tpl('f1', 'Traktor Kontrol F1');
    const ex = surfaceExecs(c);
    expect(ex).toHaveLength(24);
    expect(ex.slice(0, 4).map((e) => [e.slot, e.kind, !!e.key])).toEqual([[101, 'knob', false], [102, 'knob', false], [103, 'knob', false], [104, 'knob', false]]);
    expect(ex[4].slot).toBe(105);
    expect(ex[4].key?.name).toBe('Pad 1');
    expect(ex[8].key?.name).toBe('Pad 5');
    expect(ex[20]).toMatchObject({ slot: 121, kind: 'fader' });
    expect(ex[20].key?.name).toBe('Stop 1');
    const b = bindingsFor(c);
    expect(b.find((x) => x.control.type === 'note' && x.control.number === 30)!.target).toEqual({ kind: 'executor_key', slot: 122, key: 0 });
    expect(b.find((x) => x.control.type === 'pitch_bend' && x.control.channel === 1)!.target).toEqual({ kind: 'executor_fader', slot: 101 });
    expect(b.find((x) => x.control.type === 'note' && x.control.number === 4)!.target).toEqual({ kind: 'executor_key', slot: 109, key: 0 });
    expect(b.find((x) => x.control.type === 'cc')!.mode).toBe('relative_twos');
    expect(b.find((x) => x.control.type === 'note' && x.control.number === 23)!.target).toEqual({ kind: 'key', key: 'Clear' });
    expect(bindingsFor(tpl('f1'))).toEqual([]);
  });

  it('a fader takes the key below, else the key above; other keys stand alone (nanoKONTROL2)', () => {
    const c = tpl('nano', 'nanoKONTROL2', 3);
    const ex = surfaceExecs(c);
    expect(ex).toHaveLength(24);
    expect(ex[0]).toMatchObject({ slot: 301, kind: 'knob' });
    expect(ex[0].key?.name).toBe('S 1');
    expect(ex[8]).toMatchObject({ slot: 309, kind: 'key' });
    expect(ex[8].key?.name).toBe('M 1');
    expect(ex[16]).toMatchObject({ slot: 317, kind: 'fader' });
    expect(ex[16].key?.name).toBe('R 1');
    const f8 = bindingsFor(c).find((x) => x.control.type === 'cc' && x.control.number === 7)!;
    expect(f8.target).toEqual({ kind: 'executor_fader', slot: 324 });
  });

  it('strips numbering: a column keeps its last digit', () => {
    const c = { ...tpl('nano', 'nanoKONTROL2', 3), numbering: 'strips' as const };
    const ex = surfaceExecs(c);
    expect(ex.filter((e) => e.kind === 'knob').map((e) => e.slot)).toEqual([301, 302, 303, 304, 305, 306, 307, 308]);
    expect(ex.filter((e) => e.kind === 'key').map((e) => e.slot)).toEqual([311, 312, 313, 314, 315, 316, 317, 318]);
    expect(ex.filter((e) => e.kind === 'fader').map((e) => e.slot)).toEqual([321, 322, 323, 324, 325, 326, 327, 328]);
  });

  it('links regroup: a key on its own, or a key to another fader', () => {
    const c = tpl('faders', '', 2);
    expect(surfaceExecs(c)).toHaveLength(10);
    const f0 = at(c, 0, 0), k0 = at(c, 0, 1), f1 = at(c, 1, 0), k1 = at(c, 1, 1);
    c.links = { [k0.id]: '' };
    let ex = surfaceExecs(c);
    expect(ex).toHaveLength(11);
    expect(ex[0]).toMatchObject({ slot: 201, kind: 'fader', key: undefined });
    c.links = { [k1.id]: f0.id, [f1.id]: '' };
    ex = surfaceExecs(c);
    expect(ex[0].key?.id).toBe(k1.id);
    expect(ex.find((e) => e.main?.id === f1.id)!.key).toBeUndefined();
    expect(ex.find((e) => e.key?.id === k0.id)!.kind).toBe('key');
  });

  it('extras are no executors and show on screen only when set; the grid puts each executor over its controls', () => {
    const c = tpl('xtouch', 'X-Touch');
    expect(surfaceExecs(c)).toHaveLength(24);
    const g = surfaceGrid(c);
    expect(g.rowKind).toEqual(['knob', 'key', 'key', 'key', 'fader']);
    const fader1 = g.execs.find((e) => e.kind === 'fader')!;
    expect([fader1.row, fader1.rows, fader1.col]).toEqual([3, 2, 0]);
    expect(g.extras).toEqual([]);
    expect(g.xs).toHaveLength(8);
    c.sections[0].screen = [c.sections[0].ctls[1]];
    expect(surfaceGrid(c).extras.map((e) => e.play)).toEqual(['page_prev']);
    expect(surfaceGrid(c).xs).toHaveLength(9);
  });

  it('surfaces come from the show by number; a slot finds its surface', () => {
    const show = { ui: { controllers: [tpl('buttons', '', 2), { ...tpl('faders'), id: 'faders' }] } } as unknown as Show;
    expect(readControllers(show).map((c) => c.number)).toEqual([1, 2]);
    expect(surfaceOf(show, 205)?.exec.kind).toBe('key');
    expect(surfaceOf(show, 110)?.exec.kind).toBe('fader');
    expect(surfaceOf(show, 111)).toBeNull();
    expect(pickSurface(show, 'faders')?.number).toBe(1);
    expect(pickSurface(show, undefined)?.id).toBe('faders');
    expect(pickSurface(show, '')).toBeNull();
  });
});
