// Presets that take values from other presets (MA3 embedded presets): the
// whole preset (`follows`), single values (`embeds`) or a range's points.
import { presetAddress, type Preset, type PresetEmbed, type Show } from './types';

/** Preset ids this one takes values from. */
export function sourcesOf(p: Preset): number[] {
  const range = (p.range?.on ? p.range.points : []).flatMap((q) => Object.values(q.from ?? {}) as number[]);
  return [...new Set([...(p.follows ? [p.follows] : []), ...(p.embeds ?? []).map((e) => e.from), ...range])];
}
/** Every preset another one takes values from. */
export const allSources = (show: Show) => new Set(show.presets.flatMap(sourcesOf));

export type LinkMark = 'embedded' | 'source' | 'both';
/** MA3's mark: line over the arrow = has embedded values, line under it = others embed it. */
export function linkMark(p: Preset, used: Set<number>): LinkMark | undefined {
  const takes = sourcesOf(p).length > 0;
  return used.has(p.id) ? (takes ? 'both' : 'source') : takes ? 'embedded' : undefined;
}
export const LINK_ICON = { embedded: 'embedded', source: 'embedSource', both: 'embedBoth' } as const;
export const LINK_TEXT = { embedded: 'Takes values from other presets', source: 'Other presets take values from it', both: 'Takes values from other presets, and gives them to others' };

/** The preset one stored value comes from. */
export function embeddedFrom(show: Show, p: Preset, at: 'shared' | 'types' | 'fixtures', key: string, attr: string): Preset | undefined {
  const on = (l: PresetEmbed['level']) => (at === 'shared' ? l === 'shared' : typeof l === 'object' && (at === 'types' ? 'type' in l && l.type === key : 'fixture' in l && String(l.fixture) === key));
  const from = p.embeds?.find((e) => on(e.level) && e.attributes.includes(attr))?.from;
  return from === undefined ? undefined : show.presets.find((x) => x.id === from);
}
export const linkName = (p: Preset) => `${presetAddress(p)} ${p.name}`;
