import { describe, it, expect } from 'vitest';
import { decide, SHORTCUTS } from './shortcuts.svelte';
import { commandKey } from './commandKeys';

describe('keyboard shortcuts', () => {
  it('maps S C D L to command keys that exist', () => {
    expect(decide({ key: 's' })).toEqual({ fire: 'Store' });
    expect(decide({ key: 'C' })).toEqual({ fire: 'Clear' });
    expect(decide({ key: 'd' })).toEqual({ fire: 'Delete' });
    expect(decide({ key: 'l' })).toEqual({ fire: 'Label' });
    for (const l of Object.values(SHORTCUTS)) expect(commandKey(l)).toBeTruthy();
  });
  it('lets numbers, dot, + - and editing keys through to the command line', () => {
    for (const key of ['1', '0', '.', '+', '-', ' ', 'Enter', 'Backspace', 'Escape', 'ArrowUp']) expect(decide({ key })).toBe('pass');
  });
  it('eats unmapped letters so nothing half-typed lands on the line', () => {
    expect(decide({ key: 'x' })).toBe('eat');
  });
  it('leaves modifier combos and Shift+letter alone', () => {
    expect(decide({ key: 's', meta: true })).toBe('pass');
    expect(decide({ key: 'c', ctrl: true })).toBe('pass');
    expect(decide({ key: 'S', shift: true })).toBe('pass');
  });
});
