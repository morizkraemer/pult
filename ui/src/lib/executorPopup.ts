// Executor settings as a pop-up: hold an executor's label, or Settings on a
// sequence that sits on one (MA3: long press opens the executor editor).
import { ui } from './ui.svelte';
import { screens } from './screen.svelte';

export function openExecutor(id: number) {
  ui.selectedExecutor = id;
  screens.popup = { kind: 'executor' };
}
