// A new UI build on pultd (after an update) reaches every screen without
// anyone pressing reload: the page reloads itself at the next quiet moment,
// so it never jumps away under a finger or a running command. Views, scroll
// positions and the open menu come back (uiMemory); the programmer and the
// show live in pultd and are not touched.

import { engine } from './engine.svelte';

/** Nothing touched, typed or sent to pultd from this screen for this long. */
const QUIET_MS = 3000;

export function installUiReload() {
  let last = performance.now();
  let pressed = false;
  const seen = () => { last = performance.now(); };
  const opts = { capture: true, passive: true };
  window.addEventListener('pointerdown', () => { pressed = true; seen(); }, opts);
  for (const t of ['pointerup', 'pointercancel']) window.addEventListener(t, () => { pressed = false; seen(); }, opts);
  for (const t of ['keydown', 'wheel', 'pointermove']) window.addEventListener(t, seen, opts);
  setInterval(() => {
    if (!engine.newUi || pressed) return;
    const now = performance.now();
    if (now - last < QUIET_MS || now - engine.lastChange < QUIET_MS) return;
    location.reload();
  }, 500);
}
