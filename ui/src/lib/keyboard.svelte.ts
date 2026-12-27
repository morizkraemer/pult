// Pult's own screen keyboard (canvas "Label pop-up + screen keyboard"):
// Full (docked along the bottom), Compact (letters only, in the pop-up or
// docked small) or Hidden (a hardware keyboard, or the OS keyboard on touch).
// One keyboard types into whatever text field it was opened for.

import { device } from './device.svelte';
import type { KeyLayer } from './keyLayout';

export type KbMode = 'full' | 'compact' | 'hidden';
type Field = HTMLInputElement | HTMLTextAreaElement;

const STORE = 'pult.keyboard';

/** Compact on a touchscreen (Moriz, 9 Dec), hidden without touch; Full is one key away. */
export function defaultMode(touch: boolean): KbMode {
  return touch ? 'compact' : 'hidden';
}

function load(): KbMode | null {
  try {
    const v = localStorage.getItem(STORE);
    return v === 'full' || v === 'compact' || v === 'hidden' ? v : null;
  } catch { return null; }
}

class Keyboard {
  /** The field the keys type into. */
  target = $state.raw<Field | null>(null);
  /** Shown along the bottom of the screen (command line, text fields, Full in a pop-up). */
  docked = $state(false);
  #mode = $state<KbMode | null>(null);
  layer = $state<KeyLayer>('abc');
  shift = $state(false);
  /** Enter / OK: what the field's owner wants (run the line, store the name). */
  onEnter: (() => void) | null = null;
  onClose: (() => void) | null = null;

  /** Chosen by the operator (remembered on this screen), else the device default. */
  get mode(): KbMode {
    return this.#mode ?? load() ?? defaultMode(device.touch);
  }
  set mode(m: KbMode) {
    this.#mode = m;
    try { localStorage.setItem(STORE, m); } catch { /* private mode */ }
  }
  /** The visible size to use when the keyboard is asked for while hidden. */
  get shown(): 'full' | 'compact' {
    const m = this.mode;
    return m === 'full' ? 'full' : 'compact';
  }

  /** Starts typing into `el`. `dock` puts the keyboard along the bottom. */
  attach(el: Field, opts: { dock?: boolean; onEnter?: () => void; onClose?: () => void } = {}) {
    this.target = el;
    this.docked = !!opts.dock;
    this.onEnter = opts.onEnter ?? null;
    this.onClose = opts.onClose ?? null;
    this.layer = 'abc';
    this.autoShift();
  }
  detach(el?: Field) {
    if (el && this.target !== el) return;
    this.target = null;
    this.docked = false;
    this.onEnter = null;
    this.onClose = null;
  }
  /** Capital first letter, as a phone does: empty field or all of it selected. */
  autoShift() {
    const t = this.target;
    // No capital first letter in a password.
    this.shift = !!t && t.type !== 'password' && (t.value === '' || (t.selectionStart === 0 && t.selectionEnd === t.value.length));
  }

  private edit(fn: (v: string, a: number, b: number) => [string, number]) {
    const t = this.target;
    if (!t) return;
    const a = t.selectionStart ?? t.value.length, b = t.selectionEnd ?? a;
    const [v, at] = fn(t.value, a, b);
    if (v !== t.value) {
      t.value = v;
      t.dispatchEvent(new Event('input', { bubbles: true }));
    }
    t.setSelectionRange(at, at);
  }

  type(text: string) {
    const ch = this.shift && (this.layer === 'abc' || this.layer === 'accents') && text !== 'ß' ? text.toUpperCase() : text;
    this.edit((v, a, b) => [v.slice(0, a) + ch + v.slice(b), a + ch.length]);
    if (this.shift) this.shift = false;
  }
  back() { this.edit((v, a, b) => (a !== b ? [v.slice(0, a) + v.slice(b), a] : a > 0 ? [v.slice(0, a - 1) + v.slice(a), a - 1] : [v, 0])); }
  del() { this.edit((v, a, b) => (a !== b ? [v.slice(0, a) + v.slice(b), a] : [v.slice(0, a) + v.slice(a + 1), a])); }
  move(d: -1 | 1) {
    this.edit((v, a, b) => {
      // A selection collapses to its edge first, as on a computer.
      if (a !== b) return [v, d < 0 ? a : b];
      return [v, Math.max(0, Math.min(v.length, a + d))];
    });
  }
  home() { this.edit((v) => [v, 0]); }
  end() { this.edit((v) => [v, v.length]); }
  clear() { this.edit(() => ['', 0]); this.autoShift(); }
  enter() {
    if (this.onEnter) { this.onEnter(); return; }
    const t = this.target;
    if (t instanceof HTMLInputElement && t.form) { t.form.requestSubmit(); return; }
    // Let go first: Enter may open the next field, which must keep the focus.
    if (t) this.detach(t);
    t?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    t?.blur();
  }
  /** The keyboard's own hide key. */
  hide() {
    this.mode = 'hidden';
    const close = this.onClose;
    if (this.docked && close) close();
  }
}

export const keyboard = new Keyboard();

/** Text fields that get the screen keyboard on a touchscreen (not number fields: those get the calculator). */
function isTextField(t: EventTarget | null): t is Field {
  if (t instanceof HTMLTextAreaElement) return t.dataset.osk !== 'off' && !t.readOnly;
  if (!(t instanceof HTMLInputElement)) return false;
  if (t.dataset.osk === 'off' || t.readOnly || t.disabled) return false;
  if (!['text', 'search', ''].includes(t.type)) return false;
  // Number fields open the calculator; one opted out of it types here.
  return !['decimal', 'numeric'].includes(t.inputMode) || t.dataset.calc === 'off';
}

/** A press on the keyboard itself, just now. On touch, a tap on a key (or
 * between keys) can move the focus off the field although the key cancels
 * its pointerdown; that must not put the keyboard away. */
let pressedKeyboard = 0;
export function keyboardPressed() { pressedKeyboard = performance.now(); }
const justPressed = () => performance.now() - pressedKeyboard < 800;

let installed = false;
/** Every text field on a touchscreen types with the screen keyboard (docked), unless it is hidden. */
export function installKeyboardInputs() {
  if (installed || typeof document === 'undefined') return;
  installed = true;
  document.addEventListener('focusin', (e) => {
    const t = e.target;
    if (!device.touch || !isTextField(t) || keyboard.mode === 'hidden') return;
    if (keyboard.target === t) return;
    // No OS keyboard over the desk: Pult's keys type.
    t.inputMode = 'none';
    keyboard.attach(t, { dock: true });
  });
  document.addEventListener('focusout', (e) => {
    const t = e.target;
    if (!isTextField(t) || keyboard.target !== t) return;
    // Keys keep the focus (pointerdown is cancelled), so losing it means the
    // operator moved on: put the keyboard away.
    setTimeout(() => {
      const a = document.activeElement;
      if (a === t || keyboard.target !== t) return;
      // Focus went to the keyboard (or nowhere) from a key press: give it back.
      if (t.isConnected && (justPressed() || (a instanceof Element && a.closest('[data-osk-root]')))) {
        t.focus({ preventScroll: true });
        return;
      }
      keyboard.detach(t);
    }, 0);
  });
}
