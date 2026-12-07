// Controllers on this screen: command keys and encoder turns the engine
// passes on from bound hardware, and gamepads, which only the browser can
// read (Gamepad API), forwarded to the engine as input.
//
// Only a screen with "controller input" on acts on keys and encoders and
// forwards gamepads, so two open screens never run a key twice. It is a
// setting of this browser; on by default on screen 1.

import { engine } from './engine.svelte';
import { screens } from './screen.svelte';
import { commandKey } from './commandKeys';
import { gamepadChanges } from './input';

const STORAGE_KEY = 'pult.controllerInput';

function initial(): boolean | null {
  try {
    const v = localStorage.getItem(STORAGE_KEY);
    return v === null ? null : v === '1';
  } catch { return null; }
}

class Controller {
  #takes = $state<boolean | null>(initial());
  /** Encoder bar's encoders, left to right (set by EncoderBar). */
  encoders: ((delta: number) => void)[] = [];
  /** Gamepads the browser sees, for the device list. */
  gamepads = $state<string[]>([]);
  private last = new Map<number, { buttons: number[]; axes: number[] }>();
  private polling = false;

  get takesInput(): boolean { return this.#takes ?? screens.number === 1; }
  set takesInput(on: boolean) {
    this.#takes = on;
    try { localStorage.setItem(STORAGE_KEY, on ? '1' : '0'); } catch { /* private mode */ }
  }

  /** `{type: "input", target: "key"|"encoder", …}` from the engine. */
  handle(msg: { target: string; key?: string; pressed?: boolean; index?: number; delta?: number }) {
    if (!this.takesInput) return;
    if (msg.target === 'key' && msg.pressed && msg.key) commandKey(msg.key)?.act();
    else if (msg.target === 'encoder' && msg.index && msg.delta) this.encoders[msg.index - 1]?.(msg.delta);
  }

  start() {
    if (typeof window === 'undefined' || !('getGamepads' in navigator)) return;
    const update = () => {
      this.gamepads = navigator.getGamepads().filter((g): g is Gamepad => !!g).map((g) => g.id);
      if (this.gamepads.length && !this.polling) { this.polling = true; requestAnimationFrame(() => this.poll()); }
    };
    window.addEventListener('gamepadconnected', update);
    window.addEventListener('gamepaddisconnected', update);
    update();
  }

  private poll() {
    const pads = navigator.getGamepads().filter((g): g is Gamepad => !!g);
    if (!pads.length) { this.polling = false; this.last.clear(); return; }
    for (const g of pads) {
      const buttons = g.buttons.map((b) => b.value);
      const prev = this.last.get(g.index);
      const changes = gamepadChanges(buttons, g.axes, prev);
      this.last.set(g.index, { buttons: buttons.map((v) => (v >= 0.5 ? 1 : 0)), axes: g.axes.map((v, i) => changes.find((c) => c.control.type === 'axis' && c.control.index === i)?.value ?? prev?.axes[i] ?? 0) });
      if (!this.takesInput || !engine.connected || !prev) continue;
      for (const c of changes) engine.fire({ cmd: 'input', device: g.id, control: c.control, value: c.value, raw: 0 });
    }
    requestAnimationFrame(() => this.poll());
  }
}

export const controller = new Controller();
