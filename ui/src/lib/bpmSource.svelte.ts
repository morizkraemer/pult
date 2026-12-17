// MOCKUP ONLY (thread "Get live BPM into speed masters"): which BPM source
// each speed master follows, and the Ableton Link session pultd sees. No
// engine behind it yet; state lives in this tab so the screens can be shown.
export type BpmSource = 'manual' | 'link';

class BpmSources {
  /** pultd joined the Link session (Menu > Network). */
  linkOn = $state(true);
  /** Other apps in the Link session. */
  peers = $state<string[]>(['ShowControl']);
  /** Session tempo. */
  tempo = $state(127.5);
  sources = $state<Record<number, BpmSource>>({ 1: 'link' });

  of(n: number): BpmSource {
    return this.sources[n] ?? 'manual';
  }
  set(n: number, s: BpmSource) {
    this.sources = { ...this.sources, [n]: s };
  }
  /** Masters following Link. */
  followers(): number[] {
    return Object.entries(this.sources).filter(([, s]) => s === 'link').map(([n]) => Number(n));
  }
  /** BPM a linked master shows (null when it follows nothing live). */
  bpm(n: number): number | null {
    return this.of(n) === 'link' && this.linkOn && this.peers.length ? this.tempo : null;
  }
}
export const bpmSources = new BpmSources();
