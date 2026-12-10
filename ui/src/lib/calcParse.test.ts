import { describe, expect, it } from 'vitest';
import { formatTime, parseCalc } from './calcParse';

describe('parseCalc', () => {
  it('reads numbers and clamps', () => {
    expect(parseCalc('50')).toEqual({ ok: true, value: 50 });
    expect(parseCalc('-12.5')).toEqual({ ok: true, value: -12.5 });
    expect(parseCalc('.5')).toEqual({ ok: true, value: 0.5 });
    expect(parseCalc('150', { min: 0, max: 100 })).toEqual({ ok: true, value: 100 });
    expect(parseCalc('2.6', { integer: true })).toEqual({ ok: true, value: 3 });
    expect(parseCalc('=40')).toEqual({ ok: true, value: 40 });
    expect(parseCalc('40 %')).toEqual({ ok: true, value: 40 });
  });
  it('scales the old value with %', () => {
    expect(parseCalc('% 50', { old: 50 })).toEqual({ ok: true, value: 25 });
    expect(parseCalc('%200', { old: 30, max: 100 })).toEqual({ ok: true, value: 60 });
  });
  it('spreads with Thru', () => {
    expect(parseCalc('0 Thru 100')).toEqual({ ok: true, value: 0, thru: 100 });
    expect(parseCalc('10 thru 20 thru 30').ok).toBe(false);
  });
  it('reads times', () => {
    const t = { kind: 'time' as const };
    expect(parseCalc('2.5', t)).toEqual({ ok: true, value: 2.5 });
    expect(parseCalc('1M30', t)).toEqual({ ok: true, value: 90 });
    expect(parseCalc('1 M 30', t)).toEqual({ ok: true, value: 90 });
    expect(parseCalc('1:30', t)).toEqual({ ok: true, value: 90 });
    expect(parseCalc('1:00:00', t)).toEqual({ ok: true, value: 3600 });
    expect(parseCalc('15f', t)).toEqual({ ok: true, value: 0.5 });
    expect(parseCalc('1h2m', t)).toEqual({ ok: true, value: 3720 });
  });
  it('rejects junk', () => {
    expect(parseCalc('abc').ok).toBe(false);
    expect(parseCalc('').ok).toBe(false);
    expect(parseCalc('1M x', { kind: 'time' }).ok).toBe(false);
  });
});

describe('formatTime', () => {
  it('formats readouts', () => {
    expect(formatTime(90, 's')).toBe('90');
    expect(formatTime(90, 'm:s')).toBe('1:30');
    expect(formatTime(65.5, 'm:s')).toBe('1:05.5');
    expect(formatTime(0.5, 'f')).toBe('15f');
    expect(parseCalc(formatTime(65.5, 'm:s'), { kind: 'time' })).toEqual({ ok: true, value: 65.5 });
  });
});

describe('split time in/out (MA3 0/5)', () => {
  it('parses both, either side and units', async () => {
    const { parseCalcSplit, parseSplitTime } = await import('./calcParse');
    expect(parseCalcSplit('0/5', { kind: 'time' })).toEqual({ ok: true, in: 0, out: 5 });
    expect(parseCalcSplit('2/', { kind: 'time' })).toEqual({ ok: true, in: 2, out: undefined });
    expect(parseCalcSplit('/1M30', { kind: 'time' })).toEqual({ ok: true, in: undefined, out: 90 });
    expect(parseCalcSplit('/', { kind: 'time' }).ok).toBe(false);
    expect(parseCalcSplit('1/2/3', { kind: 'time' }).ok).toBe(false);
    expect(parseSplitTime('7')).toEqual({ in: 7, out: null });
    expect(parseSplitTime('/3')).toEqual({ out: 3 });
    expect(parseSplitTime('x/3')).toBeNull();
  });
});
