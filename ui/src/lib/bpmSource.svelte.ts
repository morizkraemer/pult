// Where each speed master's BPM comes from (Pult addition): Manual (Learn,
// typed BPM) or the Ableton Link session pultd listens to (Menu > Network).
import { engine } from './engine.svelte';

export type BpmSource = 'manual' | 'link';

class BpmSources {
  /** pultd listens to Link (show setting ui.link). */
  get linkOn(): boolean { return engine.show?.ui?.link === true; }
  setLinkOn(on: boolean) { return engine.send({ cmd: 'set_ui', key: 'link', value: on }); }
  /** Link apps in the session. */
  get peers(): number { return engine.snap?.link?.peers ?? 0; }
  get tempo(): number | null { return engine.snap?.link?.tempo ?? null; }
  get error(): string | null { return engine.snap?.link?.error ?? null; }

  of(n: number): BpmSource { return engine.snap?.state.bpm_source?.[String(n)] ?? 'manual'; }
  set(n: number, source: BpmSource) { return engine.send({ cmd: 'bpm_source', master: n, source }); }
  /** Masters following Link. */
  followers(): number[] {
    return Object.entries(engine.snap?.state.bpm_source ?? {}).filter(([, s]) => s === 'link').map(([n]) => Number(n)).sort((a, b) => a - b);
  }
  /** What a master on Link is doing, for its settings. */
  status(): string {
    if (!this.linkOn) return 'Link is off in Menu > Network: keeps the last BPM.';
    if (this.error) return `Link: ${this.error}`;
    const t = this.tempo;
    if (!this.peers || t == null) return 'No Link app found on the network: keeps the last BPM.';
    return `Following ${t.toFixed(1)} BPM from ${this.peers} Link app${this.peers === 1 ? '' : 's'}. Learn or typing a BPM switches back to Manual.`;
  }
}
export const bpmSources = new BpmSources();
