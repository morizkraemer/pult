// Screen and control lock (MA3 desk lock, split in two the Pult way).
// The lock lives in pultd (snapshot `lock`), so every screen shows it and a
// reload does not unlock. Screens: touches and keys do nothing until the
// four corners are tapped (MA3 pattern) or F9 / Pause is pressed.
// Controls: controllers do nothing (pultd ignores their input).
import { engine } from './engine.svelte';

export type LockKind = 'all' | 'screens' | 'controls';

class LockState {
  /** The Lock pop-up is open on this screen. */
  open = $state(false);
  get screens() { return !!engine.snap?.lock?.screens; }
  get controls() { return !!engine.snap?.lock?.controls; }
  get kind(): LockKind | null {
    return this.screens && this.controls ? 'all' : this.screens ? 'screens' : this.controls ? 'controls' : null;
  }
  set(kind: LockKind | null) {
    engine.fire({ cmd: 'lock', screens: kind === 'all' || kind === 'screens', controls: kind === 'all' || kind === 'controls' });
    this.open = false;
  }
  unlock() { this.set(null); }
}
export const lock = new LockState();

/** MA3 unlock pattern: top left, bottom right, top right, bottom left. */
export const CORNERS = ['tl', 'br', 'tr', 'bl'] as const;
