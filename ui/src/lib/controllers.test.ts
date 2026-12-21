import { describe, expect, it } from 'vitest';
import { bindingsFor, fromTemplate, pickSurface, readControllers, surfaceExecs, surfaceGrid, surfaceOf, TEMPLATES, type Controller } from './controllers';
import type { Show } from './types';

const tpl = (id: string, dev = '', number = 1) => fromTemplate(TEMPLATES.find((t) => t.id === id)!, dev ? [dev] : [], number);
const at = (c: Controller, x: number, y: number) => c.ctls.find((k) => k.x === x && k.y === y)!;

describe('surfaces', () => {
  it('F1 as surface 1: knobs with the pad below 101-104, pads 105-116, faders with Stop 117-120 (like the engine defaults)', () => {
    const c = tpl('f1', 'Traktor Kontrol F1');
    const ex = surfaceExecs(c);
    expect(ex).toHaveLength(20);
    expect(ex.slice(0, 4).map((e) => [e.slot, e.kind, e.key?.name])).toEqual([[101, 'knob', 'Pad 1'], [102, 'knob', 'Pad 2'], [103, 'knob', 'Pad 3'], [104, 'knob', 'Pad 4']]);
    expect(ex[4].slot).toBe(105);
    expect(ex[4].key?.name).toBe('Pad 5');
    expect(ex[16]).toMatchObject({ slot: 117, kind: 'fader' });
    expect(ex[16].key?.name).toBe('Stop 1');
    const b = bindingsFor(c);
    expect(b.find((x) => x.control.type === 'note' && x.control.number === 30)!.target).toEqual({ kind: 'executor_key', slot: 118, key: 0 });
    expect(b.find((x) => x.control.type === 'pitch_bend' && x.control.channel === 1)!.target).toEqual({ kind: 'executor_fader', slot: 101 });
    expect(b.find((x) => x.control.type === 'note' && x.control.number === 4)!.target).toEqual({ kind: 'executor_key', slot: 105, key: 0 });
    expect(b.find((x) => x.control.type === 'cc')!.mode).toBe('relative_twos');
    expect(b.find((x) => x.control.type === 'note' && x.control.number === 23)!.target).toEqual({ kind: 'key', key: 'Clear' });
    expect(bindingsFor(tpl('f1'))).toEqual([]);
  });

  it('Encoders mode: a knob set to Encoder n turns it and its push is Calc n; Select encoder = encoder 0, push Calc', () => {
    const c = tpl('f1', 'Traktor Kontrol F1');
    const ex = surfaceExecs(c);
    c.ctls = c.ctls.map((k) => (k.id === ex[0].main!.id ? { ...k, enc: 0 } : k.id === ex[1].main!.id ? { ...k, enc: 2 } : k));
    const b = bindingsFor(c);
    const of = (id: string) => b.find((x) => JSON.stringify(x.control) === JSON.stringify(c.ctls.find((k) => k.id === id)!.control))!;
    expect(of(ex[0].main!.id).alt).toEqual({ kind: 'encoder', index: 0 });
    expect(of(ex[0].key!.id).alt).toEqual({ kind: 'key', key: 'Calc' });
    expect(of(ex[1].main!.id).alt).toEqual({ kind: 'encoder', index: 2 });
    expect(of(ex[1].key!.id).alt).toEqual({ kind: 'key', key: 'Calc 2' });
    expect(of(ex[2].main!.id).alt).toBeUndefined();
    c.ctls = c.ctls.map((k) => (k.id === ex[2].main!.id ? { ...k, enc: -1 } : k));
    const b2 = bindingsFor(c);
    const of2 = (id: string) => b2.find((x) => JSON.stringify(x.control) === JSON.stringify(c.ctls.find((k) => k.id === id)!.control))!;
    expect(of2(ex[2].main!.id).alt).toEqual({ kind: 'nothing' });
    expect(of2(ex[2].key!.id).alt).toEqual({ kind: 'nothing' });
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

  it('a tall fader sits next to a column of keys: its key goes under it, rows keep key height', () => {
    const k = (id: string, x: number, y: number) => ({ id, kind: 'key' as const, x, y });
    const c: Controller = { id: 't', name: 'T', number: 3, touch: true, device: '', sections: [],
      ctls: [{ id: 'f', kind: 'fader', x: 0, y: 0, h: 3 }, k('fk', 0, 3), k('a', 1, 0), k('b', 1, 1), k('c', 1, 2), k('d', 1, 3)] };
    const ex = surfaceExecs(c);
    expect(ex.find((e) => e.main?.id === 'f')!.key?.id).toBe('fk');
    const g = surfaceGrid(c);
    expect(g.ys).toEqual([0, 1, 2, 3]);
    const f = g.execs.find((e) => e.kind === 'fader')!;
    expect([f.row, f.rows]).toEqual([0, 4]);
    expect(g.execs.filter((e) => e.kind === 'key').map((e) => [e.row, e.rows])).toEqual([[0, 1], [1, 1], [2, 1], [3, 1]]);
    // 150 px of fader over 3 rows = 50 each, key row 44.
    expect(g.rowPx).toEqual([50, 50, 50, 44]);
    // A key right above a tall fader is taken only when nothing is below it.
    const c2: Controller = { ...c, ctls: [k('top', 0, 0), { id: 'f', kind: 'fader', x: 0, y: 1, h: 2 }] };
    expect(surfaceExecs(c2)[0].key?.id).toBe('top');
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

import { learnedRange } from './controllers';
describe('learnedRange', () => {
  it('a control that reaches both ends needs none', () => {
    expect(learnedRange(0, 1)).toBeUndefined();
  });
  it('one step short of 0 (F1 knob) counts as reaching it', () => {
    expect(learnedRange(0.0002, 1)).toBeUndefined();
  });
  it('stops short at the bottom: 0 point just above what it sent', () => {
    expect(learnedRange(0.02, 1)).toEqual([0.03, 1]);
  });
  it('both ends short, jittery', () => {
    expect(learnedRange(0.03, 0.95)).toEqual([0.04, 0.94]);
  });
  it('barely moved: nothing learned', () => {
    expect(learnedRange(0.4, 0.5)).toBeUndefined();
  });
});
