// Standard shapes as the engine sends them (pult-core shape.rs), for tests.
import type { Shape, ShapeStep } from './types';

const st = (more: Partial<ShapeStep> = {}): ShapeStep => ({ width: 1, transition: 1, accel: -1, decel: -1, ...more });
const pt = (Pan: number, Tilt: number) => ({ relative: { Pan, Tilt } });

export const SINE: Shape = { id: 2, name: 'Sine', steps: [st(), st()], lock: true };
export const SNAP: Shape = { id: 5, name: 'Snap', steps: [st({ transition: 0 }), st({ transition: 0 })], lock: true };
export const CIRCLE: Shape = {
  id: 12, name: 'Circle', attributes: ['Pan', 'Tilt'], sine: true, lock: true,
  steps: [st(pt(0, 0.1)), st(pt(0.1, 0)), st(pt(0, -0.1)), st(pt(-0.1, 0))],
};
export const SINE_50: Shape = {
  id: 16, name: 'Sine -50', attributes: ['Dimmer'], lock: true,
  steps: [st({ values: { Dimmer: 0 }, relative: { Dimmer: -0.5 } }), st({ values: { Dimmer: 1 }, relative: { Dimmer: 0 } })],
};
