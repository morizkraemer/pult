// The programmer's MAtricks as the MAtricks window edits them, and the
// MAtricks pool (MA3 Data Pools > MAtricks: Store MAtricks n, MAtricks n).
// The pool is part of the show (show.matricks; edits put_matricks / delete_matricks).
import { engine } from './engine.svelte';
import { NO_MATRICKS, toMatricks, type Matricks } from './types';

export interface StoredMatricks { id: number; name: string; matricks: Matricks }

/** Same settings, as text (null layers and steps left out). */
export function canon(m: Matricks): string {
  const ax = (a: Matricks['x']) => [a.block, a.group, a.wings, a.width, a.shuffle, a.shift, a.invert, a.step ?? null, a.fade ?? null, a.delay ?? null, a.speed ?? null, a.phase ?? null];
  return JSON.stringify([m.active, ax(m.x), ax(m.y), ax(m.z), m.shuffle_mode, m.invert_style, m.transform, m.align]);
}

export function readPool(raw: unknown): StoredMatricks[] {
  if (!Array.isArray(raw)) return [];
  return raw.flatMap((e): StoredMatricks[] => (e && typeof e === 'object' && typeof (e as StoredMatricks).id === 'number'
    ? [{ id: (e as StoredMatricks).id, name: String((e as StoredMatricks).name ?? ''), matricks: toMatricks((e as StoredMatricks).matricks) }]
    : [])).sort((a, b) => a.id - b.id);
}

class MatricksState {
  /** Our last write until the engine echoes it (taps faster than the snapshot). */
  #local = $state<{ m: Matricks; until: number } | null>(null);
  #localPool = $state<{ list: StoredMatricks[]; until: number } | null>(null);
  /** Pool object the current MAtricks were called from or stored to. */
  #from = $state<number | null>(null);

  get m(): Matricks {
    const shown = toMatricks(engine.snap?.state.programmer.matricks);
    const l = this.#local;
    if (l && Date.now() < l.until && canon(shown) !== canon(l.m)) return l.m;
    return shown;
  }
  set(m: Matricks) {
    this.#local = { m, until: Date.now() + 1500 };
    engine.fire({ cmd: 'set_matricks', matricks: m });
  }
  reset() { this.set({ ...structuredClone(NO_MATRICKS), align: this.m.align }); }

  get pool(): StoredMatricks[] {
    const shown = readPool(engine.show?.matricks);
    const l = this.#localPool;
    if (l && Date.now() < l.until && JSON.stringify(shown) !== JSON.stringify(l.list)) return l.list;
    return shown;
  }
  /** The pool object that holds exactly the current MAtricks (lit in the pool). */
  get from(): number | null {
    const c = canon(this.m);
    const p = this.pool;
    if (this.#from !== null && p.some((x) => x.id === this.#from && canon(x.matricks) === c)) return this.#from;
    return p.find((x) => canon(x.matricks) === c && canon(x.matricks) !== canon(NO_MATRICKS))?.id ?? null;
  }
  /** Shows the new pool at once (until the engine echoes it) and sends the edits. */
  #save(list: StoredMatricks[], edits: Record<string, unknown>[]) {
    this.#localPool = { list, until: Date.now() + 3000 };
    return engine.send({ cmd: 'edit_batch', edits } as never);
  }
  async store(id: number, name?: string) {
    const old = this.pool.find((p) => p.id === id);
    const e: StoredMatricks = { id, name: name ?? old?.name ?? `MAtricks ${id}`, matricks: structuredClone($state.snapshot(this.m)) as Matricks };
    this.#from = id;
    await this.#save([...this.pool.filter((p) => p.id !== id), e].sort((a, b) => a.id - b.id), [{ op: 'put_matricks', matricks: e }]);
  }
  call(id: number) {
    const p = this.pool.find((x) => x.id === id);
    if (!p) throw new Error(`no MAtricks ${id}`);
    this.#from = id;
    this.set(structuredClone($state.snapshot(p.matricks)) as Matricks);
  }
  async remove(ids: number[]) {
    const left = this.pool.filter((p) => !ids.includes(p.id));
    if (left.length === this.pool.length) throw new Error(`no MAtricks ${ids.join(', ')}`);
    await this.#save(left, [{ op: 'delete_matricks', ids }]);
  }
  async label(id: number, name: string) {
    const old = this.pool.find((p) => p.id === id);
    if (!old) throw new Error(`no MAtricks ${id}`);
    await this.#save(this.pool.map((p) => (p.id === id ? { ...p, name } : p)), [{ op: 'put_matricks', matricks: { ...$state.snapshot(old), name } }]);
  }
}

export const matricks = new MatricksState();
