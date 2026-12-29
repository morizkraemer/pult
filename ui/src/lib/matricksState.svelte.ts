// The programmer's MAtricks as the MAtricks window edits them, and the
// MAtricks pool (MA3 Data Pools > MAtricks: Store MAtricks n, MAtricks n).
// The pool is part of the show (show.matricks; edits put_matricks / delete_matricks).
import { engine } from './engine.svelte';
import { NO_MATRICKS, toMatricks, type Matricks } from './types';

export interface StoredMatricks { id: number; name: string; appearance?: number | null; matricks: Matricks }

/** What the MAtricks controls work on: the programmer's MAtricks, or one pool object (Edit MAtricks n). */
export interface MatricksSource { readonly m: Matricks; set(m: Matricks): void; reset(): void }

/** Same settings, as text (null layers and steps left out). */
export function canon(m: Matricks): string {
  const ax = (a: Matricks['x']) => [a.block, a.group, a.wings, a.width, a.shuffle, a.shift, a.invert, a.step ?? null, a.fade ?? null, a.delay ?? null, a.speed ?? null, a.phase ?? null];
  return JSON.stringify([m.active, ax(m.x), ax(m.y), ax(m.z), m.shuffle_mode, m.invert_style, m.transform, m.align, m.align_transition]);
}

export function readPool(raw: unknown): StoredMatricks[] {
  if (!Array.isArray(raw)) return [];
  return raw.flatMap((e): StoredMatricks[] => (e && typeof e === 'object' && typeof (e as StoredMatricks).id === 'number'
    ? [{ id: (e as StoredMatricks).id, name: String((e as StoredMatricks).name ?? ''), appearance: (e as StoredMatricks).appearance ?? null, matricks: toMatricks((e as StoredMatricks).matricks) }]
    : [])).sort((a, b) => a.id - b.id);
}

const samePool = (a: StoredMatricks[], b: StoredMatricks[]) => {
  const text = (l: StoredMatricks[]) => JSON.stringify(l.map((x) => [x.id, x.name, x.appearance ?? null, canon(x.matricks)]));
  return text(a) === text(b);
};

class MatricksState implements MatricksSource {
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
    if (l && Date.now() < l.until && !samePool(shown, l.list)) return l.list;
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
  async #save(list: StoredMatricks[], edits: Record<string, unknown>[]) {
    const until = Date.now() + 3000;
    this.#localPool = { list, until };
    try {
      await engine.send({ cmd: 'edit_batch', edits } as never);
      // Stored: the echo is here or about to be. Don't cover a later Oops.
      if (this.#localPool?.until === until) this.#localPool = { list, until: Math.min(until, Date.now() + 300) };
    } catch (e) {
      if (this.#localPool?.until === until) this.#localPool = null;
      throw e;
    }
  }
  #put(e: StoredMatricks) {
    return this.#save([...this.pool.filter((p) => p.id !== e.id), e].sort((a, b) => a.id - b.id), [{ op: 'put_matricks', matricks: e }]);
  }
  /** Changes a stored object (Edit MAtricks n); the programmer keeps its own. */
  async change(id: number, f: Partial<Omit<StoredMatricks, 'id'>>) {
    const old = this.pool.find((p) => p.id === id);
    if (!old) throw new Error(`no MAtricks ${id}`);
    await this.#put(structuredClone($state.snapshot({ ...old, ...f })) as StoredMatricks);
  }
  async store(id: number, name?: string) {
    const old = this.pool.find((p) => p.id === id);
    const e: StoredMatricks = { id, name: name ?? old?.name ?? `MAtricks ${id}`, appearance: old?.appearance ?? null, matricks: structuredClone($state.snapshot(this.m)) as Matricks };
    this.#from = id;
    await this.#put(e);
  }
  call(id: number) {
    const p = this.pool.find((x) => x.id === id);
    if (!p) throw new Error(`no MAtricks ${id}`);
    this.#from = id;
    this.set(structuredClone($state.snapshot(p.matricks)) as Matricks);
  }
}

export const matricks = new MatricksState();
