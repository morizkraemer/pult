// Recipe line cells (MA3 Edit Cue > Recipes: Selection, Values, MAtricks):
// what each cell can hold, as a list to pick from, and the line after a pick.
// Shared by the Sequence sheet's line rows (edit a cell in the list) and the
// line editor pop-up.
import { PRESET_POOLS, presetAddress, type CueLine, type Show } from './types';

export type LineCell = 'sel' | 'val' | 'mx';
export interface Choice {
  words: string; no: string; name: string; on: boolean;
  /** Optional look drawn left of the name (appearances), a colour chip, small mark dots, a dim note on the right. */
  look?: import('./appearance').Appearance; color?: string; dots?: string[]; note?: string;
}

const byAddress = (a: string, b: string) => {
  const [ap, an] = a.split('.').map(Number), [bp, bn] = b.split('.').map(Number);
  return ap - bp || an - bn;
};

/** Everything the cell can take, the current one marked; `q` filters by number or name. */
export function cellChoices(show: Show, line: CueLine, cell: LineCell, q = ''): Choice[] {
  const all: Choice[] =
    cell === 'sel' ? show.groups.map((g) => ({ words: String(g.id), no: String(g.id), name: g.name, on: 'group' in line.target && line.target.group === g.id }))
    : cell === 'val' ? show.presets.map((p) => ({ words: presetAddress(p), no: presetAddress(p), name: p.name, on: 'preset' in line.content && line.content.preset === p.id }))
      .sort((a, b) => byAddress(a.no, b.no))
    : (show.matricks ?? []).map((m) => ({ words: String(m.id), no: String(m.id), name: m.name, on: line.matricks_pool === m.id }));
  const t = q.trim().toLowerCase();
  return t ? all.filter((c) => c.no.startsWith(t) || c.name.toLowerCase().includes(t)) : all;
}

/** Tabs for a cell's list, one per pool (Values: one per preset pool, MA3 1 Dimmer .. 21 All); none = one plain list. */
export function cellTabs(cell: LineCell): { id: string; label: string }[] {
  return cell === 'val' ? PRESET_POOLS.map((p) => ({ id: String(p.pool), label: `${p.pool} ${p.short}` })) : [];
}
/** The tab a choice sits in (a preset's pool number). */
export const cellTabOf = (cell: LineCell, c: Choice) => (cell === 'val' ? c.no.split('.')[0] : '');
/** The tab to open on: the current pick's, else the first one with something in it. */
export function cellStartTab(cell: LineCell, all: Choice[]): string {
  const tabs = cellTabs(cell);
  if (!tabs.length) return '';
  const cur = all.find((c) => c.on);
  if (cur) return cellTabOf(cell, cur);
  return tabs.find((t) => all.some((c) => cellTabOf(cell, c) === t.id))?.id ?? tabs[0].id;
}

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
