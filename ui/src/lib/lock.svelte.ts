// Screen and control lock (MA3 desk lock, split in two the Pult way).
// The lock lives in pultd (snapshot `lock`), so every screen shows it and a
// reload does not unlock. Screens: touches and keys do nothing until you
// slide to unlock (and give the password, if one is set) or press F9.
// Controls: controllers do nothing (pultd ignores their input).
import { engine } from './engine.svelte';

export type LockKind = 'all' | 'screens' | 'controls';

class LockState {
  /** The Lock pop-up is open on this screen. */
  open = $state(false);
  get screens() { return !!engine.snap?.lock?.screens; }
  get controls() { return !!engine.snap?.lock?.controls; }
  /** A lock password is set (station.json on pultd). */
  get password() { return !!engine.snap?.lock?.password; }
  get kind(): LockKind | null {
    return this.screens && this.controls ? 'all' : this.screens ? 'screens' : this.controls ? 'controls' : null;
  }
  set(kind: LockKind | null) {
    engine.fire({ cmd: 'lock', screens: kind === 'all' || kind === 'screens', controls: kind === 'all' || kind === 'controls' });
    this.open = false;
  }
  /** Takes every lock off; pultd checks the password. Resolves to an error text or null. */
  async unlock(password?: string): Promise<string | null> {
    try {
      await engine.send({ cmd: 'lock', screens: false, controls: false, password: password ?? null });
      this.open = false;
      return null;
    } catch (e) { return (e as Error).message; }
  }
  async setPassword(password: string | null): Promise<string | null> {
    try { await engine.send({ cmd: 'lock_password', password }); return null; } catch (e) { return (e as Error).message; }
  }
}
export const lock = new LockState();
