// The keys a small Command keys window shows (Moriz, 27 Dec). A window too
// low for every key shows the keys picked in its settings (window setting
// `keys`), sized to fill it; nothing picked = every key on two tabs.
// Pure placement here; drawn by CommandKeys, picked in SmallKeysPicker.
import { COMMAND_KEYS } from './commandKeys';
import { LONG, POPUP_PAD } from './keysPopup.svelte';
import type { WindowSettings } from './layout';

/** The number block's home places, 5 wide (as on the full keypad). Its last row (Go-, Off …) and Please flow with the commands. */
const PAD = POPUP_PAD.slice(0, 20);
export const DIGITS = ['7', '8', '9', '4', '5', '6', '1', '2', '3', '0', '.'];
/** Lowest key that is still easy to hit; more keys than that go on the two tabs. */
const MIN_KEY = { w: 38, h: 26 };

/** The picked keys, in keypad order. */
export function pickedKeys(s: WindowSettings | undefined): string[] {
  const on = new Set(typeof s?.keys === 'string' ? s.keys.split(',') : []);
  return COMMAND_KEYS.map((k) => k.l).filter((l) => on.has(l));
}
/** The setting after switching these keys: all on already = off, else on. */
export function toggleKeys(picked: string[], ls: string[]): string {
  const on = new Set(picked);
  const off = ls.every((l) => on.has(l));
  for (const l of ls) if (off) on.delete(l); else on.add(l);
  return COMMAND_KEYS.map((k) => k.l).filter((l) => on.has(l)).join(',');
}

export interface Placed { l: string; x: number; y: number; w: number }
export interface Placement { cols: number; rows: number; keys: Placed[]; /** width of a normal key, in columns */ key: number }

/** Digits keep the number pad's shape: empty rows and columns drop out, 0 grows over the free places beside it. */
function padBlock(ls: string[]): { cols: number; rows: number; keys: Placed[] } {
  const at = new Map(ls.map((l) => [l, { x: PAD.indexOf(l) % 5, y: Math.floor(PAD.indexOf(l) / 5) }]));
  // The point sits under 3 (as on a PC number pad) when nothing else needs its column.
  if (at.has('.') && !['+', '-', 'All', 'Next'].some((l) => at.has(l))) at.set('.', { x: 2, y: 3 });
  const xs = [...new Set([...at.values()].map((p) => p.x))].sort((a, b) => a - b);
  const ys = [...new Set([...at.values()].map((p) => p.y))].sort((a, b) => a - b);
  const keys = [...at].map(([l, p]) => ({ l, x: xs.indexOf(p.x), y: ys.indexOf(p.y), w: 1 }));
  const zero = keys.find((k) => k.l === '0');
  if (zero) zero.w = Math.min(xs.length, ...keys.filter((k) => k.y === zero.y && k.x > zero.x).map((k) => k.x)) - zero.x;
  return { cols: xs.length, rows: ys.length, keys };
}

const gcd = (a: number, b: number): number => (b ? gcd(b, a % b) : a);

/** Best places for the picked keys in w x h px, or null when they'd be too small to hit. */
export function placeKeys(picked: string[], w: number, h: number): Placement | null {
  const please = picked.includes('Please');
  const digits = picked.some((l) => DIGITS.includes(l));
  const inPad = (l: string) => digits && PAD.includes(l);
  const flow = picked.filter((l) => l !== 'Please' && !inPad(l));
  const pad = padBlock(picked.filter(inPad));
  let best: { score: number; p: Placement } | null = null;
  const consider = (cols: number, rows: number, key: number, holes: number, keys: Placed[]) => {
    const kw = (w * key) / cols, kh = h / rows;
    if (kw < MIN_KEY.w || kh < MIN_KEY.h) return;
    // Keys a little wider than high, few empty places.
    const score = Math.abs(Math.log(kw / kh / 1.5)) + holes * 0.12;
    if (!best || score < best.score) best = { score, p: { cols, rows, keys, key } };
  };
  if (!flow.length) {
    const rows = pad.rows + +please, cols = pad.cols || 1;
    consider(cols, rows, 1, 0, [...pad.keys, ...(please ? [{ l: 'Please', x: 0, y: pad.rows, w: cols }] : [])]);
  }
  for (let c = 1; c <= Math.min(12, flow.length); c++) {
    const fr = Math.ceil(flow.length / c), holes = fr * c - flow.length;
    // Commands on top, numbers below, Please across the bottom.
    const pc = pad.cols || c, cols = (c * pc) / gcd(c, pc), a = cols / c, b = cols / pc;
    const y = fr + pad.rows;
    consider(cols, y + +please, Math.min(a, b), holes, [
      ...flow.map((l, i) => ({ l, x: (i % c) * a, y: Math.floor(i / c), w: a })),
      ...pad.keys.map((k) => ({ l: k.l, x: k.x * b, y: k.y + fr, w: k.w * b })),
      ...(please ? [{ l: 'Please', x: 0, y, w: cols }] : [])]);
    // Side by side: commands left, numbers right, Please across the bottom.
    if (pad.cols) {
      const side = (cmds: string[]) => cmds.map((l, i) => ({ l, x: i % c, y: Math.floor(i / c), w: 1 }));
      const nums = pad.keys.map((k) => ({ ...k, x: k.x + c }));
      const gaps = (n: number, rows: number) => rows * c - n + (rows - pad.rows) * pad.cols;
      const rows = Math.max(fr, pad.rows);
      consider(c + pad.cols, rows + +please, 1, gaps(flow.length, rows), [
        ...side(flow), ...nums, ...(please ? [{ l: 'Please', x: 0, y: rows, w: c + pad.cols }] : [])]);
      // A low window: Please takes the rest of the commands' last row instead of a row of its own.
      if (please && holes) consider(c + pad.cols, rows, 1, gaps(fr * c, rows), [
        ...side(flow), ...nums, { l: 'Please', x: c - holes, y: fr - 1, w: holes }]);
    }
  }
  return (best as { p: Placement } | null)?.p ?? null;
}

/** Short names for narrow keys (board 15C), MA3-style abbreviations. */
export const SHORT: Record<string, string> = {
  Fixture: 'Fixt', Group: 'Grp', Preset: 'Prst', Macro: 'Mcr', Sequ: 'Seq', Update: 'Upd', Delete: 'Del', Label: 'Lbl',
  Assign: 'Asgn', Highlt: 'Hlt', Freeze: 'Frz', '/Remove': '/Rem', '/CueOnly': '/CueO', Release: 'Rel', Invert: 'Inv',
  Unblock: 'Unbl', Stomp: 'Stmp', '/Filter': '/Filt', Pause: 'Pse', Clear: 'Clr', 'Feature +': 'Ft +', 'Feature -': 'Ft -',
};
/** The longest name that fits a key this wide (px, 12 px text). */
export const keyName = (l: string, w: number) => [LONG[l], l].find((n) => n && n.length * 6.6 + 8 <= w) ?? SHORT[l] ?? l;
