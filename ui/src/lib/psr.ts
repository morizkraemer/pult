/**
 * Partial show read (MA3 Menu > Show Creator > Partial Show Read): pick pool
 * objects of another show file and read them into this one. The engine
 * scans the file (`scan_show`: objects, what each uses, fixture match) and
 * reads the picks in one Oops step (`read_objects` edit, pult-core psr.rs).
 * This file decides what is picked and where each object lands.
 */
import { PRESET_POOLS, presetNumber, type Show } from './types';

export type PsrPool = 'fixture' | 'appearance' | 'shape' | 'matricks' | 'group' | 'preset' | 'sequence';
export interface Ref { pool: PsrPool; id: number }
export interface ScanObject { pool: PsrPool; id: number; slot: number; preset_pool?: number; name: string; uses: Ref[]; /** This show has the same object in the same slot. */ same: boolean; /** Fixtures it holds values for or lists. */ fixtures?: number[] }
export interface ScanFixture { id: number; name: string; fixture_type: string; mode: string; footprint: number; patch: { universe: number; address: number } | null }
export interface Scan { name: string; objects: ScanObject[]; fixtures: number; matched: number; other_type: string[]; missing: string[]; fixture_list: ScanFixture[] }

/** What happens when an object's slot is taken here (MA3 Copy asks the same). */
export type Taken = 'next' | 'overwrite' | 'merge';
export const TAKEN_NAMES: Record<Taken, string> = { next: 'Next free', overwrite: 'Overwrite', merge: 'Merge' };
/** Merge only where there is something to add (as Copy /Merge). */
export const canMerge = (pool: PsrPool) => pool === 'group' || pool === 'preset' || pool === 'sequence';

/** Pools in the order the page lists them (MA3 pool order: groups, presets, sequences, then data pools). */
export const PSR_POOLS: { pool: PsrPool; name: string }[] = [
  { pool: 'fixture', name: 'Fixtures' }, { pool: 'group', name: 'Groups' }, { pool: 'preset', name: 'Presets' }, { pool: 'sequence', name: 'Sequences' },
  { pool: 'matricks', name: 'MAtricks' }, { pool: 'shape', name: 'Shapes' }, { pool: 'appearance', name: 'Appearances' },
];

export const keyOf = (r: Ref) => `${r.pool}:${r.id}`;

/** Objects a pick uses that come along (MA3 ticks them in purple): every use of a picked object, unless picked itself, unticked by hand or the same in this show (then cues use this show's). */
export function along(scan: Scan, picked: Set<string>, left: Set<string>): Set<string> {
  const out = new Set<string>();
  const same = new Set(scan.objects.filter((o) => o.same).map(keyOf));
  for (const o of scan.objects) {
    if (!picked.has(keyOf(o))) continue;
    for (const u of o.uses) {
      const k = keyOf(u);
      if (!picked.has(k) && !left.has(k) && !same.has(k)) out.add(k);
    }
  }
  return out;
}

/** Objects the read uses but leaves behind: lines pointing at them follow this show's object in the same slot. */
export function leftBehind(scan: Scan, picked: Set<string>, left: Set<string>): Set<string> {
  const out = new Set<string>();
  for (const o of scan.objects) {
    if (!picked.has(keyOf(o))) continue;
    for (const u of o.uses) if (left.has(keyOf(u)) && !picked.has(keyOf(u))) out.add(keyOf(u));
  }
  return out;
}

/** Slots taken here, per pool (presets: per preset pool, "4" → numbers). */
export function occupied(show: Show): Record<string, Map<number, string>> {
  const m = (l: { id: number; name?: string }[] | undefined) => new Map((l ?? []).map((x) => [x.id, x.name ?? '']));
  const occ: Record<string, Map<number, string>> = {
    group: m(show.groups), sequence: m(show.sequences), matricks: m(show.matricks), shape: m(show.shapes), appearance: m(show.appearances),
  };
  for (const p of show.presets) {
    const pool = PRESET_POOLS.find((x) => x.kind === p.kind)?.pool ?? 21;
    (occ[`preset.${pool}`] ??= new Map()).set(presetNumber(p), p.name);
  }
  return occ;
}

const poolKey = (o: ScanObject) => (o.pool === 'preset' ? `preset.${o.preset_pool ?? 21}` : o.pool);

export interface Landing {
  obj: ScanObject;
  /** Picked by hand, or brought along by a pick. */
  along: boolean;
  to: number;
  /** Name of what sits in the object's own slot here, when taken. */
  taken?: string;
  /** Taken slot: what happens (`next` = lands at `to`, the next free slot). */
  mode?: Taken;
  /** The same object is in the same slot here already: nothing to read. */
  same?: boolean;
}

/**
 * Where each read object lands. A free slot keeps the object's number; a
 * taken one follows `mode` (per object, else `dflt`). Overwrite and Merge
 * land on the same number; Next free takes the first slot from there up
 * that is free here and not the landing slot of another object.
 */
export function landings(scan: Scan, show: Show, keys: Set<string>, alongKeys: Set<string>, dflt: Taken, modes: Record<string, Taken>): Landing[] {
  const occ = occupied(show);
  const objs = scan.objects.filter((o) => keys.has(keyOf(o)) || alongKeys.has(keyOf(o)));
  const used: Record<string, Set<number>> = {};
  const res: Landing[] = [];
  for (const o of objs.filter((x) => x.same)) res.push({ obj: o, along: alongKeys.has(keyOf(o)), to: o.slot, taken: occ[poolKey(o)]?.get(o.slot), same: true });
  const plan = objs.filter((o) => !o.same).map((o) => {
    const here = occ[poolKey(o)]?.get(o.slot);
    let mode = here === undefined ? undefined : (modes[keyOf(o)] ?? dflt);
    if (mode === 'merge' && !canMerge(o.pool)) mode = 'overwrite';
    return { o, here, mode };
  });
  // Same-number landings first, so Next free walks around them.
  for (const p of plan) if (p.mode !== 'next') (used[poolKey(p.o)] ??= new Set()).add(p.o.slot);
  for (const { o, here, mode } of plan) {
    let to = o.slot;
    if (mode === 'next') {
      const k = poolKey(o);
      const u = (used[k] ??= new Set());
      while (occ[k]?.has(to) || u.has(to)) to++;
      u.add(to);
    }
    res.push({ obj: o, along: alongKeys.has(keyOf(o)), to, taken: here, mode });
  }
  return res;
}

/** The `read_objects` edit for these landings. */
export function readEdit(file: string, l: Landing[], fx: FixtureLanding[] = []) {
  return {
    op: 'read_objects', file, fixtures: fx.map((f) => ({ from: f.fx.id, to: f.to })),
    picks: l.filter((x) => !x.same).map((x) => ({ pool: x.obj.pool, from: x.obj.id, to: x.to, mode: x.mode === 'overwrite' ? 'overwrite' : x.mode === 'merge' ? 'merge' : 'empty' })),
  };
}

/** The other show's fixtures as tiles; `same` = this show has a fixture with that ID. */
export function fixtureObjects(scan: Scan, show: Show): ScanObject[] {
  const here = new Set(show.fixtures.map((f) => Number(f.id)));
  return scan.fixture_list.map((f) => ({ pool: 'fixture', id: f.id, slot: f.id, name: f.name, uses: [], same: here.has(f.id) }));
}

export interface FixtureLanding { fx: ScanFixture; to: number; /** Name of this show's fixture with the same ID. */ taken?: string; /** Patch kept, else lands unpatched (address taken here). */ patched: boolean }

/**
 * Where picked fixtures land (as the engine's psr::read_fixtures): their
 * own ID when free here, else the next ID free here and in the other show.
 * The DMX address is kept unless it overlaps a fixture here or one read
 * before it.
 */
export function fixtureLandings(scan: Scan, show: Show, picked: Set<string>): FixtureLanding[] {
  const ids = new Set(show.fixtures.map((f) => Number(f.id)));
  const theirs = new Set(scan.fixture_list.map((f) => f.id));
  const foot = (type: string, mode: string) => show.fixture_types.find((t) => t.id === type)?.modes.find((m) => m.name === mode)?.footprint ?? 1;
  const used: { u: number; a: number; e: number }[] = show.fixtures.filter((f) => f.patch).map((f) => ({ u: f.patch!.universe, a: f.patch!.address, e: f.patch!.address + Math.max(1, foot(f.fixture_type, f.mode)) - 1 }));
  const out: FixtureLanding[] = [];
  for (const fx of scan.fixture_list.filter((f) => picked.has(`fixture:${f.id}`))) {
    let to = fx.id;
    const taken = show.fixtures.find((f) => Number(f.id) === fx.id)?.name;
    if (ids.has(to)) { to++; while (ids.has(to) || theirs.has(to)) to++; }
    ids.add(to);
    let patched = !!fx.patch;
    if (fx.patch) {
      const a = fx.patch.address, e = a + Math.max(1, fx.footprint) - 1;
      patched = a > 0 && e <= 512 && !used.some((x) => x.u === fx.patch!.universe && x.a <= e && a <= x.e);
      if (patched) used.push({ u: fx.patch.universe, a, e });
    }
    out.push({ fx, to, taken, patched });
  }
  return out;
}

/** Fixtures an object stores values for that will be neither in this show nor read with it: their values are left out. */
export function lacking(o: ScanObject, show: Show, fx: FixtureLanding[]): { missing: number; total: number } {
  const here = new Set(show.fixtures.map((f) => Number(f.id)));
  for (const f of fx) here.add(f.fx.id);
  const all = o.fixtures ?? [];
  return { missing: all.filter((f) => !here.has(f)).length, total: all.length };
}

/** "4.11" for presets, "11" for the rest. */
export const slotName = (o: ScanObject, to = o.slot) => (o.pool === 'preset' ? `${o.preset_pool}.${to}` : `${to}`);
