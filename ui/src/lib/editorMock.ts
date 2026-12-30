// Editor settings the engine doesn't have yet (mock-up, branch only, kept in
// the show's UI map): a group's MA3 Mode and Master, a preset's own tap action.
// Plus "References": where an object is used (MA3 List References).
import { engine } from './engine.svelte';
import { screens } from './screen.svelte';
import { cueNum } from './execDisplay';
import { readLayouts } from './layouts';
import { followed } from './presetMatricks';
import { presetAddress, type Show } from './types';
import type { PickSpec } from '../components/PickDropdown.svelte';

type Extra = { mode?: string; master?: number; action?: string };
const all = (show: Show | null | undefined) => ((show?.ui as Record<string, unknown> | undefined)?.editorMock ?? {}) as Record<string, Extra>;
export const extra = (show: Show | null | undefined, key: string): Extra => all(show)[key] ?? {};
export const setExtra = (key: string, f: Extra) => engine.fire({ cmd: 'set_ui', key: 'editorMock', value: { ...all(engine.show), [key]: { ...extra(engine.show, key), ...f } } } as never);

export const GROUP_MODES = [
  { id: 'none', name: 'None', note: 'no master' },
  { id: 'positive', name: 'Positive', note: 'highest limit wins' },
  { id: 'negative', name: 'Negative', note: 'lowest limit wins' },
  { id: 'scaling', name: 'Scaling', note: 'multiplies' },
  { id: 'additive', name: 'Additive', note: 'adds light' },
];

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
  if (kind === 'preset') for (const p of show.presets) if (followed(show, p)?.id === id) out.push({ name: `Preset ${presetAddress(p)} ${p.name}`, note: 'uses its values' });
  return out;
}
export const refText = (n: number) => (n ? `${n} place${n > 1 ? 's' : ''}` : 'Not used');
export const refSpec = (list: Ref[]): PickSpec => ({ title: 'References', numbers: false, choices: list.map((r, i) => ({ words: String(i), no: '', name: r.name, note: r.note, on: false })), onpick: (w) => w != null && list[Number(w)].open?.() });
