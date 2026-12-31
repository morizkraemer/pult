type Obj = Record<string, unknown>;
const isObj = (v: unknown): v is Obj => typeof v === 'object' && v !== null;

/**
 * `next` with every part that has the same content as in `prev` replaced by
 * prev's own object (`prev` itself when nothing changed). pultd sends the state
 * and the show whole, all new objects; after this, only what changed is new, and
 * a $derived that hangs on another part has nothing to do.
 * Items of a list are matched by their `id`, so one more or less doesn't make
 * the rest new. Changes `next` in place: only for messages just parsed.
 */
export function share<T>(prev: unknown, next: T): T {
  if (Object.is(prev, next)) return next;
  if (!isObj(prev) || !isObj(next) || Array.isArray(prev) !== Array.isArray(next)) return next;
  let same = true;
  if (Array.isArray(next)) {
    const old = prev as unknown as unknown[], now = next as unknown[];
    let byId: Map<unknown, unknown> | undefined;
    for (let i = 0; i < now.length; i++) {
      const n = now[i];
      let p = old[i];
      if (isObj(n) && 'id' in n && (!isObj(p) || p.id !== n.id)) {
        byId ??= new Map(old.filter(isObj).map((x) => [x.id, x]));
        p = byId.get(n.id);
      }
      const s = share(p, n);
      if (s !== n) now[i] = s;
      if (!Object.is(s, old[i])) same = false;
    }
    return same && old.length === now.length ? (prev as T) : next;
  }
  const keys = Object.keys(next);
  for (const k of keys) {
    const s = share(prev[k], next[k]);
    if (s !== next[k]) (next as Obj)[k] = s;
    if (!Object.is(s, prev[k]) || !(k in prev)) same = false;
  }
  return same && Object.keys(prev).length === keys.length ? (prev as T) : next;
}
