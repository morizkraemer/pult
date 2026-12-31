// Labels and small pure helpers for controller input (Menu > Surfaces,
// gamepad forwarding). The logic itself is in the engine (pult-core input.rs).

import type { InputControl, InputMode } from './types';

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

export const MODES: { id: InputMode; label: string; for: ('fader' | 'key' | 'encoder')[] }[] = [
  { id: 'auto', label: 'Auto', for: ['fader', 'key', 'encoder'] },
  { id: 'toggle', label: 'Toggle', for: ['key'] },
  { id: 'relative_twos', label: 'Relative (127 = −1)', for: ['encoder'] },
  { id: 'relative_signed', label: 'Relative (65 = −1)', for: ['encoder'] },
  { id: 'relative_offset', label: 'Relative (63 = −1)', for: ['encoder'] },
  { id: 'rate', label: 'Stick speed', for: ['encoder'] },
];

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
