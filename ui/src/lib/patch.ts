// The patch as a draft: edit fixtures locally, check for overlaps, then turn
// the difference into one edit_batch for the engine (all or nothing).

import type { Command, Fixture, FixtureType } from './types';

export function footprint(types: FixtureType[], f: Pick<Fixture, 'fixture_type' | 'mode'>): number {
  return types.find((t) => t.id === f.fixture_type)?.modes.find((m) => m.name === f.mode)?.footprint ?? 0;
}

/** Problems per fixture id: overlaps, past channel 512, unknown type or mode. */
export function conflicts(types: FixtureType[], fixtures: Fixture[]): Map<number, string> {
  const out = new Map<number, string>();
  const owner = new Map<string, number>();
  for (const f of fixtures) {
    const t = types.find((x) => x.id === f.fixture_type);
    if (!t) { out.set(f.id, `unknown type ${f.fixture_type}`); continue; }
    if (!t.modes.some((m) => m.name === f.mode)) { out.set(f.id, `type has no mode ${f.mode}`); continue; }
    if (!f.patch) continue;
    const n = footprint(types, f);
    if (f.patch.universe < 1) { out.set(f.id, 'universe must be 1 or more'); continue; }
    if (f.patch.address < 1 || f.patch.address + n - 1 > 512) { out.set(f.id, `does not fit: ${f.patch.address} + ${n} channels passes 512`); continue; }
    for (let i = 0; i < n; i++) {
      const key = `${f.patch.universe}.${f.patch.address + i}`;
      const other = owner.get(key);
      if (other !== undefined && other !== f.id) {
        out.set(f.id, `overlaps fixture ${other} at ${key}`);
        if (!out.has(other)) out.set(other, `overlaps fixture ${f.id} at ${key}`);
        break;
      }
      owner.set(key, f.id);
    }
  }
  return out;
}

/**
 * Addresses for fixtures patched back to back from `at` (sizes in channels):
 * a fixture that does not fit in the rest of a universe starts at 1 of the
 * next one, like the engine's add_fixtures.
 */
export function backToBack(at: { universe: number; address: number }, sizes: number[]): { universe: number; address: number }[] {
  let u = at.universe, a = at.address;
  return sizes.map((s) => {
    const size = Math.max(1, s);
    if (a + size - 1 > 512 && size <= 512 && a > 1) { u += 1; a = 1; }
    const p = { universe: u, address: a };
    a += size;
    return p;
  });
}

/** How far a block of fixtures in one universe may really move: `delta` channels, stopped at channel 1 and 512. */
export function clampMove(spans: { address: number; size: number }[], delta: number): number {
  if (!spans.length) return 0;
  const lo = 1 - Math.min(...spans.map((s) => s.address));
  const hi = 512 - Math.max(...spans.map((s) => s.address + Math.max(1, s.size) - 1));
  return Math.max(lo, Math.min(Math.max(lo, hi), delta));
}

/** The fixtures of one type patched back to back with fixture `id` (no free channel between), in address order. */
export function blockOf(types: FixtureType[], fixtures: Fixture[], id: number): number[] {
  const me = fixtures.find((f) => f.id === id);
  if (!me?.patch) return me ? [id] : [];
  const row = fixtures.filter((f) => f.patch?.universe === me.patch!.universe)
    .map((f) => ({ id: f.id, type: f.fixture_type, from: f.patch!.address, to: f.patch!.address + Math.max(1, footprint(types, f)) }))
    .sort((x, y) => x.from - y.from);
  const joined = (i: number) => row[i - 1].type === row[i].type && row[i - 1].to >= row[i].from;
  let a = row.findIndex((r) => r.id === id), b = a;
  while (a > 0 && joined(a)) a--;
  while (b < row.length - 1 && joined(b + 1)) b++;
  return row.slice(a, b + 1).map((r) => r.id);
}

/** First address in `universe` where `count` fixtures of `size` channels fit back to back. */
export function firstFree(types: FixtureType[], fixtures: Fixture[], universe: number, size: number, count = 1, from = 1, ignore: number[] = []): number | null {
  const used = new Array<boolean>(513).fill(false);
  for (const f of fixtures) {
    if (!f.patch || f.patch.universe !== universe || ignore.includes(f.id)) continue;
    const n = footprint(types, f);
    for (let i = 0; i < n && f.patch.address + i <= 512; i++) used[f.patch.address + i] = true;
  }
  const need = Math.max(1, size) * count;
  for (let a = Math.max(1, from); a + need - 1 <= 512; a++) {
    let ok = true;
    for (let i = 0; i < need; i++) if (used[a + i]) { ok = false; a += i; break; }
    if (ok) return a;
  }
  return null;
}

/** First unused id at or after `from` with room for `count` consecutive ids. */
export function freeIds(fixtures: Fixture[], from: number, count: number): number {
  const ids = new Set(fixtures.map((f) => f.id));
  for (let id = Math.max(1, from); ; id++) {
    let ok = true;
    for (let i = 0; i < count; i++) if (ids.has(id + i)) { ok = false; break; }
    if (ok) return id;
  }
}

/** A draft fixture remembers the id it had in the show (`from`); new ones have none. */
export type DraftFixture = Fixture & { from?: number };

export const toDraft = (fs: Fixture[]): DraftFixture[] => fs.map((f) => ({ ...structuredClone(f), from: f.id }));
const strip = ({ from: _f, ...f }: DraftFixture): Fixture => f;
const same = (a: Fixture, b: Fixture) => JSON.stringify(a) === JSON.stringify(b);

/** Engine edits that turn `before` into `after`: deletes, then renumbering, then upserts. */
export function patchEdits(before: Fixture[], after: DraftFixture[]): Command[] {
  const old = new Map(before.map((f) => [f.id, f]));
  const kept = new Set(after.flatMap((f) => (f.from !== undefined && old.has(f.from) ? [f.from] : [])));
  const edits: Command[] = [];
  const gone = before.filter((f) => !kept.has(f.id)).map((f) => f.id);
  if (gone.length) edits.push({ op: 'delete_fixtures', ids: gone } as unknown as Command);
  const map = after.filter((f) => f.from !== undefined && kept.has(f.from) && f.from !== f.id).map((f) => [f.from!, f.id]);
  if (map.length) edits.push({ op: 'renumber_fixtures', map } as unknown as Command);
  for (const d of after) {
    const f = strip(d);
    const o = d.from !== undefined ? old.get(d.from) : undefined;
    if (!o || !same({ ...o, id: f.id }, f)) edits.push({ op: 'put_fixture', fixture: f } as unknown as Command);
  }
  return edits;
}

/** Summary for the Apply button: added, changed (incl. renumbered), deleted. */
export function changeCount(before: Fixture[], after: DraftFixture[]) {
  const old = new Map(before.map((f) => [f.id, f]));
  let added = 0, changed = 0;
  const kept = new Set<number>();
  for (const d of after) {
    const o = d.from !== undefined ? old.get(d.from) : undefined;
    if (!o) { added++; continue; }
    kept.add(o.id);
    if (!same(o, strip(d))) changed++;
  }
  return { added, changed, deleted: before.filter((f) => !kept.has(f.id)).length };
}

/** Why a fixture type can't leave the show yet, or null when nothing uses it.
 *  Both the show and the draft count: a staged delete is not applied yet. */
export function typeInUse(live: Fixture[], draft: DraftFixture[], type: string): string | null {
  const n = draft.filter((f) => f.fixture_type === type).length;
  if (n) return `${n} fixture${n > 1 ? 's use' : ' uses'} it. Delete ${n > 1 ? 'them' : 'it'} or change the type first.`;
  return live.some((f) => f.fixture_type === type) ? 'press Apply first, its fixtures are still in the show.' : null;
}

export const fmtAddress = (p: Fixture['patch']) => (p ? `${p.universe}.${String(p.address).padStart(3, '0')}` : '–');

/** Typing a DMX address in the calculator. */
export const addressEntry = {
  /** What is wrong with a typed address, or null (empty = unpatched is fine). */
  check(text: string): string | null {
    const p = parseAddress(text, 1);
    if (p === undefined) return 'Type universe.address, like 2.101, or just an address';
    if (p && (p.universe < 1 || p.address < 1 || p.address > 512)) return 'Universes start at 1, addresses go from 1 to 512';
    return null;
  },
  /** A browse encoder steps the address, not the universe. */
  step(text: string, n: number): string {
    const p = parseAddress(text, 1) ?? { universe: 1, address: 1 - n };
    const a = Math.max(1, Math.min(512, p.address + n));
    return text.includes('.') ? `${p.universe}.${a}` : String(a);
  },
};

/** Accepts "1.15", "15" (universe from `defUniverse`), or "" / "-" for unpatched. */
export function parseAddress(text: string, defUniverse: number): Fixture['patch'] | undefined {
  const t = text.trim();
  if (t === '' || t === '-' || t === '–') return null;
  const m = /^(?:(\d+)\.)?(\d+)$/.exec(t);
  if (!m) return undefined;
  return { universe: m[1] ? parseInt(m[1]) : defUniverse, address: parseInt(m[2]) };
}

