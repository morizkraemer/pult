// What is open on this screen that Clear can close. Every pop-up says so
// with `clearCloses`; Clear closes the one opened last, one per press, the
// way Esc or its ✕ would, and only then gets to the programmer.

import { untrack } from 'svelte';

type Entry = { close: () => void; modal: boolean };

class Popups {
  #open = $state.raw<Entry[]>([]);
  get any() { return this.#open.length > 0; }
  /** The one on top blocks the desk (a question, a list, the calculator), so it goes before a typed line. */
  get modal() { return !!this.#open.at(-1)?.modal; }
  add(close: () => void, modal = false) {
    const e = { close, modal };
    this.#open = [...this.#open, e];
    return () => { this.#open = this.#open.filter((x) => x !== e); };
  }
  /** Closes the pop-up opened last; false when there is none. */
  closeTop(): boolean {
    const e = this.#open.at(-1);
    e?.close();
    return !!e;
  }
}

export const popups = new Popups();

/** Call while a component is set up: Clear runs `close` while `open()` is true. */
export function clearCloses(open: () => boolean, close: () => void, modal = false) {
  $effect(() => {
    if (open()) return untrack(() => popups.add(close, modal));
  });
}
