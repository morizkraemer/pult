// Controllers on this screen: command keys and encoder turns the engine
// passes on from bound hardware, and gamepads, which only the browser can
// read (Gamepad API), forwarded to the engine as input.
//
// Exactly one screen acts on keys and encoders, MA3-like: every screen
// with "controller input" on asks pultd (input_claim), pultd picks one (the
// screen where it was turned on last; a screen that connects or reloads
// never takes it from another) and sends each key and turn to that screen
// only (`to`). It is a setting of this browser per screen number; on by
// default on screen 1.
//
// Command keys (Store, Clear, Please …) go to the screen you type on: when
// the screen that took the controller shows no command line (an encoder
// screen), pultd sends them to one that does (`input_keys`), so the other
// screen keeps its Store and Clear (Moriz, 19 Dec).

import { cursor, LIST_CURSOR } from './cursor.svelte';
import { SvelteSet } from 'svelte/reactivity';
import { engine } from './engine.svelte';
import { screens } from './screen.svelte';
import { openCueList } from './cueList.svelte';
import { ui } from './ui.svelte';
import { commandKey, HOLD_MS } from './commandKeys';
import { gamepadChanges } from './input';
import { popups } from './popups.svelte';
import { focus } from './focus.svelte';
import { calc } from './calc.svelte';
import { rights } from './rights.svelte';

/** Two knob pushes within this = Coarse / Fine. */
const DOUBLE_MS = 350;
import { keyLights, type LightState } from './keyLights';

/** Per screen number: two windows of one browser on screens 1 and 2 must
 *  not share it. */
const storageKey = (screen: number) => `pult.controllerInput.${screen}`;

function stored(screen: number): boolean | null {
  try {
    // Before 17 Dec one setting for all screens of a browser: screen 1 keeps it.
    const v = localStorage.getItem(storageKey(screen)) ?? (screen === 1 ? localStorage.getItem('pult.controllerInput') : null);
    return v === null ? null : v === '1';
  } catch { return null; }
}

class Controller {
  /** Bumped when this browser's setting changes (localStorage isn't reactive). */
  #rev = $state(0);
  /** This screen's connection, as pultd numbers it (input_claim reply). */
  #client = $state<number | null>(null);
  /** Encoder bar's encoders, left to right (set by EncoderBar). */
  encoders: ((delta: number) => void)[] = [];
  private lastCalc = 0;
  /** Encoders (1-6) whose attribute has a programmer value (set by EncoderBar). */
  marked = $state<number[]>([]);
  /** Encoder bar's calculators, left to right (set by EncoderBar): a knob's push in Encoders mode. */
  calcs: (() => void)[] = [];
  /** Command keys held on a controller: the on-screen key shows pressed. */
  held = new SvelteSet<string>();
  /** Encoder (1-6) a controller just turned, for a short flash. */
  turned = $state<number | null>(null);
  private turnTimer: ReturnType<typeof setTimeout> | undefined;
  private holdTimer: ReturnType<typeof setTimeout> | undefined;
  /** Gamepads the browser sees, for the device list. */
  gamepads = $state<string[]>([]);
  private last = new Map<number, { buttons: number[]; axes: number[] }>();
  private polling = false;

  /** This screen is set to take keys and encoders (this browser, this screen number). */
  get wantsInput(): boolean {
    void this.#rev;
    return stored(screens.number) ?? screens.number === 1;
  }
  /** This screen acts on keys and encoders: it wants them and pultd picked
   *  it (snapshot `input_owner`), so two screens never run a turn twice. */
  get takesInput(): boolean {
    if (!this.wantsInput) return false;
    const owner = engine.snap?.input_owner;
    return owner == null || owner === this.#client;
  }
  /** This screen shows a command line (pultd sends it the command keys
   *  when the screen with the encoders has none). */
  get hasCmdline(): boolean { return !!screens.screen.bars.commandLine && rights.canProgram; }
  /** Command keys act here: pultd picked this screen (snapshot
   *  `input_keys`; older pultd: the screen that takes input). */
  get takesKeys(): boolean {
    const snap = engine.snap;
    if (!snap || !('input_keys' in snap)) return this.takesInput;
    return snap.input_keys != null && snap.input_keys === this.#client;
  }
  /** Another screen has them although this one wants them. */
  get otherTakes(): boolean { return this.wantsInput && !this.takesInput; }
  /** On: this screen takes them now (from any other screen). Off: lets go. */
  set takesInput(on: boolean) {
    try { localStorage.setItem(storageKey(screens.number), on ? '1' : '0'); } catch { /* private mode */ }
    this.#rev++;
    this.claim(on, on);
  }

  private claim(on: boolean, take: boolean) {
    if (!engine.connected) return;
    engine.send({ cmd: 'input_claim', on, take, cmdline: this.hasCmdline })
      .then((r: { client?: number }) => { if (typeof r?.client === 'number') this.#client = r.client; })
      .catch((e) => console.warn('input_claim', e.message));
  }

  /** Tells pultd on every (re)connect and screen renumber whether this
   *  screen wants keys and encoders; never takes them from another screen. */
  private publishClaim() {
    $effect.root(() => {
      $effect(() => {
        const want = this.wantsInput;
        void this.hasCmdline;
        if (engine.connected) this.claim(want, false);
      });
    });
  }

  /** `{type: "input", target: "key"|"encoder", …}` from the engine. */
  handle(msg: { target: string; key?: string; pressed?: boolean; index?: number; delta?: number; text?: string; executor?: number; goto?: boolean; to?: number | null }) {
    // pultd names the one screen that acts (older pultd: none named).
    // A screen with a command line gets command keys without wanting input.
    if (msg.to != null ? msg.to !== this.#client || !(this.wantsInput || this.hasCmdline) : !this.takesInput) return;
    // An open Dropdown (cue list, pickers) takes the browse encoder and the
    // list cursor; the encoder push (Calc), Please and Cursor tap pick.
    if (cursor.modal) {
      if (msg.target === 'encoder' && (msg.index === 0 || msg.index === LIST_CURSOR) && msg.delta) { cursor.modal.move(msg.delta > 0 ? 1 : -1); return; }
      if (msg.target === 'key' && msg.pressed && (msg.key === 'Calc' || msg.key === 'Please' || msg.key === 'Cursor tap')) { cursor.modal.press(); return; }
    }
    // Double push of an encoder knob (Calc, Calc n): Coarse / Fine for every
    // encoder (the bar's RES); the calculator the first push opened closes.
    if (msg.target === 'key' && msg.pressed && msg.key && /^Calc( [1-6])?$/.test(msg.key)) {
      const now = Date.now();
      if (now - this.lastCalc < DOUBLE_MS) {
        this.lastCalc = 0;
        calc.close();
        ui.resolution = ui.resolution === 'fine' ? 'coarse' : 'fine';
        ui.echo = { text: ui.resolution === 'fine' ? 'Encoders: Fine' : 'Encoders: Coarse', error: false };
        return;
      }
      this.lastCalc = now;
    }
    if (msg.target === 'object' && msg.text) {
      // An executor key or pad pressed with a command typed: as a tap on it.
      void ui.object(msg.text, () => {});
    } else if (msg.target === 'select' && msg.executor != null) {
      // An executor key with MA3's Select function.
      ui.selectedExecutor = msg.executor;
    } else if (msg.target === 'cue_list' && msg.executor != null) {
      // An executor key with MA3's Load or Goto function: the cue list.
      openCueList(msg.executor, !!msg.goto);
    } else if (msg.target === 'key' && msg.key && /^Calc [1-6]$/.test(msg.key)) {
      // A knob's push in Encoders mode: its encoder's calculator; pushed again = Please.
      if (msg.pressed) { if (calc.req) calc.please?.(); else this.calcs[Number(msg.key.slice(5)) - 1]?.(); }
    } else if (msg.target === 'key' && msg.key) {
      const k = commandKey(msg.key);
      if (msg.pressed) {
        this.held.add(msg.key); k?.act();
        // Held about a second: the key's hold action (Store → Store settings).
        clearTimeout(this.holdTimer);
        if (k?.hold) { const key = msg.key; this.holdTimer = setTimeout(() => { if (this.held.has(key)) k.hold?.(); }, HOLD_MS); }
      } else { this.held.delete(msg.key); clearTimeout(this.holdTimer); }
    } else if (msg.target === 'encoder' && msg.index === 0 && msg.delta) {
      // Encoder 0 = the focused value (a browse encoder); with the
      // calculator open it steps the number typed there.
      if (calc.req) calc.nudge?.(msg.delta);
      else if (focus.cur) focus.turn(msg.delta);
      else ui.echo = { text: 'Tap a value first: the browse encoder turns the value you tapped last', error: false };
    } else if (msg.target === 'encoder' && msg.index === LIST_CURSOR && msg.delta) {
      // The list cursor (lib/cursor.svelte.ts): moves in the list used last.
      if (!cursor.turn(msg.delta)) ui.echo = { text: 'Scroll or tap a list first: the list cursor moves in the list used last', error: false };
    } else if (msg.target === 'encoder' && msg.index && msg.delta) {
      this.encoders[msg.index - 1]?.(msg.delta);
      this.turned = msg.index;
      clearTimeout(this.turnTimer);
      this.turnTimer = setTimeout(() => (this.turned = null), 150);
    }
  }

  /** What the key lights (keyLights.ts) are worked out from. */
  get lightState(): LightState {
    const st = engine.snap?.state;
    const p = st?.programmer;
    return {
      line: ui.line,
      // Phaser lines count too: a step chaser is all lines, no values.
      values: !!p && (Object.keys(p.values).length > 0 || p.lines.length > 0),
      inactive: !!p && (Object.keys(p.inactive_values ?? {}).length > 0 || !!p.inactive_lines?.length),
      selection: !!p?.selection.length,
      popup: popups.any,
      blind: st?.blind, preview: !!st?.preview, highlight: st?.highlight, freeze: st?.freeze,
    };
  }

  /** Sends the lights of keys bound to a controller to the engine, which
   *  shows them on the hardware. Only this screen if it takes input, only
   *  on change, and again after a reconnect. */
  /** While a pop-up list opened from an executor is open, that executor's
   *  controls work the list (pultd input_grab: turn = encoder 9, key =
   *  Cursor tap, which `handle` gives the open list). Refreshed every 2 s;
   *  pultd lets go by itself 5 s after the last refresh. */
  private publishGrab() {
    $effect.root(() => {
      $effect(() => {
        const owner = cursor.modalOpen && this.takesInput && engine.connected ? cursor.owner : null;
        if (owner == null) { engine.fire({ cmd: 'input_grab', executor: null }); return; }
        const send = () => engine.fire({ cmd: 'input_grab', executor: owner });
        send();
        const t = setInterval(send, 2000);
        return () => clearInterval(t);
      });
    });
  }

  private publishLights() {
    let last = '';
    $effect.root(() => {
      $effect(() => {
        if (!engine.connected) { last = ''; return; }
        // Key lights from the screen that gets the command keys, encoder
        // marks from the one that takes the encoders (may be two screens).
        const keys = this.takesKeys, encs = this.takesInput;
        if (!keys && !encs) { last = ''; return; }
        const msg: { cmd: string; lights?: unknown; typing?: boolean; encoders?: number[] } = { cmd: 'key_lights' };
        if (keys) {
          const labels = new Set<string>();
          for (const b of engine.show?.input?.bindings ?? []) if (b.target.kind === 'key') labels.add(b.target.key);
          msg.lights = keyLights(labels, this.lightState);
          // A typed command: executor keys and pads complete it instead of pressing.
          msg.typing = !!ui.line.trim() || !!ui.pick;
        }
        if (encs) msg.encoders = this.marked;
        const j = JSON.stringify(msg);
        if (j === last) return;
        last = j;
        engine.fire(msg);
      });
    });
  }

  start() {
    this.publishClaim();
    this.publishLights();
    this.publishGrab();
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
