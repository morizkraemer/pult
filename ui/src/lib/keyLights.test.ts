import { describe, expect, it } from 'vitest';
import { keyLight, keyLights, type LightState } from './keyLights';

const idle: LightState = { line: '', values: false, selection: false };

describe('keyLight', () => {
  it('is dim with nothing going on', () => {
    expect(keyLights(['Clear', 'Store', 'Please', 'Oops', '7'], idle)).toEqual({
      Clear: 'dim', Store: 'dim', Please: 'dim', Oops: 'dim', '7': 'dim',
    });
  });

  it('lights Clear when there is something to clear', () => {
    expect(keyLight('Clear', { ...idle, line: '1 Thru' })).toBe('on');
    expect(keyLight('Clear', { ...idle, selection: true })).toBe('on');
    expect(keyLight('Clear', { ...idle, inactive: true })).toBe('on');
    expect(keyLight('Clear', { ...idle, values: true })).toBe('on');
    expect(keyLight('Clear', { ...idle, popup: true })).toBe('on');
  });

  it('lights the command being typed and blinks Please', () => {
    const s = { ...idle, line: 'Label Group 3 ' };
    expect(keyLight('Label', s)).toBe('on');
    expect(keyLight('Move', s)).toBe('dim');
    expect(keyLight('Please', s)).toBe('blink');
  });

  it('lights Store and Update when the programmer has values', () => {
    const s = { ...idle, values: true };
    expect(keyLight('Store', s)).toBe('on');
    expect(keyLight('Update', s)).toBe('on');
    // Typing another command: only that one is lit.
    expect(keyLight('Store', { ...s, line: 'Delete Cue 3' })).toBe('dim');
  });

  it('lights mode keys while the mode is on', () => {
    expect(keyLight('Blind', { ...idle, blind: true })).toBe('on');
    expect(keyLight('Highlt', idle)).toBe('dim');
  });
});
