// What this screen may do (MA3-style rights, per screen number). The engine
// enforces them; the UI hides what would be refused. Rights are set in
// Menu > Network, Connected screens, and stored in the show as ui.rights.

import { engine } from './engine.svelte';
import { screens } from './screen.svelte';
import type { Rights } from './types';

export const RIGHTS: { id: Rights; name: string; info: string }[] = [
  { id: 'full', name: 'Full', info: 'everything, also Patch, output, show loading and rights' },
  { id: 'program', name: 'Program', info: 'programmer, store, edit; no Patch, output or show loading' },
  { id: 'playback', name: 'Playback only', info: 'executors, faders, Go; views; nothing stored' },
];

/** Rights of a screen number by the show (`ui.rights`); missing = Full. */
export function rightsOf(ui: Record<string, unknown> | undefined, screen: number): Rights {
  const r = (ui?.rights as Record<string, unknown> | undefined)?.[String(screen)];
  return r === 'program' || r === 'playback' ? r : 'full';
}

class ScreenRights {
  /** Connected from the console machine itself: always Full. */
  local = $state(false);

  get rights(): Rights { return this.local ? 'full' : rightsOf(engine.show?.ui, screens.number); }
  get full() { return this.rights === 'full'; }
  get canProgram() { return this.rights !== 'playback'; }

  /** Tells the engine which screen this is (on connect and on renumber). */
  identify() {
    if (!engine.connected) return;
    engine.send({ cmd: 'identify', screen: screens.number, device: deviceName() })
      .then((r: { local: boolean }) => { this.local = !!r?.local; })
      .catch(() => { /* older engine */ });
  }

  /** Sets a screen's rights (Full screens only). */
  set(screen: number, r: Rights) {
    const cur = { ...((engine.show?.ui?.rights as Record<string, Rights> | undefined) ?? {}) };
    if (r === 'full') delete cur[String(screen)]; else cur[String(screen)] = r;
    return engine.send({ cmd: 'set_ui', key: 'rights', value: Object.keys(cur).length ? cur : null });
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

export const rights = new ScreenRights();
engine.onOpen.push(() => rights.identify());
