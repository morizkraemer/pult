// Channel ranges (wheel slots, strobe) and Pan/Tilt degrees for display.
// Mirrors ChannelDef::range_at / degrees in crates/pult-core/src/model.rs.

import { modeOf, parts } from './fixtureId';
import type { ChannelDef, ChannelRange, FixtureId, Show } from './types';

/** The channel behind one attribute of one unit (fixture or cell). */
export function channelOf(show: Show, id: FixtureId, attr: string): ChannelDef | undefined {
  const { fixture, cell } = parts(id);
  return modeOf(show, fixture)?.channels.find((c) => (c.cell ?? 0) === cell && c.attribute === attr);
}

const EPS = 0.5 / 255;

/** The named range a value falls in. */
export function rangeAt(ch: ChannelDef | undefined, v: number): ChannelRange | undefined {
  const r = ch?.ranges ?? [];
  for (let i = r.length - 1; i >= 0; i--) if (r[i].from <= v + EPS && v <= r[i].to + EPS) return r[i];
  return undefined;
}

export function degrees(ch: ChannelDef | undefined, v: number): number | undefined {
  const p = ch?.physical;
  return p ? p[0] + (p[1] - p[0]) * v : undefined;
}

/** What a value means: degrees for Pan/Tilt, the slot name in a named
 *  range, else percent. */
export function valueText(ch: ChannelDef | undefined, v: number | undefined): string {
  if (v === undefined) return '';
  const d = degrees(ch, v);
  if (d !== undefined) return `${Math.round(d)}°`;
  return rangeAt(ch, v)?.name ?? String(Math.round(v * 100));
}
