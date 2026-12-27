// Draws the 3D window away from the page, so a slow picture never holds up
// faders and keys. The page hands over the canvas, then sends changes.
import { Draw, type Camera, type Stats } from './draw';
import { Rig, type RigFixture } from './rig';

export type ToStage =
  | { canvas: OffscreenCanvas }
  | { fixtures: RigFixture[] }
  | { dmx: [number, Uint8Array][] }
  | { size: [number, number] }
  | { cam: Camera } | { cap: number } | { visible: boolean };
export type FromStage = { stats: Stats } | { first: true } | { error: string };

/** One message to the drawing; used by the worker and by drawing on the page. */
export function tell(d: Draw, rig: Rig, m: ToStage) {
  if ('fixtures' in m) rig.setFixtures(m.fixtures);
  else if ('dmx' in m) rig.setDmx(m.dmx);
  else if ('size' in m) d.resize(...m.size);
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
      if ('canvas' in e.data) d = new Draw(e.data.canvas, rig, (stats) => post({ stats }), () => post({ first: true }));
      else if (d) tell(d, rig, e.data);
    } catch (x) { post({ error: String((x as Error).message ?? x) }); }
  };
}
