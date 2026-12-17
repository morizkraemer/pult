// DJ decks: linkscope's Pro DJ Link players, relayed by pultd (decks.rs).
// pultd reads linkscope only while a screen watches (a DJ decks window or
// Menu > Network is open); `use()` counts those here.

import { engine } from './engine.svelte';

export interface DecksStatus {
  state: 'searching' | 'connecting' | 'connected' | 'error';
  address: string | null; host: string | null; typed: boolean; error: string | null;
}
export interface Track { key: string; title: string | null; artist: string | null; duration: number | null; loaded: boolean }
export interface Deck {
  number: number; name: string; type: string;
  bpm: number | null; trackBpm: number | null; pitch: number | null;
  playing: boolean; master: boolean; sync: boolean; onAir: boolean;
  beat: number | null; beatInBar: number | null; positionMs: number | null;
  track: Track | null;
}
export interface Feed { virtualPlayer?: number; mixerOnAir?: boolean[] | null; devices: Deck[] }
export interface Cue { hot: number; start_ms: number; end_ms?: number | null; color?: string | null }
export interface Asset {
  /** Detail waveform: 150 columns a second, 4 bytes each (height, r, g, b). */
  detail: Uint8Array | null;
  preview: { heights: number[]; colors: string[] } | null;
  beats: { inBar: number; ms: number }[]; barNo: number[]; cues: Cue[];
  /** Zoom fixed per track (first tempo seen), so cached tiles stay valid. */
  zoomBpm: number;
  tiles: Map<string, HTMLCanvasElement>;
  overview: { W: number; H: number; cv: HTMLCanvasElement } | null;
}

/** How a playing deck's shown position catches up with a new report (ms). */
const SETTLE = 250;

class Decks {
  status = $state.raw<DecksStatus>({ state: 'searching', address: null, host: null, typed: false, error: null });
  feed = $state.raw<Feed | null>(null);
  /** Bumped when an asset finished loading, so windows redraw. */
  assetsRev = $state(0);
  /** performance.now() when the feed came. */
  at = 0;
  private users = 0;
  private assets = new Map<string, Asset>();
  /** Per deck: report position, its time, and the correction being worked off. */
  private anchors = new Map<number, { pos: number; at: number; corr: number; key: string | null }>();

  constructor() {
    engine.onDecks = (msg) => this.receive(msg);
    engine.onOpen.push(() => { if (this.users) engine.post({ cmd: 'decks_watch', on: true } as any); });
  }

  /** Counts a watcher while it lives; returns the stop function. */
  use(): () => void {
    if (this.users++ === 0) engine.post({ cmd: 'decks_watch', on: true } as any);
    let done = false;
    return () => {
      if (done) return;
      done = true;
      if (--this.users === 0) engine.post({ cmd: 'decks_watch', on: false } as any);
    };
  }

  private receive(msg: { status: DecksStatus; feed: Feed | null }) {
    const now = performance.now();
    // Keep the shown playheads smooth: new reports move them over SETTLE ms.
    for (const d of msg.feed?.devices ?? []) {
      const key = d.track?.key ?? null;
      const prev = this.anchors.get(d.number);
      const shown = prev && prev.key === key ? this.shownPos(d.number, now) : null;
      const pos = d.positionMs ?? 0;
      const corr = shown != null && d.playing && Math.abs(shown - pos) < 400 ? shown - pos : 0;
      this.anchors.set(d.number, { pos, at: now, corr, key });
    }
    this.at = now;
    this.status = msg.status;
    this.feed = msg.feed;
    this.prune();
  }

  private rate(d: Deck | undefined) {
    return d && d.playing && d.bpm && d.trackBpm ? d.bpm / d.trackBpm : 0;
  }

  private shownPos(n: number, now: number): number | null {
    const a = this.anchors.get(n);
    if (!a) return null;
    const d = this.feed?.devices.find((x) => x.number === n);
    const t = now - a.at;
    return a.pos + t * this.rate(d) + a.corr * Math.max(0, 1 - t / SETTLE);
  }

  /** Where the deck's playhead is now (ms), moved on from the last report. */
  pos(d: Deck, now = performance.now()): number {
    return this.shownPos(d.number, now) ?? d.positionMs ?? 0;
  }

  get players(): Deck[] {
    const f = this.feed;
    return (f?.devices ?? []).filter((d) => d.type === 'player' && d.number !== f?.virtualPlayer);
  }

  /** Waveform, beat grid and cues of the deck's track, loaded once it is ready. */
  asset(d: Deck): Asset | null {
    const t = d.track;
    if (!t || !t.loaded) return null;
    let a = this.assets.get(t.key);
    if (a) return a;
    a = { detail: null, preview: null, beats: [], barNo: [], cues: [], zoomBpm: d.trackBpm || 120, tiles: new Map(), overview: null };
    this.assets.set(t.key, a);
    const it = a;
    const get = (kind: string) => fetch(`/decks/asset/${kind}/${encodeURIComponent(t.key)}`).then((r) => (r.ok ? r : null)).catch(() => null);
    const done = () => { this.assetsRev++; };
    get('detail').then((r) => r?.arrayBuffer()).then((b) => { if (b) { it.detail = new Uint8Array(b); done(); } });
    get('preview').then((r) => r?.json()).then((j) => { if (j?.heights) { it.preview = j; done(); } });
    get('track').then((r) => r?.json()).then((j) => {
      if (!j) return;
      it.beats = (j.beats ?? []).map(([inBar, ms]: [number, number]) => ({ inBar, ms }));
      let bar = 0;
      it.barNo = it.beats.map((b) => (b.inBar === 1 ? ++bar : bar));
      it.cues = j.cues ?? [];
      done();
    });
    return a;
  }

  /** Forgets tracks no deck holds any more. */
  private prune() {
    const held = new Set(this.feed?.devices.map((d) => d.track?.key).filter(Boolean));
    for (const k of this.assets.keys()) if (!held.has(k)) this.assets.delete(k);
  }

  setAddress(a: string) {
    engine.fire({ cmd: 'set_ui', key: 'linkscope', value: a.trim() || null } as any);
  }
  get address(): string {
    const v = (engine.show?.ui as Record<string, unknown> | undefined)?.linkscope;
    return typeof v === 'string' ? v : '';
  }
}

export const decks = new Decks();
