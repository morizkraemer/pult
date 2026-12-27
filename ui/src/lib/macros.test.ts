import { describe, expect, it } from 'vitest';
import { readMacros } from './macros';

describe('macro lines', () => {
  it('lines of older shows (plain strings) run', () => {
    expect(readMacros({ macros: [{ id: 1, name: 'a', lines: ['Clear', 'Wait 1'] }] })[0].lines)
      .toEqual([{ cmd: 'Clear', execute: true }, { cmd: 'Wait 1', execute: true }]);
  });
  it('keeps Execute off', () => {
    const lines = [{ cmd: 'Group 4 At', execute: false }, { cmd: 'Clear', execute: true }];
    expect(readMacros({ macros: [{ id: 1, name: 'a', lines }] })[0].lines).toEqual(lines);
  });
});
