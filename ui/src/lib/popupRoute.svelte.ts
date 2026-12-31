// Configure display > Pop-ups: a screen can send the pop-ups it opens to
// another screen, e.g. an encoder screen next to the X-Touch sends executor
// settings, editors and the Store / Copy / Delete questions to the big screen.
// pultd passes them on (`popup_to`) to every browser on that screen number;
// with none there, the pop-up opens here after all.
// Stay here: pop-ups about this screen's own windows and views (Add window,
// window settings, Store view, Pages), and lists, the calculator and keyboards
// that open next to what was tapped.

import { engine } from './engine.svelte';
import { screens, type Popup, type Routed } from './screen.svelte';
import { ui } from './ui.svelte';
import { phaserEdit, type PhaserRef } from './phaserEdit.svelte';
import { help } from './help.svelte';

const STAY: NonNullable<Popup>['kind'][] = ['add', 'settings', 'store', 'pages', 'engine'];

/** Fills in what the pop-up needs from this screen. */
function withContext(w: Routed): Routed {
  const k = w.popup?.kind;
  if (k === 'executor') return { ...w, exec: ui.selectedExecutor };
  if (k === 'phaser') { const ref = phaserEdit.chosen; return { ...w, phaser: ref ? { ref, edit: phaserEdit.editing } : null }; }
  if (k === 'help') return { ...w, help: help.tab === 'search' ? help.query : undefined };
  return w;
}

/** Opens a pop-up here, whatever this screen's Pop-ups setting says. */
export function openHere(w: Routed) {
  if (w.exec !== undefined) ui.selectedExecutor = w.exec;
  if (w.phaser) phaserEdit.choose(w.phaser.ref as PhaserRef, w.phaser.edit);
  if (w.help !== undefined) { if (w.help) help.find(w.help); else help.tab = 'search'; }
  if (w.popup) screens.showHere(w.popup);
  for (const k of ['storeAsk', 'copyAsk', 'deleteAsk', 'poolSettings'] as const) if (w[k] != null) ui.askHere(k, w[k]);
}

screens.sendAway = (w) => {
  const to = screens.screen.bars.popups;
  if (!to || to === screens.number) return false;
  if (w.popup && STAY.includes(w.popup.kind)) return false;
  const what = withContext(w);
  engine.send({ cmd: 'popup_to', screen: to, what })
    .then((r: { delivered?: number }) => {
      if (r?.delivered) ui.echo = { text: `Pop-up opened on Screen ${to}`, error: false };
      else openHere(what);
    })
    .catch(() => openHere(what));
  return true;
};

engine.onPopup = (msg) => {
  if (msg.to !== screens.number || !msg.what) return;
  openHere(msg.what as Routed);
};
