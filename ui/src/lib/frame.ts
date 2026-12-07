// Sends high-rate input (faders, encoders) at most once per display frame.
// A finger on a 120 Hz screen, or ten faders at once, would otherwise send a
// WebSocket message for every pointer event.

const raf: (f: () => void) => unknown =
  typeof requestAnimationFrame === 'function' ? requestAnimationFrame : (f) => setTimeout(f, 16);

/** Keeps only the latest value; `flush` sends it now (use on release). */
export function latest<T>(send: (v: T) => void) {
  let value: T;
  let pending = false;
  let scheduled = false;
  const flush = () => {
    scheduled = false;
    if (!pending) return;
    pending = false;
    send(value);
  };
  return {
    push(v: T) {
      value = v;
      pending = true;
      if (!scheduled) { scheduled = true; raf(flush); }
    },
    flush,
  };
}

/** Adds up relative moves (encoder turns) and sends the sum once per frame. */
export function summed(send: (delta: number) => void) {
  let sum = 0;
  let scheduled = false;
  const flush = () => {
    scheduled = false;
    if (sum === 0) return;
    const d = sum;
    sum = 0;
    send(d);
  };
  return {
    push(d: number) {
      sum += d;
      if (!scheduled) { scheduled = true; raf(flush); }
    },
    flush,
  };
}
