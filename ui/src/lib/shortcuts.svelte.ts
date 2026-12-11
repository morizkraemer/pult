// Keyboard shortcuts (MA3 onPC "ShCuts" next to the command line, F10).
// Off: the PC keyboard types into the command line. On: letter keys press
// command keys (S Store, C Clear, D Delete, L Label), while numbers, the
// dot, + - and Enter / Backspace / Esc still go to the command line, so
// "S 5 Enter" stores cue 5 style lines without spelling words out.
// Like MA3 the shortcuts stand aside (and ShCuts turns red) while another
// text field has focus or a pop-up that takes typing is open: a name
// pop-up, the calculator, Store settings, Swipey. Per browser, like MA3's
// per-station setting.

import { commandKey, HOLD_MS } from './commandKeys';
import { calc } from './calc.svelte';
import { storePrefs } from './storePrefs.svelte';
import { swipey } from './swipey.svelte';
import { ui } from './ui.svelte';

const KEY = 'pult.shortcuts';

/** Letter -> command key label. A start (Moriz, 11 Dec); more can follow. */
export const SHORTCUTS: Record<string, string> = { s: 'Store', c: 'Clear', d: 'Delete', l: 'Label' };

export type KeyInfo = { key: string; shift?: boolean; ctrl?: boolean; meta?: boolean; alt?: boolean };
/** What a key does with shortcuts on: press a command key, eat it (an
 * unmapped letter must not type), or pass it on (numbers, Enter, modifiers). */
export function decide(k: KeyInfo): { fire: string } | 'eat' | 'pass' {
  if (k.ctrl || k.meta || k.alt) return 'pass';
  if (k.key.length !== 1) return 'pass';
  // Shift types through: Shift+letter puts the letter on the line (my call;
  // MA3's Shift = MA key has no meaning for Pult's keyboard yet).
  if (k.shift && /^[a-z]$/i.test(k.key)) return 'pass';
  const label = SHORTCUTS[k.key.toLowerCase()];
  if (label) return { fire: label };
  if (/^[a-z]$/i.test(k.key)) return 'eat';
  return 'pass';
}

function isOtherText(el: Element | null): boolean {
  const h = el as HTMLElement | null;
  if (!h || h.id === 'cmdline') return false;
  return h.tagName === 'INPUT' || h.tagName === 'TEXTAREA' || h.isContentEditable;
}

class Shortcuts {
  on = $state(false);
  /** Another text field has focus (name pop-up, calculator, a sheet cell). */
  textFocus = $state(false);
  constructor() {
    if (typeof localStorage === 'undefined') return;
    try { this.on = localStorage.getItem(KEY) === 'on'; } catch { /* private mode */ }
  }
  /** On, but standing aside for something that takes typing (red ShCuts). */
  get suspended(): boolean {
    return this.on && (this.textFocus || !!calc.req || storePrefs.open || !!swipey.open);
  }
  toggle() {
    this.on = !this.on;
    try { localStorage.setItem(KEY, this.on ? 'on' : 'off'); } catch { /* private mode */ }
  }

  private held: { key: string; t: ReturnType<typeof setTimeout> } | null = null;
  install() {
    document.addEventListener('focusin', () => (this.textFocus = isOtherText(document.activeElement)));
    document.addEventListener('focusout', () => queueMicrotask(() => (this.textFocus = isOtherText(document.activeElement))));
    // Capture: runs before the command line's own key handler and typing.
    window.addEventListener('keydown', (e) => {
      if (e.key === 'F10') { e.preventDefault(); if (!e.repeat) this.toggle(); return; }
      if (!this.on || this.suspended || isOtherText(e.target as Element)) return;
      const d = decide({ key: e.key, shift: e.shiftKey, ctrl: e.ctrlKey, meta: e.metaKey, alt: e.altKey });
      if (d === 'pass') return;
      e.preventDefault();
      if (d === 'eat' || e.repeat) return;
      const k = commandKey(d.fire);
      if (!k) return;
      k.act();
      // Typed numbers follow: "Store" + 5 must read "Store 5", not "Store5".
      if (ui.line && !/\s$/.test(ui.line)) ui.line += ' ';
      // Holding the letter does the key's hold (S: Store settings), like the screen key.
      if (k.hold) {
        const hold = k.hold;
        this.held = { key: e.key.toLowerCase(), t: setTimeout(() => { this.held = null; hold(); }, HOLD_MS) };
      }
    }, true);
    window.addEventListener('keyup', (e) => {
      if (this.held && e.key.toLowerCase() === this.held.key) { clearTimeout(this.held.t); this.held = null; }
    }, true);
  }
}

export const shortcuts = new Shortcuts();
