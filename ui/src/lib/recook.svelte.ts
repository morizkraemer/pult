// MA3 cooked cues, but better: when a group or preset change leaves cues
// out of date, ask which ones to update (Update all / Choose / Keep)
// instead of changing them silently. The engine keeps them as stored and
// lists them (snapshot stale_cues); kept ones show a marker in the Cue
// sheet and the Sequences pool until they are cooked.

import { engine } from './engine.svelte';
import type { Show, StaleCue } from './types';

export const cueKey = (s: number, n: number) => `${s}:${n}`;
const sig = (c: StaleCue) => `${cueKey(c.sequence, c.number)}|${c.change ?? ''}|${c.lines.join(',')}`;

class Recook {
  /** Signatures the user already answered (Keep): not asked again. */
  private answered = new Set<string>();
  /** Cues the pop-up asks about now. */
  ask = $state<StaleCue[] | null>(null);
  choosing = $state(false);
  chosen = $state<string[]>([]);
  /** Open editors: a group or preset takes many small changes there, so the question waits until it closes. */
  private editing = $state(0);
  private waiting = false;
  /** An editor opens; returns what to call when it closes. */
  hold() {
    this.editing++;
    return () => { this.editing--; };
  }

  get stale(): StaleCue[] { return engine.snap?.stale_cues ?? []; }
  isStale(seq: number, num: number) { return this.stale.some((c) => c.sequence === seq && c.number === num); }
  staleSeq(seq: number) { return this.stale.some((c) => c.sequence === seq); }
  of(seq: number, num: number) { return this.stale.find((c) => c.sequence === seq && c.number === num) ?? null; }

  /** Called on every snapshot: new out-of-date cues open the pop-up, but
   * only on the screen that made the change (it sent a command just
   * before). Other screens only show the markers (Moriz, 12 Dec). */
  check() {
    const fresh = this.stale.filter((c) => !this.answered.has(sig(c)));
    const editing = this.editing > 0;
    if (!fresh.length || this.ask) return;
    if (editing) {
      if (performance.now() - engine.lastChange <= 2000) this.waiting = true;
      return;
    }
    const waited = this.waiting;
    this.waiting = false;
    if (!waited && performance.now() - engine.lastChange > 2000) {
      for (const c of fresh) this.answered.add(sig(c));
      return;
    }
    this.ask = fresh;
    this.choosing = false;
    this.chosen = fresh.map((c) => cueKey(c.sequence, c.number));
  }

  async update(cues: StaleCue[] | null) {
    const body = cues ? { cues: cues.map((c) => ({ sequence: c.sequence, number: c.number })) } : {};
    await engine.send({ cmd: 'edit', op: 'update_cooked', ...body } as never);
  }

  async answer(what: 'all' | 'chosen' | 'keep') {
    const ask = this.ask ?? [];
    for (const c of ask) this.answered.add(sig(c));
    this.ask = null;
    if (what === 'all') await this.update(ask);
    else if (what === 'chosen') await this.update(ask.filter((c) => this.chosen.includes(cueKey(c.sequence, c.number))));
  }
}

export const recook = new Recook();

/** "Group 1 RGB", "Preset 4.3 White": what changed, for the pop-up and markers. */
export function why(show: Show | null, cues: StaleCue[]): string {
  const g = [...new Set(cues.flatMap((c) => c.groups ?? []))];
  const p = [...new Set(cues.flatMap((c) => c.presets ?? []))];
  const gn = g.map((id) => `Group ${id}${show?.groups.find((x) => x.id === id)?.name ? ' ' + show!.groups.find((x) => x.id === id)!.name : ''}`);
  const pn = p.map((id) => `Preset ${show?.presets.find((x) => x.id === id)?.name ?? id}`);
  const parts = [...gn.map((x) => `${x}: fixtures changed`), ...pn.map((x) => `${x}: attributes changed`)];
  return parts.join(' · ') || 'fixtures re-patched';
}

engine.onOpen.push(() => { engine.send({ cmd: 'set_recook', ask: true } as never).catch(() => {}); });
