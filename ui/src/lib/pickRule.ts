// One rule for everything that picks from a list (Moriz, 31 Dec 2026): the
// number of choices decides what a tap does, never the single setting.
//   a number                 -> the number pad
//   1 choice                 -> already set: plain, nothing to tap; else a tap takes it
//   2 fixed options          -> a tap switches, hold or right-click opens the list
//   more                     -> the list; a search field from FILTER_FROM entries on
// Things from the show or the hardware (sequences, surfaces, network cards ...) are
// not fixed: two of them still open the list, or a tap would change meaning as the show grows.

/** Shorter lists have no search field. */
export const FILTER_FROM = 9;

export type PickTap = { does: 'nothing' | 'list' } | { does: 'take' | 'switch'; to: number };

/** What a tap does. `fixed`: Pult's own options. `more`: the list also offers something besides the choices (None, "+ New ..."). */
export function pickTap(on: boolean[], o: { fixed?: boolean; more?: boolean } = {}): PickTap {
  if (o.more) return { does: 'list' };
  if (on.length === 1) return on[0] ? { does: 'nothing' } : { does: 'take', to: 0 };
  if (on.length === 2 && o.fixed && on[0] !== on[1]) return { does: 'switch', to: on[0] ? 1 : 0 };
  return { does: 'list' };
}
