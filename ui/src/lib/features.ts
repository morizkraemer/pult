// Features window (MA3 sMArt): the channel sets of a feature group, i.e. the
// named ranges from the fixture files (gobo slots, shutter open / strobe,
// prism in / out), for the selected fixtures, one category per attribute.
import type { ChannelRange, FixtureId, Show } from './types';
import { FEATURE_GROUPS, fixtureAttributes, groupOf, orderAttributes, type FeatureGroup } from './attributes';
import { channelOf } from './channels';
import { expandUnits } from './fixtureId';

export interface FeatureSection { attr: string; sets: ChannelRange[] }

export const featureGroup = (v: unknown, dynamic: FeatureGroup): FeatureGroup => FEATURE_GROUPS.find((g) => g.kind === v) ?? dynamic;

/** The channel sets of one attribute, once per name (a shutter channel has
 * Open five times), in channel order; the first fixture type's come first. */
export function featureSets(show: Show, selection: FixtureId[], attr: string): ChannelRange[] {
  const seen = new Map<string, ChannelRange>();
  for (const ch of new Set(expandUnits(show, selection, attr).map((id) => channelOf(show, id, attr))))
    for (const r of ch?.ranges ?? []) if (r.name && !seen.has(r.name)) seen.set(r.name, r);
  return [...seen.values()];
}

/** One category per attribute of the group that has channel sets, in encoder order. */
export function featureSections(show: Show, selection: FixtureId[], g: FeatureGroup): FeatureSection[] {
  return orderAttributes(new Set(selection.flatMap((id) => fixtureAttributes(show, id)))).filter((a) => groupOf(a) === g)
    .map((attr) => ({ attr, sets: featureSets(show, selection, attr) })).filter((s) => s.sets.length);
}

export interface FeatureLayout {
  /** Categories don't fit: the first row holds the title and a tab per category. */
  tabs: boolean;
  /** Category names in a column of their own on the left (else a cell before the tiles). */
  side: boolean;
  /** First grid row and number of rows of each category. */
  at: { row: number; rows: number }[];
  rows: number;
}

/** Whole grid cells, like every pool. When everything fits, the title is the
 * first cell and the first category starts beside it, its name under it. */
export function featureLayout(counts: number[], w: number, h: number): FeatureLayout {
  const side = w >= 4;
  const need = counts.map((n) => (side ? Math.ceil(n / (w - 1)) : Math.ceil((n + 1) / w)));
  const place = (first: number, rows: number[]) => {
    let row = first;
    const at = rows.map((r) => { const a = { row, rows: r }; row += r; return a; });
    return { at, rows: row };
  };
  const all = side ? place(0, need.map((r, i) => (i ? r : Math.max(2, r)))) : place(1, need);
  if (all.rows <= h || counts.length < 2) return { tabs: false, side, ...all };
  return { tabs: true, side, ...place(1, need) };
}
