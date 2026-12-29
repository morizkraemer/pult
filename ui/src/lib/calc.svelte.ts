// The calculator pop-up (MA3 Calculator): one pop-up that every number
// field in Pult opens. A caller describes the value; Please hands the
// parsed number (and a Thru end, when allowed) back to it.

import { tick } from 'svelte';
import { parseCalc, parseCalcSplit, type CalcKind } from './calcParse';
import { focus, stepper } from './focus.svelte';
import { addressEntry } from './patch';

/** `image`: a wheel slot picture (gobo) drawn left of the label. */
export type CalcKey = { label: string; sub?: string; image?: string; run: () => void };

export type CalcRequest = {
  /** "Edit <title>" in the title bar, as on MA3. */
  title: string;
  /** Value layer, shown first in brackets (MA3: [Absolute]). */
  layer?: string;
  /** What it applies to (Group 6 · 6 fixtures). */
  context?: string;
  kind?: CalcKind;
  value: number | null;
  min?: number;
  max?: number;
  /** Shown after the range and the value: %, s, BPM, °. */
  unit?: string;
  integer?: boolean;
  /** Allow "a Thru b" (a spread over the selection). */
  thru?: boolean;
  specials?: CalcKey[];
  presets?: CalcKey[];
  channelSets?: CalcKey[];
  /** Number readouts (MA3 readout button): each shows the value its own way. */
  readouts?: { label: string; to: (v: number) => number; from: (d: number) => number; integer?: boolean }[];
  /** Where it was opened, so the pop-up sits next to it. */
  anchor?: DOMRect;
  apply: (value: number, thru?: number) => void;
  /** The value is text on number keys, not a number (a DMX address: 1.250 is
   *  channel 250, not 1.25). Replaces `value` / `apply`; `text` is the start. */
  typed?: { check: (text: string) => string | null; step: (text: string, n: number) => string; apply: (text: string) => void };
  /** After Please: the next field of the form (data-advance). */
  next?: () => void;
  /** Text to start with instead of the value (a split time "0/5"). */
  text?: string;
  /** MA3 split time in/out ("0/5", "2/", "/5"): when set, the / key shows
   *  and Please hands back in and out. `out` null = linked to in (a plain
   *  time), undefined = unchanged; `in` undefined = unchanged. */
  split?: (inV: number | undefined, out: number | null | undefined) => void;
  /** An empty value is allowed: Please with nothing typed runs this (e.g. a
   *  line's fade back to "follow the cue"). Also shown as a special key. */
  clear?: CalcKey;
};

class Calc {
  req = $state.raw<CalcRequest | null>(null);
  error = $state('');
  /** Set by the open pop-up: Please with what is typed, and a controller turn on the typed number. */
  please: (() => void) | null = null;
  nudge: ((delta: number) => void) | null = null;
  open(r: CalcRequest) { this.error = ''; this.req = r; }
  close() { this.req = null; this.error = ''; }
  /** Parses `text` in the readout `ro` and applies it. Returns true when done. */
  submit(text: string, ro = 0): boolean {
    const r = this.req, done = this.#take(text, ro);
    if (done) r?.next?.();
    return done;
  }
  #take(text: string, ro: number): boolean {
    const r = this.req;
    if (!r) return false;
    if (r.typed) {
      const t = text.trim(), wrong = r.typed.check(t);
      if (wrong) { this.error = wrong; return false; }
      this.close();
      r.typed.apply(t);
      return true;
    }
    const R = r.readouts?.[ro];
    if (r.clear && !text.trim()) { this.close(); r.clear.run(); return true; }
    if (text.includes('/')) {
      if (!r.split) { this.error = 'No in/out split here'; return false; }
      const t = parseCalcSplit(text, { kind: r.kind, min: r.min, max: r.max });
      if (!t.ok) { this.error = t.error; return false; }
      this.close();
      r.split(t.in, t.out);
      return true;
    }
    const res = parseCalc(text, {
      kind: r.kind,
      old: r.value === null ? null : R ? R.to(r.value) : r.value,
      integer: R ? R.integer : r.integer,
    });
    if (!res.ok) { this.error = res.error; return false; }
    if (res.thru !== undefined && !r.thru) { this.error = 'Thru does not apply here'; return false; }
    const back = (v: number) => {
      let x = R ? R.from(v) : v;
      if (r.integer) x = Math.round(x);
      if (r.min !== undefined) x = Math.max(r.min, x);
      if (r.max !== undefined) x = Math.min(r.max, x);
      return x;
    };
    this.close();
    // A plain time on a split value sets in and links out to it (MA3).
    if (r.split && res.thru === undefined) { r.split(back(res.value), null); return true; }
    r.apply(back(res.value), res.thru === undefined ? undefined : back(res.thru));
    return true;
  }
}

export const calc = new Calc();

// ---- Every plain number field opens it too
// <input type="number"> and inputs with inputmode decimal / numeric open the
// calculator on tap or click instead of the on-screen keyboard. Keyboard
// focus (Tab) still types straight in. data-calc="off" opts a field out;
// data-calc-title / -kind (time, address) / -unit describe it.

export function isCalcInput(el: EventTarget | null): el is HTMLInputElement {
  if (!(el instanceof HTMLInputElement) || el.disabled || el.readOnly) return false;
  if (el.dataset.calc === 'off') return false;
  return el.type === 'number' || el.inputMode === 'decimal' || el.inputMode === 'numeric';
}

function titleOf(el: HTMLInputElement): string {
  return el.dataset.calcTitle
    ?? el.getAttribute('aria-label')
    ?? el.closest('label')?.querySelector('.n')?.textContent?.trim()
    ?? el.closest('label')?.textContent?.trim()
    ?? 'Value';
}

const num = (s: string | null | undefined) => {
  if (s === null || s === undefined || s.trim() === '') return undefined;
  const n = Number(s);
  return Number.isFinite(n) ? n : undefined;
};

function setInput(el: HTMLInputElement, v: number | string) {
  if (el.value === String(v)) return; // Please on an unchanged value changes nothing
  // Through the native setter so bind:value and onchange both see it.
  const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
  set?.call(el, String(v));
  el.dispatchEvent(new Event('input', { bubbles: true }));
  el.dispatchEvent(new Event('change', { bubbles: true }));
}

let ids = 0;
const idOf = new WeakMap<HTMLInputElement, string>();

/** The field becomes the focused value: a browse encoder steps it. */
export function focusInput(el: HTMLInputElement) {
  if (!idOf.has(el)) idOf.set(el, `input:${++ids}`);
  const stepN = num(el.getAttribute('step'));
  const time = el.dataset.calcKind === 'time';
  const by = stepN && stepN > 0 ? stepN : time ? 0.1 : 1;
  const steps = stepper(0.01);
  const lo = num(el.getAttribute('min')), hi = num(el.getAttribute('max'));
  focus.set({
    id: idOf.get(el)!,
    label: titleOf(el),
    text: () => (el.isConnected ? el.value || el.placeholder || '–' : 'gone'),
    turn: (d) => {
      const n = steps(d);
      if (!n || !el.isConnected || el.disabled) return;
      if (el.dataset.calcKind === 'address') return setInput(el, addressEntry.step(el.value, n));
      let v = (num(el.value) ?? num(el.placeholder) ?? 0) + n * by;
      if (lo !== undefined) v = Math.max(lo, v);
      if (hi !== undefined) v = Math.min(hi, v);
      setInput(el, Math.round(v * 1000) / 1000);
    },
    calc: () => { if (el.isConnected) openForInput(el); },
  });
}

/** The calculator for a DMX address (universe.address); empty = unpatched. */
export function addressRequest(o: { title: string; context?: string; text: string; anchor?: DOMRect; apply: (text: string) => void; specials?: CalcKey[] }): CalcRequest {
  return {
    title: o.title, context: o.context, text: o.text, anchor: o.anchor, value: null, unit: 'universe.address', apply: () => {},
    typed: { ...addressEntry, apply: o.apply },
    specials: [...(o.specials ?? []), { label: 'Unpatched', run: () => o.apply('') }],
  };
}

/** Please / Enter in a form marked data-advance goes on to its next field: the
 *  calculator for a number, the caret for text, last the key marked data-advance-end. */
export async function advance(from: HTMLInputElement) {
  const form = from.closest('[data-advance]');
  if (!form) return;
  await tick(); // the next field may follow from this one (First FID from Count)
  const all = [...form.querySelectorAll<HTMLElement>('input:not(:disabled), [data-advance-end]')];
  const next = all[all.indexOf(from) + 1];
  if (!next) return;
  if (isCalcInput(next)) return openForInput(next);
  next.focus();
  if (next instanceof HTMLInputElement) next.select();
}

export function openForInput(el: HTMLInputElement) {
  const step = el.getAttribute('step');
  const stepN = num(step);
  focusInput(el);
  if (el.dataset.calcKind === 'address') return calc.open({ ...addressRequest({ title: titleOf(el), text: el.value, anchor: el.getBoundingClientRect(), apply: (t) => setInput(el, t) }), next: () => void advance(el) });
  calc.open({
    title: titleOf(el),
    kind: el.dataset.calcKind === 'time' ? 'time' : 'number',
    value: num(el.value) ?? num(el.placeholder) ?? null,
    min: num(el.getAttribute('min')),
    max: num(el.getAttribute('max')),
    unit: el.dataset.calcUnit,
    integer: el.type === 'number' && step !== 'any' && (stepN === undefined || Number.isInteger(stepN)),
    anchor: el.getBoundingClientRect(),
    apply: (v) => setInput(el, v),
    next: () => void advance(el),
    // data-calc-clear="<label>": the field may be emptied (Please with nothing typed, or the key).
    ...(el.dataset.calcClear ? (() => { const k = { label: el.dataset.calcClear, run: () => setInput(el, '') }; return { clear: k, specials: [k] }; })() : {}),
  });
}

let installed = false;
export function installCalcInputs() {
  if (installed || typeof document === 'undefined') return;
  installed = true;
  let pressed: HTMLInputElement | null = null;
  document.addEventListener('pointerdown', (e) => {
    pressed = null;
    if (e.button !== 0 || !isCalcInput(e.target) || document.activeElement === e.target) return;
    // No focus, so no on-screen keyboard; the click opens the calculator.
    e.preventDefault();
    pressed = e.target;
  }, true);
  document.addEventListener('click', (e) => {
    if (!pressed || e.target !== pressed) return;
    const el = pressed;
    pressed = null;
    e.preventDefault();
    openForInput(el);
  }, true);
}
