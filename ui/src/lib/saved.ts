/**
 * Saved settings (MA3 window preferences: Save and Load in the title bar of
 * the settings pop-up): a named copy of what something is set to, to load
 * again later or somewhere else.
 *
 * One list per scope, kept in the show's ui map under `saved.<scope>`.
 * Windows use the scope `window.<type>`, so a window type needs nothing of
 * its own to take part. Anything else whose settings are a flat object can
 * use the same list with a scope of its own.
 */
import type { WindowSettings } from './layout';

export interface Saved { name: string; settings: WindowSettings }

export const savedKey = (scope: string) => `saved.${scope}`;
export const windowScope = (type: string) => `window.${type}`;

const isObj = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v);
const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

export function readSaved(ui: Record<string, unknown> | undefined, scope: string): Saved[] {
  const v = ui?.[savedKey(scope)];
  return Array.isArray(v) ? v.filter((s) => isObj(s) && typeof s.name === 'string' && isObj(s.settings)) as Saved[] : [];
}

/** The one with this name (capitals don't matter). */
export const findSaved = (list: Saved[], name: string) => list.find((s) => same(s.name, name));

/** Saves under a name: over the one that has it, else as a new one. */
export function withSaved(list: Saved[], name: string, settings: WindowSettings): Saved[] {
  const s = { name: name.trim(), settings: { ...settings } };
  return findSaved(list, name) ? list.map((x) => (same(x.name, name) ? s : x)) : [...list, s];
}

export const withoutSaved = (list: Saved[], name: string) => list.filter((s) => !same(s.name, name));

/** The same settings; one left at its default counts as not set. */
export function sameSettings(a: WindowSettings, b: WindowSettings, defaults: WindowSettings = {}): boolean {
  return [...new Set([...Object.keys(a), ...Object.keys(b)])].every((k) => (a[k] ?? defaults[k]) === (b[k] ?? defaults[k]));
}
