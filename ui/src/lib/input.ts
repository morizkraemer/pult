// Labels and small pure helpers for controller input (Input mapping view,
// gamepad forwarding). The logic itself is in the engine (pult-core input.rs).

import type { Binding, InputControl, InputMode, InputTarget, Show } from './types';
import { execKeys, keyLabel } from './executors';

export function controlLabel(c: InputControl): string {
  switch (c.type) {
    case 'cc': return `CC ${c.number} · ch ${c.channel}`;
    case 'note': return `Note ${c.number} · ch ${c.channel}`;
    case 'pitch_bend': return `Pitch bend · ch ${c.channel}`;
    case 'dmx': return `DMX ${c.universe}.${c.channel}`;
    case 'button': return `Button ${c.index}`;
    case 'axis': return `Axis ${c.index}`;
  }
}

export function targetLabel(t: InputTarget, show?: Show | null, page = 1): string {
  const at = (p?: number) => (p ? ` · page ${p}` : '');
  switch (t.kind) {
    case 'executor_fader': return `Executor ${t.slot} · Fader${at(t.page)}`;
    case 'executor_key': {
      const e = show?.executors.find((x) => x.page === (t.page ?? page) && x.slot === t.slot) ?? null;
      const f = execKeys(e)[t.key];
      return `Executor ${t.slot} · Key ${t.key + 1}${e && f ? ` (${keyLabel(f)})` : ''}${at(t.page)}`;
    }
    case 'executor_knob': return `Executor ${t.slot} · Knob ${t.func === 'rate' ? 'Rate' : 'Speed'}${at(t.page)}`;
    case 'encoder': return t.index === 0 ? 'Select encoder' : t.index === 9 ? 'List cursor' : `Encoder ${t.index}`;
    case 'key': return `Key · ${t.key}`;
    case 'grand_master': return 'Grand master';
    case 'page_next': return 'Page +';
    case 'page_prev': return 'Page −';
    case 'page': return `Page ${t.page}`;
    case 'blackout': return 'Blackout';
    case 'ring_pad': return `Ring pad ${t.index + 1}`;
    case 'ring_fader': return `Ring fader ${t.index + 1}`;
    case 'ring_move': return `Ring ${moveLabel(t.cols ?? 0, t.rows ?? 0)}`;
    case 'pads_mode': return 'Pads mode (ring)';
    case 'encoders_mode': return 'Encoders mode';
    case 'nothing': return 'Nothing';
  }
}

/** "▼ 4 rows", "◀ 1 column" … */
export function moveLabel(cols: number, rows: number): string {
  const part = (n: number, a: string, b: string, w: string) => (n ? `${n < 0 ? a : b} ${Math.abs(n)} ${w}${Math.abs(n) === 1 ? '' : 's'}` : '');
  return [part(rows, '▲', '▼', 'row'), part(cols, '◀', '▶', 'column')].filter(Boolean).join(' ') || 'stays';
}

export const MODES: { id: InputMode; label: string; for: ('fader' | 'key' | 'encoder')[] }[] = [
  { id: 'auto', label: 'Auto', for: ['fader', 'key', 'encoder'] },
  { id: 'toggle', label: 'Toggle', for: ['key'] },
  { id: 'relative_twos', label: 'Relative (127 = −1)', for: ['encoder'] },
  { id: 'relative_signed', label: 'Relative (65 = −1)', for: ['encoder'] },
  { id: 'relative_offset', label: 'Relative (63 = −1)', for: ['encoder'] },
  { id: 'rate', label: 'Stick speed', for: ['encoder'] },
];

export function targetClass(t: InputTarget): 'fader' | 'key' | 'encoder' {
  if (t.kind === 'executor_fader' || t.kind === 'executor_knob' || t.kind === 'grand_master' || t.kind === 'ring_fader') return 'fader';
  if (t.kind === 'encoder') return 'encoder';
  return 'key';
}

export function behaviourLabel(b: Binding, feedback: boolean): string {
  const cls = targetClass(b.target);
  const mode = b.mode ?? 'auto';
  if (cls === 'fader') return feedback ? 'Absolute, motor' : 'Absolute, pick-up';
  if (cls === 'encoder') {
    if (mode === 'auto') return 'Absolute to relative';
    return MODES.find((m) => m.id === mode)?.label ?? mode;
  }
  if (mode === 'toggle') return 'Toggle';
  const t = b.target;
  if (t.kind === 'pads_mode' || t.kind === 'encoders_mode') return 'Tap latches, hold is momentary';
  const held = t.kind === 'blackout' || t.kind === 'executor_key' || t.kind === 'ring_pad';
  return held ? 'Press and release' : 'Press';
}

export function feedbackLabel(b: Binding, feedback: boolean): string {
  if (!feedback) return 'none';
  switch (b.target.kind) {
    case 'executor_fader': case 'grand_master': case 'ring_fader': return 'Fader follows';
    case 'executor_key': return 'LED = running';
    case 'blackout': return 'LED = on';
    case 'ring_pad': return 'LED = running';
    case 'pads_mode': return 'LED = pads mode on';
    case 'encoders_mode': return 'LED = encoders mode on';
    case 'key': return b.mode === 'toggle' ? 'LED = on' : 'none';
    default: return 'none';
  }
}

export const sameControl = (a: InputControl, b: InputControl) => JSON.stringify(a) === JSON.stringify(b);

/**
 * Gamepad: what changed since the last poll, as engine input values.
 * Axes have a dead zone and are rounded so a resting stick sends nothing.
 */
export function gamepadChanges(
  buttons: readonly number[], axes: readonly number[], last: { buttons: number[]; axes: number[] } | undefined,
): { control: InputControl; value: number }[] {
  const out: { control: InputControl; value: number }[] = [];
  buttons.forEach((v, i) => {
    const b = v >= 0.5 ? 1 : 0;
    if (last?.buttons[i] !== b) out.push({ control: { type: 'button', index: i }, value: b });
  });
  axes.forEach((v, i) => {
    const a = axisValue(v);
    if (last?.axes[i] !== a) out.push({ control: { type: 'axis', index: i }, value: a });
  });
  return out;
}

export function axisValue(v: number): number {
  if (Math.abs(v) < 0.12) return 0;
  return Math.round(v * 50) / 50;
}
