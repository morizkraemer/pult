// The DMX output switch: pultd sends no Art-Net or sACN at all while it is
// off, so another desk on the same network (a dot2) can have the stage.
// A station setting kept across restarts, not part of the show. Every way
// in (header pill, DMX output window, Output configuration) asks first.
import { engine } from './engine.svelte';

class OutputSwitch {
  /** The confirm pop-up is open. */
  asking = $state(false);
  /** Unknown (no engine yet) counts as on: nothing is claimed until the engine says. */
  get on(): boolean { return engine.snap?.output.enabled ?? true; }
  get known(): boolean { return engine.connected && !!engine.snap; }
  ask() { this.asking = true; }
  cancel() { this.asking = false; }
  set(on: boolean) {
    this.asking = false;
    return engine.send({ cmd: 'output', on });
  }
}

export const output = new OutputSwitch();
