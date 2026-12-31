/** Puts `prev`'s own object back for every part of `next` with the same content,
 * so whatever is derived from that part alone sees no change. */
export function keepParts<T extends object>(prev: T | undefined, next: T): T {
  if (!prev) return next;
  for (const k of Object.keys(next) as (keyof T)[]) {
    const a = prev[k], b = next[k];
    if (a !== b && a && b && typeof a === 'object' && typeof b === 'object' && JSON.stringify(a) === JSON.stringify(b)) next[k] = a;
  }
  return next;
}
