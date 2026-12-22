// Output off while nobody is at Pult: with no Pult screen in the foreground
// for a set time, pultd stops sending Art-Net and sACN so another console
// can have the lights. Output comes back only when somebody turns it on.
// The state lives in pultd (snapshot `output`), so every screen shows it.
import { engine } from './engine.svelte';

/** Choices for the time in minutes; null = never. */
export const AWAY_CHOICES: (number | null)[] = [null, 1, 5, 10, 30, 60];

class OutputAway {
  /** This screen put the card away to keep working without output. */
  private put = $state(false);
  /** An older pultd does not say, that counts as on. */
  get on() { return engine.snap?.output.enabled !== false; }
  get asking() { return !this.on && !this.put; }
  /** Minutes without a screen before output goes off; null = never. */
  get after(): number | null { return engine.snap?.output.away_min ?? null; }
  /** Turned off by the time running out, not by hand. */
  get byAway() { return engine.snap?.output.off_by === 'away'; }
  get offAt(): Date | null { const t = engine.snap?.output.off_at; return t ? new Date(t * 1000) : null; }
  setAfter(minutes: number | null) { engine.fire({ cmd: 'output_away', minutes }); }
  turnOn() { engine.fire({ cmd: 'output', on: true }); }
  turnOff() { engine.fire({ cmd: 'output', on: false }); }
  keepOff() { this.put = true; }
  ask() { this.put = false; }
}
export const outputAway = new OutputAway();

// pultd counts screens in the foreground: a page somebody can see, focused or
// not. A hidden tab, a minimised window or a sleeping screen is not.
const tellVisible = () => {
  if (engine.connected) engine.send({ cmd: 'screen_visible', on: document.visibilityState === 'visible' }).catch(() => { /* older engine */ });
};
engine.onOpen.push(tellVisible);
if (typeof document !== 'undefined') document.addEventListener('visibilitychange', tellVisible);
