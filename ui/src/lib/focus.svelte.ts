// The focused value (calculator canvas, board D): the encoder tile or
// number field touched last. A controller encoder bound to "Select encoder" (encoder 0)
// (Menu > Surfaces, encoder index 0; the Traktor F1's Browse knob) turns it,
// the Calc key opens the calculator for it, Focus next / prev move along.
// Not MA3: its screen encoder walks windows; this reaches any value with one knob.

export type FocusTarget = {
  /** Same id = same value (the frame follows it). */
  id: string;
  /** Short name for the chip by the command line. */
  label: string;
  /** Current value as text, for the chip. */
  text: () => string;
  /** `delta` in encoder units (1.0 = a full turn of the range). */
  turn: (delta: number) => void;
  calc: () => void;
  /** The next / previous value in the same place (dir 1 / -1). */
  step?: (dir: number) => FocusTarget | null;
};

class Focus {
  cur = $state.raw<FocusTarget | null>(null);
  set(t: FocusTarget) { this.cur = t; }
  clear() { this.cur = null; }
  is(id: string) { return this.cur?.id === id; }
  turn(delta: number) { this.cur?.turn(delta); }
  calc() { this.cur?.calc(); }
  step(dir: number) {
    const n = this.cur?.step?.(dir);
    if (n) this.cur = n;
  }
}

export const focus = new Focus();

/**
 * Whole steps out of encoder turns: a field that moves in steps (a time by
 * 0.1 s, a count by 1) gets one step per `per` of turn; leftovers carry.
 */
export function stepper(per = 0.01) {
  let acc = 0;
  return (delta: number): number => {
    acc += delta / per;
    const n = acc > 0 ? Math.floor(acc) : Math.ceil(acc);
    acc -= n;
    return n;
  };
}
