// MA3 Store Settings (hold Store ~1 s, or Menu › Store settings): the
// defaults every Store starts from. Changes apply at once; Save prefs keeps
// them for this screen (MA3 keeps them per user), Load prefs brings the
// saved ones back.

import { screens } from './screen.svelte';
import type { StoreDefaults } from './commandline';

export const FACTORY: StoreDefaults = { ifNotEmpty: 'ask', cueOnly: false, shield: 'off', skipTracked: false, presetMode: 'selective' };

const key = () => `pult.storePrefs.${screens?.number ?? 1}`;

function saved(): StoreDefaults {
  try {
    const v = JSON.parse(localStorage.getItem(key()) ?? 'null');
    return v && typeof v === 'object' ? { ...FACTORY, ...v } : { ...FACTORY };
  } catch {
    return { ...FACTORY };
  }
}

class StorePrefs {
  /** Starts from this screen's saved prefs. */
  current = $state<StoreDefaults>(saved());
  /** The Store settings pop-up is open. */
  open = $state(false);

  get(): StoreDefaults { return this.current; }
  set<K extends keyof StoreDefaults>(k: K, v: StoreDefaults[K]) { this.current = { ...this.current, [k]: v }; }
  save() { try { localStorage.setItem(key(), JSON.stringify(this.current)); } catch { /* private mode */ } }
  load() { this.current = saved(); }
}

export const storePrefs = new StorePrefs();
