// Every output frame for the 3D window. pultd sends each one over its own
// connection (`/frames`, see api.rs); they reach the drawing in bunches, so
// they wait here and come out one per picture, at the pace pultd made them.

/** The values of each universe. */
export type Universes = Map<number, Uint8Array>;
interface Frame { time: number; dmx: Universes }
/** A channel a flash can sit on: its place in the universe, and that of its fine half. */
export type Flashing = Map<number, { at: number; fine: number | null }[]>;

/** Seconds a frame waits, so that one arriving a little late is still in time. */
const WAIT = 0.03;
/** Frames that may be overdue before several go into one picture. */
const BEHIND = 3;

export class Playout {
  /** Channels where a flash shorter than a picture must not get lost. */
  flashing: Flashing = new Map();
  private queue: Frame[] = [];
  private shown: Universes = new Map();
  /** This clock minus pultd's, by the frames that came quickest. */
  private offset: number | null = null;
  private lastTime = 0;

  /** A frame came in at `now` (seconds). */
  push(time: number, dmx: Universes, now: number) {
    const o = now - time, was = this.offset;
    // pultd was restarted, or this window slept: start over.
    if (was === null || time < this.lastTime || o > was + 1) { this.offset = o; this.queue = []; }
    // Lets go slowly, so two clocks that drift apart stay together.
    else this.offset = Math.min(o, was + (time - this.lastTime) * 0.01);
    this.lastTime = time;
    this.queue.push({ time, dmx });
  }

  /** Frames of a connection that is gone. */
  clear() { this.queue = []; this.offset = null; }

  /** What the picture drawn at `now` shows; null = still the same. */
  next(now: number): Universes | null {
    const due = this.queue.filter((f) => f.time + this.offset! + WAIT <= now).length;
    if (!due) return null;
    // One frame per picture, also when they came late. Only a drawing too slow
    // for them all gets several at once.
    const some = this.queue.splice(0, Math.max(1, due - BEHIND)), last = some[some.length - 1];
    let dmx = last.dmx;
    if (some.length > 1) {
      dmx = this.folded(some);
      // What it ends on comes with the next picture.
      if (dmx !== last.dmx && !this.queue.length) this.queue.unshift(last);
    }
    return this.shown = dmx;
  }

  /** Several frames as one: the last, but every light as far from what it showed as it got, so a short flash or a short dark both show. */
  private folded(some: Frame[]): Universes {
    const last = some[some.length - 1].dmx;
    let out = last;
    for (const [u, channels] of this.flashing) {
      const end = last.get(u), was = this.shown.get(u);
      if (!end || !was) continue;
      let values = end;
      for (const { at, fine } of channels) {
        const read = (b: Uint8Array) => (b[at] << 8) | (fine === null ? 0 : b[fine]);
        const from = read(was);
        let best: Uint8Array = end;
        for (const f of some) { const b = f.dmx.get(u); if (b && Math.abs(read(b) - from) > Math.abs(read(best) - from)) best = b; }
        if (best === end) continue;
        if (values === end) values = end.slice();
        values[at] = best[at];
        if (fine !== null) values[fine] = best[fine];
      }
      if (values !== end) { if (out === last) out = new Map(last); out.set(u, values); }
    }
    return out;
  }
}

/** One message of `/frames`: its time, then number and 512 values per universe. */
export function readFrame(data: ArrayBuffer): Frame {
  const v = new DataView(data), dmx: Universes = new Map();
  for (let i = 8; i + 514 <= data.byteLength; i += 514) dmx.set(v.getUint16(i, true), new Uint8Array(data, i + 2, 512));
  return { time: v.getFloat64(0, true), dmx };
}

/** pultd sends at least one frame a second: silent for this long = gone. */
const SILENT_MS = 4000;
const RETRY_MS = 1000;

/** The connection to `/frames`; open only while it has a `url`. */
export class Feed {
  private ws: WebSocket | null = null;
  private url: string | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  constructor(private playout: Playout) {}

  open(url: string | null) {
    if (url === this.url) return;
    this.url = url;
    this.connect();
  }

  private connect() {
    clearTimeout(this.timer);
    if (this.ws) { this.ws.onmessage = this.ws.onclose = null; this.ws.close(); this.ws = null; }
    this.playout.clear();
    if (!this.url) return;
    const ws = this.ws = new WebSocket(this.url);
    ws.binaryType = 'arraybuffer';
    const again = (ms: number) => { clearTimeout(this.timer); this.timer = setTimeout(() => this.connect(), ms); };
    again(SILENT_MS);
    ws.onmessage = (e: MessageEvent<ArrayBuffer>) => {
      const { time, dmx } = readFrame(e.data);
      this.playout.push(time, dmx, performance.now() / 1000);
      again(SILENT_MS);
    };
    ws.onclose = () => again(RETRY_MS);
  }
}
