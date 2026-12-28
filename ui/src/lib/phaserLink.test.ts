// The phaser editor's step is the encoder bar's step (BUGS 108), and its
// preview obeys NShot (BUGS 91).
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { engine } from './engine.svelte';
import { phaserEdit as pe } from './phaserEdit.svelte';
import { placeShot, unitPosition, wave } from './phaser';
import type { Phaser } from './types';

const three = { ...wave(3, 'x', 'Dimmer', 0, 1), steps: [0, 0.5, 1].map((v) => ({ values: { Dimmer: v }, accel: -1, decel: -1 })) } as Phaser;
const content = (id: number) => (id === 7 ? { preset: 7 } : { phaser: { ...three, id } });
function state(id: number, step: number, extra: Record<string, unknown> = {}) {
  engine.show = { presets: [{ id: 7, name: 'P', kind: 'dimmer', number: 1, content: three }], fixtures: [], groups: [], sequences: [], shapes: [] } as never;
  engine.snap = { time: 0, state: { programmer: { lines: [{ target: { fixtures: [1, 2] }, content: content(id) }], values: {}, selection: [1, 2], inactive_lines: [], phaser_step: step, all_steps: false, ...extra } } } as never;
  pe.followBar(); // vitest runs Svelte's server build, which has no effects
}

describe('step bar link', () => {
  let fired: unknown[];
  let clock = 1e6;
  beforeEach(() => {
    fired = [];
    clock += 5000; // earlier tests' sent steps are long done
    vi.spyOn(performance, 'now').mockImplementation(() => clock);
    vi.spyOn(engine, 'fire').mockImplementation((c) => { fired.push((c as never as { move: unknown }).move); });
    pe.chosen = null;
  });

  for (const [what, id] of [['own phaser', 3], ['called preset', 7]] as const) {
    it(`${what}: the editor follows the bar and the bar follows the editor`, () => {
      state(id, 0);
      state(id, 2);
      expect(pe.selStep).toBe(2);
      pe.step = 1;
      expect(fired).toEqual([{ goto: 2 }]);
      // A snapshot from before the command arrived does not pull it back.
      state(id, 2);
      expect(pe.selStep).toBe(1);
      state(id, 1);
      state(id, 0);
      expect(pe.selStep).toBe(0);
    });
  }

  it('taking the current step out of a pick moves the bar too', () => {
    state(3, 0);
    pe.togglePick(2);
    pe.togglePick(0);
    expect(pe.pickedSteps).toEqual([2]);
    expect(fired).toEqual([{ goto: 3 }]);
  });

  it('the empty step past the last picks no step', () => {
    state(3, 3);
    expect(pe.ghost).toBe(true);
    expect(pe.pickedSteps).toEqual([]);
    pe.stepBy(-1);
    expect(pe.selStep).toBe(2);
  });

  it('a phaser on other fixtures than the selection is not linked', () => {
    state(3, 0);
    state(3, 0, { selection: [9] });
    pe.step = 2;
    expect(fired).toEqual([]);
    expect(pe.selStep).toBe(2);
  });
});

describe('NShot in the preview', () => {
  const p = { ...three, nshot: 2, phase_from: 0, phase_to: 0 } as Phaser;
  it('runs N cycles, then lets go or stays', () => {
    expect(unitPosition(p, undefined, 1, 0, 1, 0, 1, 'Dimmer', 1.25)).toBeCloseTo(0.25);
    expect(unitPosition(p, undefined, 1, 0, 1, 0, 1, 'Dimmer', 2)).toBeUndefined();
    expect(unitPosition({ ...p, stay: true }, undefined, 1, 0, 1, 0, 1, 'Dimmer', 9)).toBeCloseTo(1, 4);
  });
  it('a fixture waits on step 1 for its turn', () => {
    expect(placeShot(p, 0.75, 0.1)).toBe(0);
    expect(placeShot(p, 0.75, 0.5)).toBeCloseTo(0.25);
    expect(placeShot(p, 0.75, 2.2)).toBeCloseTo(0.95);
  });
});
