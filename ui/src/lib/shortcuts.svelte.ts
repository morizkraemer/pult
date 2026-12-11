// Keyboard shortcuts (MA3 onPC "ShCuts" next to the command line, F10).
// Off: the PC keyboard types into the command line. On: shortcut keys press
// command keys (S Store, C Clear, D Delete, L Label by default) or run a
// command, while unbound numbers, the dot, + - and Enter / Backspace / Esc
// still go to the command line, so "S 5 Enter" stores without spelling words.
// Like MA3 the shortcuts stand aside (and ShCuts turns red) while another
// text field has focus or a pop-up that takes typing is open.
// On/off is per browser; the list is kept in the show (show.ui.shortcuts),
// like MA3 keeps it in the user profile. Edited in Menu > Keyboard shortcuts.

import { commandKey, HOLD_MS } from './commandKeys';
import { calc } from './calc.svelte';
import { storePrefs } from './storePrefs.svelte';
import { ui } from './ui.svelte';
import { engine } from './engine.svelte';

const KEY = 'pult.shortcuts';

/** What a shortcut does: press a command key, or a command (run at once, or put on the line). */
export type ShortcutDoes = { key: string } | { cmd: string; run: boolean };
export type Shortcut = { key: string; does: ShortcutDoes };

/** The defaults (Moriz, 11 Dec): Load defaults brings these back. */
export const DEFAULTS: Shortcut[] = [
  { key: 's', does: { key: 'Store' } }, { key: 'c', does: { key: 'Clear' } },
  { key: 'd', does: { key: 'Delete' } }, { key: 'l', does: { key: 'Label' } },
];

/** Keys that never become shortcuts: F10 toggles them, modifiers alone are no key. */
const RESERVED = new Set(['f10', 'shift', 'control', 'alt', 'meta', 'capslock', 'tab', 'dead', 'unidentified', 'escape']);

export type KeyInfo = { key: string; shift?: boolean; ctrl?: boolean; meta?: boolean; alt?: boolean };

/** One name per key: "s", "shift+s", "f1", "enter", "5", "+". Shift counts
 * only for letters and named keys (for "+" or "!" it is part of the key). */
export function keyName(k: KeyInfo): string | null {
  if (k.ctrl || k.meta || k.alt) return null;
  const key = k.key === ' ' ? 'space' : k.key.toLowerCase();
  if (RESERVED.has(key)) return null;
  const named = k.key.length > 1 || /^[a-z]$/i.test(k.key);
  return k.shift && named ? `shift+${key}` : key;
}

/** How a key name reads on screen: "S", "Shift+S", "F1", "Enter", "Space", "+". */
export function keyText(name: string): string {
  const cap = (p: string) => (p.length === 1 ? p.toUpperCase() : (p[0].toUpperCase() + p.slice(1)).replace(/^(Arrow)(\w)/, (_, a, b) => a + b.toUpperCase()));
  return name.startsWith('shift+') ? `Shift+${cap(name.slice(6))}` : cap(name);
}
export function doesText(d: ShortcutDoes): string {
  return 'key' in d ? d.key : `${d.cmd}${d.run ? '' : ' …'}`;
}

/** What a key does with shortcuts on: a shortcut, eat it (an unbound
 * letter must not type), or pass it on (numbers, Enter, modifiers). */
export function decide(k: KeyInfo, list: Shortcut[]): { fire: Shortcut } | 'eat' | 'pass' {
  const name = keyName(k);
  if (name == null) return 'pass';
  const s = list.find((x) => x.key === name);
  if (s) return { fire: s };
  // Shift types through: Shift+letter puts the letter on the line (my call;
  // MA3's Shift = MA key has no meaning for Pult's keyboard yet).
  if (k.shift && /^[a-z]$/i.test(k.key)) return 'pass';
  if (/^[a-z]$/i.test(k.key)) return 'eat';
  return 'pass';
}

/** The list with `s` set: a shortcut on the same key is replaced, `old` (the edited one's key) removed. */
export function put(list: Shortcut[], s: Shortcut, old?: string): Shortcut[] {
  return [...list.filter((x) => x.key !== s.key && x.key !== old), s];
}

function isOtherText(el: Element | null): boolean {
  const h = el as HTMLElement | null;
  if (!h || h.id === 'cmdline') return false;
  return h.tagName === 'INPUT' || h.tagName === 'TEXTAREA' || h.isContentEditable;
}

function valid(v: unknown): Shortcut[] | null {
  if (!Array.isArray(v)) return null;
  return v.filter((s): s is Shortcut => !!s && typeof s.key === 'string' && !!s.does
    && (typeof s.does.key === 'string' || typeof s.does.cmd === 'string'));
}

class Shortcuts {
  on = $state(false);
  /** Another text field has focus (name pop-up, calculator, a sheet cell). */
  textFocus = $state(false);
  /** The editor is waiting for a key: it gets every key, nothing fires. */
  learning = $state<((name: string) => void) | null>(null);
  /** The show's list, else the defaults. */
  readonly list: Shortcut[] = $derived(valid(engine.show?.ui?.shortcuts) ?? DEFAULTS);
  constructor() {
    if (typeof localStorage === 'undefined') return;
    try { this.on = localStorage.getItem(KEY) === 'on'; } catch { /* private mode */ }
  }
  /** On, but standing aside for something that takes typing (red ShCuts). */
  get suspended(): boolean {
    return this.on && (this.textFocus || !!calc.req || storePrefs.open);
  }
  toggle() {
    this.on = !this.on;
    try { localStorage.setItem(KEY, this.on ? 'on' : 'off'); } catch { /* private mode */ }
  }
  /** Saves the list in the show (null = back to the defaults). */
  save(list: Shortcut[] | null) {
    return engine.send({ cmd: 'set_ui', key: 'shortcuts', value: list });
  }

  fire(s: Shortcut) {
    if ('cmd' in s.does) {
      if (s.does.run) { void ui.run(s.does.cmd); return; }
      ui.type(s.does.cmd);
    } else {
      commandKey(s.does.key)?.act();
    }
    // Typed numbers follow: "Store" + 5 must read "Store 5", not "Store5".
    if (ui.line && !/\s$/.test(ui.line)) ui.line += ' ';
  }

  private held: { key: string; t: ReturnType<typeof setTimeout> } | null = null;
  install() {
    document.addEventListener('focusin', () => (this.textFocus = isOtherText(document.activeElement)));
    document.addEventListener('focusout', () => queueMicrotask(() => (this.textFocus = isOtherText(document.activeElement))));
    // Capture: runs before the command line's own key handler and typing.
    window.addEventListener('keydown', (e) => {
      if (this.learning) {
        e.preventDefault(); e.stopPropagation();
        if (e.repeat) return;
        if (e.key === 'Escape') { this.learning = null; return; }
        const n = keyName({ key: e.key, shift: e.shiftKey, ctrl: e.ctrlKey, meta: e.metaKey, alt: e.altKey });
        if (n) { const f = this.learning; this.learning = null; f(n); }
        return;
      }
      if (e.key === 'F10') { e.preventDefault(); if (!e.repeat) this.toggle(); return; }
      if (!this.on || this.suspended || isOtherText(e.target as Element)) return;
      const d = decide({ key: e.key, shift: e.shiftKey, ctrl: e.ctrlKey, meta: e.metaKey, alt: e.altKey }, this.list);
      if (d === 'pass') return;
      e.preventDefault();
      if (d === 'eat' || e.repeat) return;
      this.fire(d.fire);
      // Holding a key's shortcut does the key's hold (S: Store settings), like the screen key.
      const hold = 'key' in d.fire.does ? commandKey(d.fire.does.key)?.hold : undefined;
      if (hold) this.held = { key: e.key.toLowerCase(), t: setTimeout(() => { this.held = null; hold(); }, HOLD_MS) };
    }, true);
    window.addEventListener('keyup', (e) => {
      if (this.held && e.key.toLowerCase() === this.held.key) { clearTimeout(this.held.t); this.held = null; }
    }, true);
  }
}

export const shortcuts = new Shortcuts();
