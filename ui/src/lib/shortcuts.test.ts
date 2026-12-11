import { describe, it, expect } from 'vitest';
import { decide, keyName, keyText, put, DEFAULTS, type Shortcut } from './shortcuts.svelte';
import { commandKey } from './commandKeys';

const fired = (d: ReturnType<typeof decide>) => (typeof d === 'object' ? d.fire.does : d);

describe('keyboard shortcuts', () => {
  it('defaults map S C D L to command keys that exist', () => {
    expect(fired(decide({ key: 's' }, DEFAULTS))).toEqual({ key: 'Store' });
    expect(fired(decide({ key: 'C' }, DEFAULTS))).toEqual({ key: 'Clear' });
    expect(fired(decide({ key: 'd' }, DEFAULTS))).toEqual({ key: 'Delete' });
    expect(fired(decide({ key: 'l' }, DEFAULTS))).toEqual({ key: 'Label' });
    for (const s of DEFAULTS) expect(commandKey((s.does as { key: string }).key)).toBeTruthy();
  });
  it('lets unbound numbers, dot, + - and editing keys through to the command line', () => {
    for (const key of ['1', '0', '.', '+', '-', ' ', 'Enter', 'Backspace', 'Escape', 'ArrowUp']) expect(decide({ key }, DEFAULTS)).toBe('pass');
  });
  it('eats unbound letters so nothing half-typed lands on the line', () => {
    expect(decide({ key: 'x' }, DEFAULTS)).toBe('eat');
  });
  it('leaves modifier combos and unbound Shift+letter alone', () => {
    expect(decide({ key: 's', meta: true }, DEFAULTS)).toBe('pass');
    expect(decide({ key: 'c', ctrl: true }, DEFAULTS)).toBe('pass');
    expect(decide({ key: 'S', shift: true }, DEFAULTS)).toBe('pass');
  });
  it('fires user shortcuts: Shift+letter, F keys, numbers, commands', () => {
    const list: Shortcut[] = [...DEFAULTS, { key: 'shift+s', does: { key: 'Update' } }, { key: 'f1', does: { cmd: 'Go+ Executor 1.1', run: true } }, { key: '5', does: { key: 'Fixture' } }];
    expect(fired(decide({ key: 'S', shift: true }, list))).toEqual({ key: 'Update' });
    expect(fired(decide({ key: 'F1' }, list))).toEqual({ cmd: 'Go+ Executor 1.1', run: true });
    expect(fired(decide({ key: '5' }, list))).toEqual({ key: 'Fixture' });
  });
  it('names keys once and reads them back', () => {
    expect(keyName({ key: 'S', shift: true })).toBe('shift+s');
    expect(keyName({ key: '+', shift: true })).toBe('+');
    expect(keyName({ key: ' ' })).toBe('space');
    expect(keyName({ key: 'F10' })).toBeNull();
    expect(keyName({ key: 'Escape' })).toBeNull();
    expect(keyName({ key: 'Shift', shift: true })).toBeNull();
    expect(keyText('shift+s')).toBe('Shift+S');
    expect(keyText('f1')).toBe('F1');
    expect(keyText('arrowup')).toBe('ArrowUp');
    expect(keyText('+')).toBe('+');
  });
  it('put replaces a shortcut on the same key and the edited one', () => {
    const a = put(DEFAULTS, { key: 'c', does: { key: 'Copy' } });
    expect(a.filter((s) => s.key === 'c')).toEqual([{ key: 'c', does: { key: 'Copy' } }]);
    const b = put(DEFAULTS, { key: 'x', does: { key: 'Store' } }, 's');
    expect(b.some((s) => s.key === 's')).toBe(false);
    expect(b.length).toBe(4);
  });
});
