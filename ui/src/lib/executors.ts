import type { Assignment, Executor, FaderFunction, KeyFunction, PlaybackView, Show, Snapshot } from './types';
import { cueNum } from './execDisplay';

/** MA3 has 16 speed masters (Master 3.1-3.16). */
export const SPEED_MASTERS = 16;
/** The speed master number an assignment holds, if it is one. */
export const speedMasterOf = (a: Assignment | undefined): number | null =>
  a && typeof a === 'object' && 'speed_master' in a ? a.speed_master : null;
/** Fader level of speed master `n` (0..1, 0.5 = normal). */
export const speedLevel = (snap: Snapshot | null | undefined, n: number) => snap?.state.speed_levels?.[String(n)] ?? 0.5;
/** A speed master's current speed: "128 bpm" when it has a BPM, else "x1.00". */
export function speedMasterText(snap: Snapshot | null | undefined, n: number): string {
  const level = speedLevel(snap, n);
  const bpm = snap?.state.speed_bpm?.[String(n)];
  return bpm ? `${Math.round(bpm * level * 2)} bpm` : `x${(level * 2).toFixed(2)}`;
}
/** Executors speed master `n` is assigned to ("1.11", …). */
export const speedMasterExecs = (show: Show | null | undefined, n: number) =>
  (show?.executors ?? []).filter((e) => speedMasterOf(e.assignment) === n);

export interface ExecView {
  slot: number;
  exec: Executor | null;
  name: string;
  /** What the strip's lower line says: current → next cue, or the master type. */
  info: string;
  level: number;
  running: boolean;
  sequence: number | null;
  isSequence: boolean;
  playback: PlaybackView | null;
}

export function execName(show: Show, e: Executor): string {
  const a = e.assignment;
  if (a === 'grand_master') return 'Grand master';
  if (a === 'rate_master') return 'Rate master';
  if (a === 'empty') return '';
  if ('speed_master' in a) return `Speed 3.${a.speed_master}`;
  if ('sequence' in a) return show.sequences.find((s) => s.id === a.sequence)?.name || `Sequence ${a.sequence}`;
  return `${show.groups.find((g) => g.id === a.group_master)?.name ?? 'Group ' + a.group_master} master`;
}

/** Highest executor page (pult-core MAX_PAGE). */
export const MAX_PAGE = 9999;

/**
 * The executor reached at `slot` while `page` is current (pult-core
 * Show::visible_executor): a fixed executor shows on every page and covers
 * that slot; one fixed on `page` itself comes first, then the lowest page.
 */
export function visibleExecutor(show: Show, page: number, slot: number): Executor | null {
  const own = show.executors.find((x) => x.page === page && x.slot === slot) ?? null;
  if (own?.fixed) return own;
  const fixed = show.executors.filter((x) => x.fixed && x.slot === slot).sort((a, b) => a.page - b.page)[0];
  return fixed ?? own;
}

/** A page's name, or '' when it has none. */
export function pageName(show: Show | null | undefined, page: number): string {
  return show?.pages?.find((p) => p.number === page)?.name ?? '';
}


/** What an executor slot shows while `page` is current. */
export function execView(show: Show, snap: Snapshot | null, page: number, slot: number): ExecView {
  const e = visibleExecutor(show, page, slot);
  const seq = e && typeof e.assignment === 'object' && 'sequence' in e.assignment ? e.assignment.sequence : null;
  const pb = seq != null ? snap?.playbacks.find((p) => p.sequence === seq) ?? null : null;
  // An untouched fader is at full in the engine (speed masters: at 50 %,
  // normal speed). Rate and Speed faders likewise: 50 % = normal.
  const half = e && (e.assignment === 'rate_master' || e.fader === 'rate' || e.fader === 'speed');
  let level = e ? snap?.state.faders[String(e.id)] ?? (half ? 0.5 : 1) : 0;
  if (e?.assignment === 'grand_master') level = snap?.state.grand_master ?? 1;
  const sm = speedMasterOf(e?.assignment);
  if (sm != null) level = speedLevel(snap, sm);
  let info = '';
  if (pb) info = `${cueNum(pb.cue_number)} ${pb.cue_name}` + (pb.next_cue_number != null ? `  → ${cueNum(pb.next_cue_number)}` : '')
    + (pb.crossfade != null ? `  x ${Math.round(pb.crossfade * 100)}%` : '');
  else if (seq != null) {
    // MA3 Load on an off sequence: the executor shows the loaded cue.
    const ld = snap?.state.loaded?.[String(seq)];
    info = ld != null ? `off  → ${ld} loaded` : 'off';
  }
  else if (e && e.assignment !== 'empty') info = masterInfo(e, snap, level);
  return { slot, exec: e, name: e ? execName(show, e) : '', info, level, running: !!pb && !pb.releasing, sequence: seq, isSequence: seq != null, playback: pb };
}

/** Button executors `first` … `first + count - 1` of a page. */
export function buttonExecutors(show: Show, snap: Snapshot | null, page: number, first: number, count: number): ExecView[] {
  return Array.from({ length: Math.max(0, count) }, (_, i) => execView(show, snap, page, first + i));
}

/** Lower line of a master's strip: what it is and its current value. */
export function masterInfo(e: Executor, snap: Snapshot | null, level: number): string {
  const sm = speedMasterOf(e.assignment);
  if (sm != null) return `speed ${speedMasterText(snap, sm)}`;
  if (e.assignment === 'rate_master') return `rate x${(level * 2).toFixed(2)}`;
  return 'master';
}

/** One key per executor (MA3); Toggle by default, like the engine. */
export const DEFAULT_KEYS: KeyFunction[] = ['toggle'];
export const KEY_FUNCTIONS: { id: KeyFunction; label: string; help: string }[] = [
  { id: 'go', label: 'Go+', help: 'next cue; starts the sequence if off' },
  { id: 'go_back', label: 'Go-', help: 'previous cue' },
  { id: 'flash', label: 'Flash', help: 'full while held, whatever the fader' },
  { id: 'temp', label: 'Temp', help: 'on while held, at the fader level' },
  { id: 'toggle', label: 'Toggle', help: 'off if running, else Go' },
  { id: 'swap', label: 'Swap', help: 'flash, and everything else to 0 while held' },
  { id: 'top', label: 'Top', help: 'back to the first cue' },
  { id: 'pause', label: 'Pause', help: 'freeze fades and triggers' },
  { id: 'off', label: 'Off', help: 'fade out over the off fade' },
  // MA3 has both: Select (the executor, so its sequence is the selected
  // one) and SelectFixtures. 'select' stays the fixtures one for old shows.
  { id: 'select_executor', label: 'Select', help: 'select this executor (a sequence becomes the selected sequence)' },
  { id: 'select', label: 'SelFix', help: 'select the fixtures the sequence uses (MA3 SelectFixtures)' },
  { id: 'solo', label: 'Solo', help: 'Go here, Off on every other sequence' },
  { id: 'learn', label: 'Learn', help: 'tap tempo on a speed master; Go on a sequence' },
  { id: 'half_speed', label: 'Half', help: 'half speed (MA3 HalfSpeed)' },
  { id: 'double_speed', label: 'Double', help: 'double speed (MA3 DoubleSpeed)' },
  { id: 'link', label: 'Link', help: 'speed master follows the Ableton Link tempo, or back to manual (Pult)' },
  { id: 'speed1', label: 'Speed1', help: 'back to 60 BPM, fader in the middle (MA3 Speed1)' },
  { id: 'speed_x1', label: 'Fader 50 %', help: 'fader back to the middle (x1), keeps the tapped or Link BPM (Pult)' },
  { id: 'rate1', label: 'Rate1', help: 'rate back to 1:1 (MA3 Rate1)' },
  { id: 'black', label: 'Black', help: 'master at 0 while held' },
  { id: 'load', label: 'Load', help: 'pick a cue from a list; the next Go / Flash / Temp starts there (MA3 Load)' },
  { id: 'goto', label: 'Goto', help: 'pick a cue from a list and play it at once (MA3 Goto)' },
  { id: 'empty', label: '', help: 'does nothing' },
];
/** Keys for a new assignment: the old keys where they still fit, else the
 *  first useful one (Learn on a speed master, Flash on a grand/group master). */
export function keysFor(a: Assignment, old: KeyFunction[] | undefined, show?: Show | null, fader?: FaderFunction): KeyFunction[] {
  const ok = keyFunctionsFor(a, show, fader).map((f) => f.id);
  if (old?.length && old.every((k) => ok.includes(k))) return old;
  return [ok[0] ?? 'empty'];
}
/** Key functions that do something for what the executor holds (MA3 greys
 *  out the rest): sequences get the playback keys (Speed1 / Rate1 only
 *  with a Speed / Rate fader), speed masters Learn /
 *  Half / Double / Speed1, the rate master Half / Double / Rate1, grand and group masters
 *  Flash / Black. Select works on everything. */
export function keyFunctionsFor(a: Assignment | null | undefined, _show?: Show | null, fader?: FaderFunction): typeof KEY_FUNCTIONS {
  const pick = (ids: KeyFunction[]) => ids.map((id) => KEY_FUNCTIONS.find((f) => f.id === id)!);
  if (!a || a === 'empty') return pick(['empty']);
  if (typeof a === 'object' && 'sequence' in a) {
    // Speed1 / Rate1 reset the sequence's own Speed / Rate fader (MA3
    // leaves a speed master it follows alone), so only with that fader.
    const speed = fader === 'speed';
    const rate = fader === 'rate';
    return KEY_FUNCTIONS.filter((f) => f.id !== 'half_speed' && f.id !== 'double_speed' && f.id !== 'black'
      && (f.id !== 'speed1' || speed) && (f.id !== 'rate1' || rate));
  }
  if (typeof a === 'object' && 'speed_master' in a) return pick(['learn', 'half_speed', 'double_speed', 'speed1', 'speed_x1', 'link', 'select_executor', 'empty']);
  if (a === 'rate_master') return pick(['half_speed', 'double_speed', 'rate1', 'select_executor', 'empty']);
  return pick(['flash', 'black', 'select_executor', 'empty']);
}
export const keyLabel = (k: KeyFunction) => KEY_FUNCTIONS.find((x) => x.id === k)?.label ?? k;
export const execKeys = (e: Executor | null) => (e?.keys?.length ? e.keys : DEFAULT_KEYS);

/** One page as the Pages pool shows it. */
export interface PageInfo {
  number: number;
  name: string;
  /** Executors stored on this page (fixed ones from other pages not counted). */
  executors: number;
  /** Sequences on this page that are running. */
  running: number;
  /** Names of the running sequences, for the large tiles. */
  runningNames: string[];
}

/**
 * Pages for the Pages pool: every page with a name or executors, the
 * current page, and empty slots after them up to `min` tiles.
 */
export function pageList(show: Show | null, snap: Snapshot | null, min = 0): PageInfo[] {
  const current = snap?.state.page ?? 1;
  const nums = new Set<number>([current]);
  for (const p of show?.pages ?? []) nums.add(p.number);
  for (const e of show?.executors ?? []) nums.add(e.page);
  const top = Math.max(...nums);
  for (let n = 1; n <= Math.max(top, min); n++) nums.add(n);
  const running = new Set(snap?.playbacks.filter((p) => !p.releasing).map((p) => p.sequence) ?? []);
  return [...nums].sort((a, b) => a - b).map((number) => {
    const execs = (show?.executors ?? []).filter((e) => e.page === number);
    const seqs = [...new Set(execs.map(seqOf).filter((s): s is number => s != null && running.has(s)))];
    return {
      number, name: pageName(show, number), executors: execs.length, running: seqs.length,
      runningNames: seqs.map((s) => show?.sequences.find((x) => x.id === s)?.name || `Sequence ${s}`),
    };
  });
}

function seqOf(e: Executor): number | null {
  return typeof e.assignment === 'object' && 'sequence' in e.assignment ? e.assignment.sequence : null;
}

/** A running sequence with the executor it is reached by. */
export interface RunningRow {
  sequence: number;
  name: string;
  /** "2.1": the executor on the current page if there is one, else the first. */
  exec: string | null;
  page: number | null;
  /** On the current page (or fixed, so reachable from it). */
  here: boolean;
  playback: PlaybackView;
  level: number;
}

/** Every running sequence, sorted by executor page and slot. */
export function runningRows(show: Show | null, snap: Snapshot | null): RunningRow[] {
  if (!snap) return [];
  const current = snap.state.page;
  return snap.playbacks.map((pb) => {
    const execs = (show?.executors ?? []).filter((e) => seqOf(e) === pb.sequence);
    const e = execs.find((x) => x.page === current || x.fixed) ?? execs[0] ?? null;
    const level = e ? snap.state.faders[String(e.id)] ?? 1 : 1;
    return {
      sequence: pb.sequence, name: show?.sequences.find((s) => s.id === pb.sequence)?.name || `Sequence ${pb.sequence}`,
      exec: e ? `${e.page}.${e.slot}` : null, page: e?.page ?? null, here: !!e && (e.page === current || !!e.fixed),
      playback: pb, level,
    };
  }).sort((a, b) => (a.page ?? 1e9) - (b.page ?? 1e9) || (a.exec ?? '').localeCompare(b.exec ?? '', undefined, { numeric: true }));
}

/** Exclusive group (1-16) of the sequence on an executor, or null. */
export function exclusiveGroup(show: Show | null | undefined, e: Executor | null | undefined): number | null {
  const a = e?.assignment;
  if (!a || typeof a !== 'object' || !('sequence' in a)) return null;
  return show?.sequences.find((s) => s.id === a.sequence)?.exclusive_group ?? null;
}
