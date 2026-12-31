import { expect, it } from 'vitest';
import { pickTap } from './pickRule';

it('one choice: nothing to tap when set, else a tap takes it', () => {
  expect(pickTap([true])).toEqual({ does: 'nothing' });
  expect(pickTap([false])).toEqual({ does: 'take', to: 0 });
});
it('two fixed options switch, two things from the show open the list', () => {
  expect(pickTap([true, false], { fixed: true })).toEqual({ does: 'switch', to: 1 });
  expect(pickTap([false, true], { fixed: true })).toEqual({ does: 'switch', to: 0 });
  expect(pickTap([true, false])).toEqual({ does: 'list' });
});
it('mixed, empty, longer lists and lists with an extra row open', () => {
  expect(pickTap([false, false], { fixed: true })).toEqual({ does: 'list' });
  expect(pickTap([], { fixed: true })).toEqual({ does: 'list' });
  expect(pickTap([true, false, false], { fixed: true })).toEqual({ does: 'list' });
  expect(pickTap([false], { more: true })).toEqual({ does: 'list' });
});
