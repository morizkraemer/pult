// Recipe line cells (MA3 Edit Cue > Recipes: Selection, Values, MAtricks):
// what each cell can hold, as a list to pick from, and the line after a pick.
// Shared by the Sequence sheet's line rows (edit a cell in the list) and the
// line editor pop-up.
import { presetPicture } from './presetPicture';
import { PRESET_POOLS, presetAddress, type CueLine, type Show } from './types';

export type LineCell = 'sel' | 'val' | 'mx';
export interface Choice {
  words: string; no: string; name: string; on: boolean;
  /** Optional look drawn left of the name (appearances), a colour chip or a gobo picture, small mark dots, a dim note on the right. */
  look?: import('./appearance').Appearance; color?: string; image?: string; dots?: string[]; note?: string;
  /** A preset's picture (the disc its pool tile shows). */
  pic?: import('./presetPicture').Picture;
  /** Coloured border (left on a row, top on a tile), split evenly when there are several colours. */
  edge?: string[];
}

const byAddress = (a: string, b: string) => {
  const [ap, an] = a.split('.').map(Number), [bp, bn] = b.split('.').map(Number);
  return ap - bp || an - bn;
};

/** Everything the cell can take, the current one marked; `q` filters by number or name. */
export function cellChoices(show: Show, line: CueLine, cell: LineCell, q = ''): Choice[] {
  const all: Choice[] =
    cell === 'sel' ? show.groups.map((g) => ({ words: String(g.id), no: String(g.id), name: g.name, on: 'group' in line.target && line.target.group === g.id }))
    : cell === 'val' ? show.presets.map((p) => ({ words: presetAddress(p), no: presetAddress(p), name: p.name, on: 'preset' in line.content && line.content.preset === p.id, pic: presetPicture(show, p) }))
      .sort((a, b) => byAddress(a.no, b.no))
    : (show.matricks ?? []).map((m) => ({ words: String(m.id), no: String(m.id), name: m.name, on: line.matricks_pool === m.id }));
  const t = q.trim().toLowerCase();
  return t ? all.filter((c) => c.no.startsWith(t) || c.name.toLowerCase().includes(t)) : all;
}

/** One tab per preset pool (MA3 1 Dimmer .. 21 All), for any list of presets numbered by address ("4.2"). */
export const PRESET_TABS = PRESET_POOLS.map((p) => ({ id: String(p.pool), label: `${p.pool} ${p.short}` }));
/** The preset pool tab of a choice numbered "pool.n". */
export const presetTabOf = (c: { no: string }) => c.no.split('.')[0];
/** Tabs for a PickSpec of presets: tap a pool, typing still searches them all. */
export const presetTabs = { tabs: PRESET_TABS, tabOf: presetTabOf };
/** The tab to open a preset list on: the current pick's, else the first pool with something in it. */
export function presetStartTab(all: { no: string; on?: boolean }[]): string {
  const cur = all.find((c) => c.on);
  if (cur) return presetTabOf(cur);
  return PRESET_TABS.find((t) => all.some((c) => presetTabOf(c) === t.id))?.id ?? PRESET_TABS[0].id;
}

/** Tabs for a cell's list (Values: the preset pools); none = one plain list. */
export const cellTabs = (cell: LineCell) => (cell === 'val' ? PRESET_TABS : []);
/** The tab a choice sits in. */
export const cellTabOf = (cell: LineCell, c: Choice) => (cell === 'val' ? presetTabOf(c) : '');
/** The tab to open on. */
export const cellStartTab = (cell: LineCell, all: Choice[]) => (cell === 'val' ? presetStartTab(all) : '');

/** The line with `words` (a group number, Fixture 101, a preset address, a MAtricks number) in the cell; null = not taken. */
export function withCell(show: Show, line: CueLine, cell: LineCell, words: string): CueLine | null {
  const w = words.trim();
  if (cell === 'sel') {
    let m = /^(?:group\s+)?(\d+)$/i.exec(w);
    if (m && show.groups.some((g) => g.id === +m![1])) return { ...line, target: { group: +m[1] } };
    m = /^fixture\s+(\d+(?:\.\d+)?)$/i.exec(w);
    if (m) return { ...line, target: { fixtures: [m[1].includes('.') ? m[1] : +m[1]] } };
    return null;
  }
  if (cell === 'mx') {
    const k = /^(?:matricks\s+)?(\d+)$/i.exec(w);
    if (k && (show.matricks ?? []).some((x) => x.id === +k[1])) return { ...line, matricks_pool: +k[1] };
    return null;
  }
  const m = /^(?:preset\s+)?(\d+\.\d+)$/i.exec(w);
  const p = m && show.presets.find((x) => presetAddress(x) === m![1]);
  return p ? { ...line, content: { preset: p.id } } : null;
}

/** The line with the cell emptied (None). */
export function clearCell(line: CueLine, cell: LineCell): CueLine {
  const l: CueLine = { ...line };
  if (cell === 'sel') l.target = { fixtures: [] };
  else if (cell === 'val') l.content = { values: {} };
  else delete l.matricks_pool;
  return l;
}
