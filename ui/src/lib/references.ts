// "References" in the editors (MA3 List References): where a group or preset is used.
import { screens } from './screen.svelte';
import { cueNum } from './execDisplay';
import { readLayouts } from './layouts';
import { presetAddress, type Show } from './types';
import type { PickSpec } from '../components/PickDropdown.svelte';

export interface Ref { name: string; note: string; open?: () => void }
/** Everywhere this group or preset is used. */
export function references(show: Show, o: { group: number } | { preset: number }): Ref[] {
  const out: Ref[] = [];
  const kind = 'group' in o ? 'group' : 'preset', id = 'group' in o ? o.group : o.preset;
  for (const q of show.sequences) for (const c of q.cues) {
    const n = c.lines.filter((l) => (kind === 'group' ? 'group' in l.target && l.target.group === id : 'preset' in l.content && l.content.preset === id)).length;
    if (n) out.push({ name: `${q.name || `Sequence ${q.id}`} · Cue ${cueNum(c.number)} ${c.name}`, note: `${n} line${n > 1 ? 's' : ''}`, open: () => (screens.popup = { kind: 'sequence', id: q.id }) });
  }
  if (kind === 'group') for (const e of show.executors) if (typeof e.assignment === 'object' && 'group_master' in e.assignment && e.assignment.group_master === id) out.push({ name: `Executor ${e.page}.${e.slot}`, note: 'group master' });
  for (const l of readLayouts(show.ui as never)) { const n = l.items.filter((i) => (i.obj?.kind === kind && Number(i.obj.id) === id) || (kind === 'group' && i.obj?.group === id)).length; if (n) out.push({ name: `Layout ${l.id} ${l.name}`, note: `${n} element${n > 1 ? 's' : ''}` }); }
  if (kind === 'preset') for (const p of show.presets) if (p.follows === id) out.push({ name: `Preset ${presetAddress(p)} ${p.name}`, note: 'follows its values' }); else if (p.embeds?.some((e) => e.from === id)) out.push({ name: `Preset ${presetAddress(p)} ${p.name}`, note: 'takes values from it' }); else if (p.range?.points.some((q) => Object.values(q.from ?? {}).includes(id))) out.push({ name: `Preset ${presetAddress(p)} ${p.name}`, note: 'a point of its range' });
  return out;
}
export const refText = (n: number) => (n ? `${n} place${n > 1 ? 's' : ''}` : 'Not used');
export const refSpec = (list: Ref[]): PickSpec => ({ title: 'References', numbers: false, list: !list[0]?.open, choices: list.map((r, i) => ({ words: String(i), no: '', name: r.name, note: r.note, on: false })), onpick: (w) => w != null && list[Number(w)].open?.() });
