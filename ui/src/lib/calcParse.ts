// What the calculator pop-up understands (MA3 Calculator, ws_calculator):
// a number, "% 50" (scale the old value), "0 Thru 100" (a spread), and for
// times the D H M S F unit keys ("1 M 30" = 90 s) or "1:30".

export type CalcKind = 'number' | 'time';

export type CalcOpts = {
  kind?: CalcKind;
  /** The value before editing, for "% 50". */
  old?: number | null;
  min?: number;
  max?: number;
  integer?: boolean;
  /** Frames per second for the F key. */
  fps?: number;
};

export type CalcResult = { ok: true; value: number; thru?: number } | { ok: false; error: string };

const NUM = /^[+-]?(\d+\.?\d*|\.\d+)$/;
const UNIT: Record<string, number> = { d: 86400, h: 3600, m: 60, s: 1 };

function one(text: string, o: CalcOpts): number | string {
  let t = text.trim().replace(/^=\s*/, '');
  if (!t) return 'Type a value';
  // "% 50": scale the old value (MA3: old 50, % 50 → 25).
  const pct = t.match(/^%\s*(.+)$/);
  if (pct) {
    const f = one(pct[1], { ...o, kind: 'number', min: undefined, max: undefined, integer: false });
    if (typeof f === 'string') return f;
    return (o.old ?? 0) * f / 100;
  }
  t = t.replace(/\s*%$/, '');
  if (o.kind === 'time') {
    // 1:30 or 1:02:03 (h:m:s)
    if (/^\d+(:\d+(\.\d+)?){1,2}$/.test(t)) {
      return t.split(':').reduce((a, p) => a * 60 + parseFloat(p), 0);
    }
    if (/[dhmsf]/i.test(t)) {
      const fps = o.fps ?? 30;
      let sum = 0, rest = t;
      for (const m of t.matchAll(/([+-]?(?:\d+\.?\d*|\.\d+))\s*([dhmsf])/gi)) {
        const n = parseFloat(m[1]), u = m[2].toLowerCase();
        sum += u === 'f' ? n / fps : n * UNIT[u];
        rest = rest.replace(m[0], '');
      }
      // A bare number left over ("1 M 30") counts as seconds.
      rest = rest.trim();
      if (rest && !NUM.test(rest)) return `Not a time: ${text.trim()}`;
      if (rest) sum += parseFloat(rest);
      return sum;
    }
  }
  if (!NUM.test(t)) return `Not a number: ${text.trim()}`;
  return parseFloat(t);
}

function fit(v: number, o: CalcOpts): number {
  if (o.integer) v = Math.round(v);
  if (o.min !== undefined) v = Math.max(o.min, v);
  if (o.max !== undefined) v = Math.min(o.max, v);
  return Math.round(v * 1e6) / 1e6;
}

export function parseCalc(text: string, o: CalcOpts = {}): CalcResult {
  const parts = text.split(/\s*\bthru\b\s*/i);
  if (parts.length > 2) return { ok: false, error: 'Only one Thru' };
  const a = one(parts[0], o);
  if (typeof a === 'string') return { ok: false, error: a };
  if (parts.length === 1) return { ok: true, value: fit(a, o) };
  const b = one(parts[1], o);
  if (typeof b === 'string') return { ok: false, error: b };
  return { ok: true, value: fit(a, o), thru: fit(b, o) };
}

/** Where the number the cursor is in starts and ends: one side of a Thru or a
 *  split "/", without spaces and a leading = or %. */
export function numberAt(text: string, at: number): { from: number; to: number } {
  let from = 0, to = text.length;
  for (const m of text.matchAll(/thru|\//gi)) {
    if (m.index + m[0].length <= at) from = m.index + m[0].length;
    else { to = m.index; break; }
  }
  from += text.slice(from, to).match(/^[\s=%]*/)![0].length;
  return { from, to: from + text.slice(from, to).trimEnd().length };
}

/** The +/- key: flips the sign of the number the cursor is in, so each side of
 *  "40 Thru -40" (or of a split "/") has its own. Returns the new text and cursor. */
export function flipSign(text: string, at: number): { text: string; at: number } {
  const { from } = numberAt(text, at);
  const old = /^[+-]/.exec(text.slice(from))?.[0] ?? '';
  const sign = old === '-' ? '' : '-';
  const by = sign.length - old.length;
  return { text: text.slice(0, from) + sign + text.slice(from + old.length), at: at < from ? from + sign.length : Math.max(from, at + by) };
}

/** Time readouts of the time calculator (MA3: tap the readout to cycle). */
export type TimeReadout = 's' | 'm:s' | 'f';
export const TIME_READOUTS: TimeReadout[] = ['s', 'm:s', 'f'];

const trim = (v: number, d = 3) => String(+v.toFixed(d));

export function formatTime(sec: number, r: TimeReadout, fps = 30): string {
  if (r === 'f') return `${Math.round(sec * fps)}f`;
  if (r === 'm:s') {
    sec = +sec.toFixed(3); // before the split, or 119.9999 reads 1:60
    const m = Math.floor(sec / 60), s = sec - m * 60;
    return `${m}:${s < 10 ? '0' : ''}${trim(s)}`;
  }
  return trim(sec);
}

/** MA3 split cue time `in/out`: `5` (out linked: null), `0/5`, `5/` (out
 *  unchanged), `/5` (in unchanged). */
export interface SplitTime { in?: number; out?: number | null }

/** Reads `5`, `0/5`, `5/`, `/5` (spaces around / allowed); null if not one. */
export function parseSplitTime(text: string): SplitTime | null {
  const m = /^\s*(\d+(?:\.\d+)?|\.\d+)?\s*(\/\s*(\d+(?:\.\d+)?|\.\d+)?)?\s*$/.exec(text);
  if (!m || (m[1] === undefined && m[3] === undefined)) return null;
  const t: SplitTime = {};
  if (m[1] !== undefined) t.in = parseFloat(m[1]);
  if (m[3] !== undefined) t.out = parseFloat(m[3]);
  else if (!m[2]) t.out = null; // no slash: out follows in (MA3 "None")
  return t;
}

/** The calculator's split time "in/out": each side any time the calculator
 *  takes (1M30, 1:30, 2.5), either side may be empty. */
export function parseCalcSplit(text: string, o: CalcOpts = {}): { ok: true; in?: number; out?: number } | { ok: false; error: string } {
  const parts = text.split('/');
  if (parts.length !== 2) return { ok: false, error: 'One / between in and out: 0/5' };
  const side = (t: string) => (t.trim() === '' ? undefined : one(t, o));
  const a = side(parts[0]), b = side(parts[1]);
  if (typeof a === 'string') return { ok: false, error: a };
  if (typeof b === 'string') return { ok: false, error: b };
  if (a === undefined && b === undefined) return { ok: false, error: 'Type a time before or after the /' };
  return { ok: true, in: a === undefined ? a : fit(a, o), out: b === undefined ? b : fit(b, o) };
}
