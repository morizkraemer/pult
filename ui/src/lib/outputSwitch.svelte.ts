// The DMX output switch: off by hand so another console can have the lights,
// and off stays off until somebody turns it on again. The state lives in
// pultd (snapshot `output`), so every screen shows it.
import { engine } from './engine.svelte';

class OutputSwitch {
  /** This screen put the card away to keep working without output. */
  private put = $state(false);
  /** An older pultd does not say, that counts as on. */
  get on() { return engine.snap?.output.enabled !== false; }
  get asking() { return !this.on && !this.put; }
  get offBy() { return engine.snap?.output.off_by ?? null; }
  get offAt(): Date | null { const t = engine.snap?.output.off_at; return t ? new Date(t * 1000) : null; }
  turnOn() { engine.fire({ cmd: 'output', on: true }); }
  turnOff() { engine.fire({ cmd: 'output', on: false }); }
  keepOff() { this.put = true; }
  ask() { this.put = false; }
}
export const outputSwitch = new OutputSwitch();
