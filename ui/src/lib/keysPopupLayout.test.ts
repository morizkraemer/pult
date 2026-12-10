import { describe, expect, it, vi } from 'vitest';
vi.mock('./engine.svelte', () => ({ engine: { fire: () => {}, snap: null } }));
import { COMMAND_KEYS } from './commandKeys';
import { POPUP_PAD, POPUP_PAGES } from './keysPopup.svelte';

describe('Command keys pop-up layout', () => {
  it('has every command key exactly once', () => {
    const placed = [...POPUP_PAGES.keys, ...POPUP_PAGES.options].flatMap((s) => s.keys).concat(POPUP_PAD);
    expect([...placed].sort()).toEqual(COMMAND_KEYS.map((k) => k.l).sort());
  });
  it('keeps sections to two rows of five', () => {
    for (const s of [...POPUP_PAGES.keys, ...POPUP_PAGES.options]) expect(s.keys.length).toBeLessThanOrEqual(10);
  });
});
