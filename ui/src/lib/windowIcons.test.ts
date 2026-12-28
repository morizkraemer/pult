import { describe, expect, it } from 'vitest';
import { pickAll, pickColumns, PICKER } from '../windows/registry';
import { hasIcon } from './windowIcons';

describe('Add window dialog', () => {
  it('every window has an icon', () => {
    expect(pickAll().filter((e) => !hasIcon(e.type)).map((e) => e.type)).toEqual([]);
  });
  it('sections share three columns, spare ones go to the longest', () => {
    expect(pickColumns(PICKER.Presets, 3)).toEqual([3]);
    expect(pickColumns(PICKER.Pools, 3)).toEqual([2, 1]);
    expect(pickColumns(PICKER.Tools, 3)).toEqual([1, 1, 1]);
  });
});
