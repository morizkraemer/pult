import { describe, expect, it } from 'vitest';
import { bindingsFor, findSections, fromTemplate, playbackModel, stripsOf, TEMPLATES, type Controller } from './controllers';

const tpl = (id: string, dev = '') => fromTemplate(TEMPLATES.find((t) => t.id === id)!, dev ? [dev] : []);

describe('controllers', () => {
  it('nanoKONTROL2: 8 strips, knob = Speed, S/M/R = keys 1-3, fader', () => {
    const c = tpl('nano', 'nanoKONTROL2 SLIDER/KNOB');
    expect(c.device).toBe('nanoKONTROL2 SLIDER/KNOB');
    const v = stripsOf(c, c.sections[0]);
    expect(v.strips.map((s) => s.slot)).toEqual([1, 2, 3, 4, 5, 6, 7, 8]);
    const b = bindingsFor(c);
    const knob1 = b.find((x) => x.control.type === 'cc' && x.control.number === 16)!;
    expect(knob1.target).toEqual({ kind: 'executor_knob', slot: 1, func: 'speed' });
    expect(knob1.color).toEqual([0x3d, 0x9a, 0x5c]);
    const m3 = b.find((x) => x.control.type === 'cc' && x.control.number === 50)!;
    expect(m3.target).toEqual({ kind: 'executor_key', slot: 3, key: 1 });
    const f8 = b.find((x) => x.control.type === 'cc' && x.control.number === 7)!;
    expect(f8.target).toEqual({ kind: 'executor_fader', slot: 8 });
    expect(b.find((x) => x.control.type === 'cc' && x.control.number === 59)!.target).toEqual({ kind: 'page_next' });
  });

  it('a knob row can play its own executors (MA3 style)', () => {
    const c = tpl('nano', 'nanoKONTROL2');
    const s = c.sections[0];
    s.rows = { 0: { plays: 'own', first: 11 } };
    const b = bindingsFor(c);
    expect(b.find((x) => x.control.type === 'cc' && x.control.number === 17)!.target).toEqual({ kind: 'executor_fader', slot: 12 });
    const m = playbackModel(c);
    expect(m.cols[1].above).toEqual([{ kind: 'own-knob', slot: 12 }, { kind: 'key', key: 0 }, { kind: 'key', key: 1 }, { kind: 'key', key: 2 }]);
    expect(m.cols[1].keys).toBe(3);
  });

  it('F1: Stop plays key 3, relative Browse keeps its mode, no device = no bindings', () => {
    const c = tpl('f1', 'Traktor Kontrol F1');
    const b = bindingsFor(c);
    expect(b.find((x) => x.control.type === 'note' && x.control.number === 30)!.target).toEqual({ kind: 'executor_key', slot: 2, key: 2 });
    expect(b.find((x) => x.control.type === 'cc')!.mode).toBe('relative_twos');
    expect(b.find((x) => x.control.type === 'note' && x.control.number === 23)!.target).toEqual({ kind: 'key', key: 'Clear' });
    expect(bindingsFor(tpl('f1'))).toEqual([]);
  });

  it('X-Touch Compact: the knob bank is not a strip', () => {
    const c = tpl('xtouch-compact');
    const m = playbackModel(c);
    expect(m.cols).toHaveLength(8);
    expect(m.bank.map((x) => x.slot)).toEqual([11, 12, 13, 14, 15, 16, 17, 18]);
    expect(m.bankCols).toBe(2);
  });

  it('a knob bank over the strips is drawn in their columns, extras on the side', () => {
    const c = tpl('f1', 'Traktor Kontrol F1');
    // Knobs out of the strips into a bank (Moriz's F1).
    const knobs = c.ctls.filter((k) => k.kind === 'knob').map((k) => k.id);
    c.sections[0].ctls = c.sections[0].ctls.filter((id) => !knobs.includes(id));
    c.sections.push({ id: 'b', kind: 'bank', name: 'Knobs', ctls: knobs, first: 11, plays: 'exec' });
    const m = playbackModel(c);
    expect(m.bank).toEqual([]);
    expect(m.cols[2].above[0]).toMatchObject({ kind: 'own-knob', slot: 13, sec: { name: 'Knobs' } });
    expect(m.cols[2].below.at(-1)).toEqual({ kind: 'key', key: 2 });
    expect(m.extras.find((e) => e.name === 'Browse')!.play).toBe('key:Clear');
  });

  it('Find strips: columns with a fader or knob become strips, the rest extras', () => {
    const c: Controller = { id: 'k', name: 'x', device: 'd', sections: [], ctls: [
      ...[0, 1, 2].flatMap((x) => [{ id: `k${x}`, kind: 'knob' as const, x, y: 0 }, { id: `f${x}`, kind: 'fader' as const, x, y: 1 }]),
      { id: 'lone', kind: 'key', x: 5, y: 0 },
    ] };
    const s = findSections(c);
    expect(s.map((x) => x.kind)).toEqual(['strips', 'extras']);
    expect(s[0].ctls).toHaveLength(6);
    expect(s[0].first).toBe(1);
  });
});
