import { describe, expect, it } from 'vitest';
import { poolMatch } from './poolSearch';

const t = (id: number, label: string) => ({ id, label });
describe('pool search', () => {
  it('matches names, any case, every word', () => {
    expect(poolMatch(t(3, 'Chorus hit'), 'chor')).toBe(true);
    expect(poolMatch(t(3, 'Chorus hit'), 'HIT chorus')).toBe(true);
    expect(poolMatch(t(3, 'Chorus hit'), 'chorus blue')).toBe(false);
    expect(poolMatch(t(3, 'Café blau'), 'cafe')).toBe(true);
  });
  it('matches numbers from the start of the object number', () => {
    expect(poolMatch(t(12, 'Encore'), '1')).toBe(true);
    expect(poolMatch(t(12, 'Encore'), '12')).toBe(true);
    expect(poolMatch(t(12, 'Encore'), '2')).toBe(false);
    expect(poolMatch(t(7, 'Drop 2'), '2')).toBe(true);
  });
  it('never matches empty slots', () => {
    expect(poolMatch(t(5, ''), '5')).toBe(false);
  });
});
