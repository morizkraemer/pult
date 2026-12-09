import { beforeEach, describe, expect, it, vi } from 'vitest';

// Fresh module per test so the constructor reads the stored state again.
const store = new Map<string, string>();
beforeEach(() => {
  store.clear();
  vi.stubGlobal('localStorage', {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => void store.set(k, v),
  });
  vi.resetModules();
});

describe('keysPopup', () => {
  it('toggles, moves and docks, and remembers it', async () => {
    const { keysPopup } = await import('./keysPopup.svelte');
    expect(keysPopup.open).toBe(false);
    keysPopup.toggle();
    keysPopup.moveTo(100, 40);
    expect(JSON.parse(store.get('pult.keysPopup')!)).toEqual({ open: true, x: 100, y: 40 });
    vi.resetModules();
    const again = (await import('./keysPopup.svelte')).keysPopup;
    expect([again.open, again.x, again.y]).toEqual([true, 100, 40]);
    again.dock();
    again.close();
    expect(JSON.parse(store.get('pult.keysPopup')!)).toEqual({ open: false, x: null, y: null });
  });

  it('survives a broken stored value', async () => {
    store.set('pult.keysPopup', '{nope');
    const { keysPopup } = await import('./keysPopup.svelte');
    expect(keysPopup.open).toBe(false);
  });
});
