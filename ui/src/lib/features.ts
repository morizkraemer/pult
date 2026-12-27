// Features window (MA3 sMArt): the channel sets of one attribute, i.e. the
// named ranges from the fixture files (gobo slots, shutter open / strobe,
// prism in / out), for the selected fixtures.
import type { ChannelRange, FixtureId, Show } from './types';
import { FEATURE_GROUPS, fixtureAttributes, groupOf, orderAttributes, type FeatureGroup } from './attributes';
import { channelOf } from './channels';
import { expandUnits } from './fixtureId';

export interface FeatureSet { name: string; range: ChannelRange }

export const featureGroup = (v: unknown, dynamic: FeatureGroup): FeatureGroup => FEATURE_GROUPS.find((g) => g.kind === v) ?? dynamic;

/** Attributes of one feature group the selection has, in encoder order. */
export function groupAttributes(show: Show, selection: FixtureId[], g: FeatureGroup): string[] {
  return orderAttributes(new Set(selection.flatMap((id) => fixtureAttributes(show, id)))).filter((a) => groupOf(a) === g);
}

/** Every named range the selection has for an attribute, once per name
 * (a shutter channel has Open five times), in channel order; the first
 * fixture's sets come first. */
export function featureSets(show: Show, selection: FixtureId[], attr: string): FeatureSet[] {
  const seen = new Map<string, FeatureSet>();
  const channels = new Set(expandUnits(show, selection, attr).map((id) => channelOf(show, id, attr)));
  for (const ch of channels) for (const r of ch?.ranges ?? []) {
    if (r.name && !seen.has(r.name)) seen.set(r.name, { name: r.name, range: r });
  }
  return [...seen.values()];
}
