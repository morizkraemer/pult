// What this device may do (MA3-style rights). A device is a computer or tablet,
// whatever screens it opens. The engine keeps its rights and enforces them; the
// UI hides what would be refused. Set in Menu > Devices.

import { engine } from './engine.svelte';
import { screens } from './screen.svelte';
import type { Rights } from './types';

export const RIGHTS: { id: Rights; name: string; info: string }[] = [
  { id: 'full', name: 'Full', info: 'everything, also Patch, output, show loading and rights' },
  { id: 'program', name: 'Program', info: 'programmer, store, edit; no Patch, output or show loading' },
  { id: 'playback', name: 'Playback only', info: 'executors, faders, Go; views; nothing stored' },
];

/** The id this device keeps (one per browser, shared by its windows); null when it can't keep any. */
const KEY = 'pult.device';
export const deviceId: string | null = (() => {
  try {
    let id = localStorage.getItem(KEY);
    if (!id) {
      id = [...crypto.getRandomValues(new Uint8Array(12))].map((b) => b.toString(16).padStart(2, '0')).join('');
      localStorage.setItem(KEY, id);
    }
    return id;
  } catch { return null; }
})();

class DeviceRights {
  /** Connected from the console machine itself: always Full. */
  local = $state(false);

  get rights(): Rights { return (!this.local && deviceId && engine.snap?.limited?.[deviceId]) || 'full'; }
  get full() { return this.rights === 'full'; }
  get canProgram() { return this.rights !== 'playback'; }

  /** Tells the engine which device and screen this is (on connect and on renumber). */
  identify() {
    if (!engine.connected) return;
    engine.send({ cmd: 'identify', screen: screens.number, device: deviceName(), key: deviceId })
      .then((r: { local: boolean }) => { this.local = !!r?.local; })
      .catch(() => { /* older engine */ });
  }
}

function deviceName(): string {
  if (typeof navigator === 'undefined') return '';
  const ua = navigator.userAgent;
  const os = /iPhone/.test(ua) ? 'iPhone' : /iPad/.test(ua) ? 'iPad' : /Android/.test(ua) ? (/Mobile/.test(ua) ? 'Android phone' : 'Android tablet')
    : /Mac OS X/.test(ua) ? 'Mac' : /Windows/.test(ua) ? 'Windows' : /Linux/.test(ua) ? 'Linux' : 'Browser';
  const br = /Edg\//.test(ua) ? 'Edge' : /Chrome\//.test(ua) ? 'Chrome' : /Firefox\//.test(ua) ? 'Firefox' : /Safari\//.test(ua) ? 'Safari' : '';
  return br ? `${os} · ${br}` : os;
}

export const rights = new DeviceRights();
engine.onOpen.push(() => rights.identify());
