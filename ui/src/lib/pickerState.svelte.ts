// What every Color picker (windows and the encoder bar pop-up) shares: the
// colour last picked, Q, Wheel Mix Mode, recent colours. Sends set_color at
// most once per frame while a finger drags.

import { engine } from './engine.svelte';
import type { Hsb } from './picker';
import type { Rgb } from './color';

export type WheelMix = 'prefer_mix' | 'mix_only' | 'wheel_only';
export type PickerMode = 'hsb' | 'fader' | 'gels' | 'wheels';
export const PICKER_MODES: { id: PickerMode; name: string; hint: string }[] = [
  { id: 'hsb', name: 'HSB', hint: 'Colour field' }, { id: 'fader', name: 'Fader', hint: 'Per colour' }, { id: 'gels', name: 'Gels', hint: 'Filter book' }, { id: 'wheels', name: 'Wheels', hint: 'Slots' },
];
export const WHEEL_MIX: { id: WheelMix; name: string }[] = [
  { id: 'prefer_mix', name: 'Prefer mix' }, { id: 'mix_only', name: 'Mix only' }, { id: 'wheel_only', name: 'Wheel only' },
];

class PickerState {
  /** The colour picked last (the big marker while you drag). */
  hsb = $state<Hsb>([0, 1, 1]);
  /** Align drag: where it started (fan from here to `hsb`). */
  from = $state<Hsb | null>(null);
  quality = $state(1);
  wheels = $state<WheelMix>('prefer_mix');
  recent = $state<{ key: string; name: string; rgb: Rgb }[]>([]);
  /** Mode of the encoder bar pop-up (windows keep theirs in their settings). */
  popupMode = $state<PickerMode>('hsb');
  /** Book shown in Gels: 'pult' | 'recent' | 'imported'. */
  book = $state('pult');
  private queued: Record<string, unknown> | null = null;
  private raf = 0;

  /** Sends the colour (or a fan from `from`) to the selection. */
  send(hsb: Hsb, from: Hsb | null = null, extra: Record<string, unknown> = {}) {
    this.hsb = hsb;
    this.from = from;
    const c = from
      ? { cmd: 'set_color', hsb: from, to: hsb, quality: this.quality, wheels: this.wheels, ...extra }
      : { cmd: 'set_color', hsb, quality: this.quality, wheels: this.wheels, ...extra };
    this.queued = c;
    if (this.raf) return;
    const flush = () => {
      this.raf = 0;
      if (this.queued) { engine.fire(this.queued as { cmd: string }); this.queued = null; }
    };
    this.raf = typeof requestAnimationFrame === 'undefined' ? (setTimeout(flush, 16) as unknown as number) : requestAnimationFrame(flush);
  }

  remember(key: string, name: string, rgb: Rgb) {
    this.recent = [{ key, name, rgb }, ...this.recent.filter((r) => r.key !== key || r.name !== name)].slice(0, 24);
  }
}

export const picker = new PickerState();
