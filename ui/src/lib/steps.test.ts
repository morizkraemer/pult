import { describe, expect, it } from 'vitest';
import { layerReadout, stepBar, stepStrip, stepsText, unitPhase, unitStepValues } from './steps';
import type { CueLine, Phaser, Programmer, Show } from './types';

const show = {
  format_version: 1, name: 'T', fixture_types: [], groups: [], presets: [], sequences: [], executors: [], output: { artnet: [] },
  fixtures: [1, 2].map((id) => ({ id, name: `F${id}`, fixture_type: 't', mode: 'm', patch: null })),
} as unknown as Show;

const phaser = (): Phaser => ({
  id: 1, name: '', mode: 'absolute', bpm: 60, phase_from: 0, phase_to: 0, width: 1, transition: 1, size: 1, timing: 2,
  steps: [
    { values: { Dimmer: 0 }, accel: 0, decel: 0 },
    { values: {}, accel: 0.5, decel: 0, fixtures: { '1': { Dimmer: 0.5 }, '2': { Dimmer: 1 } } },
  ],
} as unknown as Phaser);
const line = (p: Phaser, phase?: Record<string, number>): CueLine => ({ target: { fixtures: [1, 2] }, content: { phaser: p }, phase } as unknown as CueLine);
const prog = (lines: CueLine[], o: Partial<Programmer> = {}): Programmer => ({ selection: [1, 2], selection_group: null, lines, values: {}, ...o });

describe('programmer steps', () => {
  it('reads per-fixture step values (a fan in step 2)', () => {
    const pr = prog([line(phaser())]);
    expect(unitStepValues(show, pr, 1, 'Dimmer')).toEqual([0, 0.5]);
    expect(unitStepValues(show, pr, 2, 'Dimmer')).toEqual([0, 1]);
    expect(unitStepValues(show, pr, 1, 'Pan')).toBeNull();
    expect(stepsText([0, 0.5], (v) => String(v * 100))).toBe('0 › 50');
  });
  it('shows the step bar, with a new empty step past the last', () => {
    expect(stepBar(prog([], { phaser_step: 0 }), 1)).toMatchObject({ text: '1 / 1', ghost: false });
    expect(stepBar(prog([], { phaser_step: 2 }), 2)).toMatchObject({ text: '3 / 2', ghost: true });
    expect(stepBar(prog([], { all_steps: true }), 2)).toMatchObject({ text: 'All / 2', all: true });
  });
  it('builds the encoder step strip', () => {
    const f = (v: number) => String(Math.round(v * 100));
    expect(stepStrip([0, 1], 1, 2, false, f).map((s) => [s.text, s.on, s.ghost])).toEqual([['1 · 0', false, false], ['2 · 100', true, false]]);
    // A static value, now on step 2: step 1 holds it, step 2 is new.
    expect(stepStrip(null, 1, 1, false, f, 0.3).map((s) => s.text)).toEqual(['1 · 30', '2 ?']);
  });
  it('windows a long strip around the current step', () => {
    const f = (v: number) => String(Math.round(v * 100));
    const v = Array.from({ length: 11 }, (_, i) => i / 10);
    const t = (cur: number) => stepStrip(v, cur, 11, false, f).map((s) => s.text);
    expect(t(0)).toEqual(['1 · 0', '2 · 10', '3 · 20', '+8']);
    expect(t(5)).toEqual(['+4', '5 · 40', '6 · 50', '+5']);
    expect(t(10)).toEqual(['+8', '9 · 80', '10 · 90', '11 · 100']);
    expect(stepStrip(v, 5, 11, false, f).find((s) => s.on)?.text).toBe('6 · 50');
  });
  it('reads the phaser layers for the current step', () => {
    const p = phaser();
    p.layers = { Dimmer: { bpm: 90 } };
    const pr = prog([line(p, { '2': 90 })], { phaser_step: 1 });
    expect(layerReadout(show, pr, 1, 'Dimmer', 'speed')?.text).toBe('90 BPM');
    expect(layerReadout(show, pr, 1, 'Dimmer', 'accel')?.text).toBe('50 %');
    expect(layerReadout(show, pr, 2, 'Dimmer', 'phase')?.text).toBe('90°');
    expect(layerReadout(show, pr, 1, 'Dimmer', 'phase', [1, 2])?.text).toBe('0° › 90°');
    expect(layerReadout(show, pr, 1, 'Pan', 'speed')).toBeNull();
    expect(layerReadout(show, prog([line(p)], { all_steps: true }), 1, 'Dimmer', 'accel')?.text).toBe('0 %…50 %');
  });
  it('spreads phase over the line when no fixture has its own', () => {
    const p = phaser();
    p.phase_to = 360;
    expect(unitPhase(p, line(p), 2, 1, 2)).toBe(180);
  });
});

describe('Measure layer', () => {
  it('reads the widths added until Measure is set', () => {
    const show = { fixtures: [], groups: [], presets: [], fixture_types: [] } as unknown as Show;
    const p = { id: 1, steps: [{ values: { Dimmer: 0 } }, { values: { Dimmer: 1 } }], width: 1, measure: null, bpm: 60 } as unknown as Phaser;
    const prog = { lines: [{ target: { fixtures: [1] }, content: { phaser: p } }], values: {}, phaser_step: 0 } as unknown as Programmer;
    const r = layerReadout(show, prog, 1, 'Dimmer', 'measure');
    expect(r?.text).toBe('2 beats (widths)');
    p.measure = 4;
    expect(layerReadout(show, prog, 1, 'Dimmer', 'measure')?.text).toBe('4 beats');
  });
});
