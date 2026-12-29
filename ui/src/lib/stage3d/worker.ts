// Draws the 3D window away from the page, so a slow picture never holds up
// faders and keys. The page hands over the canvas, then sends changes.
import type { StageObject } from '../types';
import { readBody } from './body';
import { Draw } from './draw';
import type { Camera } from './geo';
import { Rig, type Place, type RigFixture } from './rig';

export type ToStage =
  | { canvas: OffscreenCanvas }
  | { fixtures: RigFixture[] }
  | { body: string; data: ArrayBuffer }
  | { gobo: string; pixels: Uint8Array }
  | { places: Place[] }
  | { objects: StageObject[] } | { selected: number[] } | { setup: Draw['setup'] }
  /** Where every frame that goes out comes from; null while `dmx` says what to show (Follow Preview), or nobody looks. */
  | { feed: string | null } | { dmx: [number, Uint8Array][] }
  | { size: [number, number] }
  | { light: Draw['light'] } | { grid: boolean } | { lines: Rig['lines'] }
  | { cam: Camera } | { cap: number } | { visible: boolean };
export type FromStage = { error: string };

/** One message to the drawing; used by the worker and by drawing on the page. */
export function tell(d: Draw, rig: Rig, m: ToStage) {
  if ('fixtures' in m) { rig.setFixtures(m.fixtures); d.playout.flashing = rig.flashing(); }
  else if ('body' in m) { const { body, mesh } = readBody(m.data); d.addBody(m.body, body, mesh); rig.bodies.set(m.body, body); }
  else if ('gobo' in m) d.addGobo(m.gobo, m.pixels);
  else if ('places' in m) rig.place(m.places);
  else if ('objects' in m) rig.setObjects(m.objects);
  else if ('selected' in m) rig.selected = new Set(m.selected);
  else if ('setup' in m) d.setup = m.setup;
  else if ('feed' in m) d.feed.open(m.feed);
  else if ('dmx' in m) rig.setDmx(m.dmx);
  else if ('size' in m) d.resize(...m.size);
  else if ('light' in m) d.light = m.light;
  else if ('grid' in m) d.grid = m.grid;
  else if ('lines' in m) rig.lines = m.lines;
  else if ('cam' in m) d.cam = m.cam;
  else if ('cap' in m) d.cap = m.cap;
  else if ('visible' in m) d.visible = m.visible;
  d.dirty = true;
}

// Also imported by the page (for `tell`): only a worker listens.
if (typeof document === 'undefined') {
  const post = (m: FromStage) => (self as unknown as Worker).postMessage(m);
  const rig = new Rig();
  let d: Draw | null = null;
  self.onmessage = (e: MessageEvent<ToStage>) => {
    try {
      if ('canvas' in e.data) d = new Draw(e.data.canvas, rig);
      else if (d) tell(d, rig, e.data);
    } catch (x) { post({ error: String((x as Error).message ?? x) }); }
  };
}
