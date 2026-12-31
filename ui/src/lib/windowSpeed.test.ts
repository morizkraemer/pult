import { expect, test } from 'vitest';
import { render } from 'svelte/server';
import { WINDOWS } from '../windows/registry';
import { engine } from './engine.svelte';
import { share } from './share';
import type { WindowSpec } from './layout';
import type { PresetKind, Show, Snapshot } from './types';

// Every window is drawn with a big show, as after a tap that changes the
// selection and a value. A window that works something heavy out again for that
// keeps the whole screen busy, and the encoders feel sticky (it was 36 ms for a
// pool of 26 colour presets, Dec 2026).
//
// Too slow for a good reason? Keep the result per object (lib/perPreset) or hang
// the work on the part it needs (engine.selected, engine.lines), not engine.snap.

const range = (n: number) => Array.from({ length: n }, (_, i) => i);
const LIGHTS = 80, CELLS = 3, PRESETS = 40, KINDS: PresetKind[] = ['dimmer', 'position', 'gobo', 'color', 'beam', 'focus', 'control', 'all'];
const cellAttrs = ['ColorR', 'ColorG', 'ColorB', 'ColorW'];
const units = range(LIGHTS).flatMap((f) => range(CELLS).map((c) => `${f + 1}.${c + 1}`));

function bigShow(): Show {
  const main = ['Dimmer', 'Pan', 'Tilt', 'Zoom', 'Shutter', 'ColorWheel', 'Gobo1'];
  const wheel = (a: string) => (a === 'ColorWheel' || a === 'Gobo1' ? range(12).map((i) => ({ from: i / 12, to: (i + 1) / 12, name: `Slot ${i}`, color: a === 'ColorWheel' ? '#ff8040' : undefined })) : []);
  const types = range(6).map((t) => ({ id: `t/${t}`, manufacturer: 'T', name: `Type ${t}`, modes: [{ name: 'm', footprint: 40, virtual_dimmer: false,
    channels: [...main.map((attribute, offset) => ({ attribute, offset, default: 0, ranges: wheel(attribute) })), ...range(CELLS).flatMap((c) => cellAttrs.map((attribute, i) => ({ attribute, offset: 7 + c * 4 + i, cell: c + 1, default: 0, ranges: [] })))] }] }));
  const fixtures = range(LIGHTS).map((i) => ({ id: i + 1, name: `Light ${i + 1}`, fixture_type: `t/${i % 6}`, mode: 'm', patch: { universe: 1 + (i >> 4), address: 1 + (i % 16) * 30 }, position: [i, 0, 5] }));
  const levels = (k: PresetKind, n: number): Record<string, Record<string, number>> => k === 'color' || k === 'all'
    ? Object.fromEntries(units.map((u) => [u, { ColorR: n / PRESETS, ColorG: 0.5, ColorB: 1 }]))
    : Object.fromEntries(fixtures.map((f) => [String(f.id), { [({ dimmer: 'Dimmer', position: 'Pan', gobo: 'Gobo1', focus: 'Zoom' } as Record<string, string>)[k] ?? 'Shutter']: n / PRESETS }]));
  const presets = KINDS.flatMap((kind, k) => range(PRESETS).map((n) => ({ id: k * 100 + n + 1, number: n + 1, name: `${kind} ${n + 1}`, kind, content: { id: 0, name: '', bpm: 60, timing: 2, steps: [{ values: {}, fixtures: levels(kind, n) }] } })));
  const groups = range(60).map((g) => ({ id: g + 1, name: `Group ${g + 1}`, fixtures: fixtures.filter((f) => f.id % (g + 1) === 0).map((f) => f.id) }));
  const sequences = range(60).map((s) => ({ id: s + 1, name: `Sequence ${s + 1}`, priority: 'normal', cues: range(20).map((c) => ({ id: c + 1, number: c + 1, name: `Cue ${c + 1}`, fade: 1, delay: 0, trigger: { kind: 'go' }, lines: range(3).map((l) => ({ target: { group: l + 1 }, content: { preset: (c % 8) * 100 + l + 1 } })) })) }));
  const executors = range(60).map((e) => ({ id: e + 1, page: 1, slot: e + 1, assignment: { sequence: e + 1 }, fader: 'master', keys: ['go'] }));
  const layouts = [{ id: 1, name: 'Plan', items: [...fixtures.map((f, i) => ({ fixture: f.id, x: i % 20, y: Math.floor(i / 20) })), ...presets.filter((p) => p.kind === 'color').map((p, i) => ({ e: i + 1, obj: { kind: 'preset', id: `4.${p.number}` }, x: i % 20, y: 10 + Math.floor(i / 20) }))] }];
  return { format_version: 1, name: 'Big', fixture_types: types, fixtures, groups, presets, shapes: [], shape_set: 1, dmx_curves: [], sequences, executors, output: { artnet: [], sacn: [] }, input: {}, ui: { layouts }, matricks: [], appearances: [], stage: [] } as unknown as Show;
}

const snapshot = (n: number): Snapshot => {
  const selection = range(8).map((i) => ((n * 8 + i) % LIGHTS) + 1);
  const values = Object.fromEntries(range(LIGHTS).map((i) => [String(i + 1), { Dimmer: (n % 10) / 10, Pan: 0.5 }]));
  return {
    time: n, show: { name: 'Big', version: 1, dirty: true, rev: n },
    state: { programmer: { selection, selection_group: null, sources: [], step: null, matricks: {}, grid: selection.map((f, x) => [f, x, 0]), cursor: [0, 0], lines: [], values, inactive_lines: [], inactive_values: {}, fresh: false, phaser_step: 0, all_steps: false, sync_off: false, single_step: false },
      playbacks: {}, faders: {}, grand_master: 1, blackout: false, page: 1, blind: false, highlight: false, freeze: false, preview: null, programmer_fade: 0, speed_bpm: {}, speed_levels: {} },
    playbacks: range(10).map((s) => ({ sequence: s + 1, cue: 1, cue_number: 2, cue_name: 'Cue 2', progress: (n % 10) / 10, releasing: false })),
    selection: { active: selection, fan: [], steps: 8, grid: selection.map((f, x) => [f, x, 0]), live: Object.fromEntries(selection.map((f) => [String(f), { Dimmer: 0.5, Pan: 0.5 }])) },
    fixtures: values, dmx: { 1: range(512).map(() => n % 256) }, output: { frames: n, packets_sent: n, send_errors: 0, max_late_ms: 0, fps: 30 },
  } as unknown as Snapshot;
};
const wire = <T>(v: T): T => JSON.parse(JSON.stringify(v));

/** Runs measured per window; the best one counts, so a busy computer doesn't fail it. */
const RUNS = 8;
/** Limit, as a multiple of the time this computer takes to read the big show (about 7 ms on an M-series Mac). */
const LIMIT = 0.5;

test('no window is slow with a big show', { timeout: 60000 }, () => {
  const show = bigShow(), text = JSON.stringify(show);
  const time = (f: () => void) => { const t = performance.now(); f(); return performance.now() - t; };
  const unit = Math.min(...range(RUNS).map(() => time(() => JSON.parse(text))));
  const windows = WINDOWS.flatMap((w) => (w.type === 'presets' ? KINDS.map((pool) => ({ pool })) : [{}]).map((settings) => ({
    name: [w.type, ...Object.values(settings)].join(' '), body: w.body, best: Infinity, drawn: 0,
    props: { ...(w.header === 'tile' ? { head: { title: w.name, color: '#555', w: 12, h: 8 } } : {}), ...w.props?.({ id: 'w1', type: w.type, x: 0, y: 0, w: 12, h: 8, settings } as unknown as WindowSpec) },
  })));
  for (const n of range(RUNS)) {
    // As from pultd: every message all new objects, and the show edited somewhere else.
    engine.show = share(engine.show, { ...JSON.parse(text), ui: { ...wire(show.ui), n } } as Show);
    engine.snap = share(engine.snap, wire(snapshot(n)));
    for (const w of windows) {
      if (n > 1 && w.best > unit * LIMIT * 5) continue; // hopeless: don't wait for it again
      w.best = Math.min(w.best, time(() => { w.drawn = render(w.body, { props: w.props as never }).body.length; })); // draws when `body` is read
    }
  }
  const slow = windows.filter((w) => w.best > unit * LIMIT).map((w) => `${w.name}: ${w.best.toFixed(1)} ms, limit ${(unit * LIMIT).toFixed(1)} ms`);
  expect(windows.filter((w) => !w.drawn).map((w) => w.name)).toEqual([]);
  expect(slow).toEqual([]);
});
