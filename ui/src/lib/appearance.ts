// MA3 Appearances (pult-core appearance.rs): a pool of looks that pool
// objects, cues, pages, macros, views and layouts can take. The engine keeps
// the pool and the engine objects' references; macros, views and layouts
// keep theirs in the show's ui map. Pure helpers, tested.

import type { Executor, Show } from './types';

export type ImageMode = 'stretch' | 'bar' | 'crop' | 'tile' | 'center';
export type Mirror = 'none' | 'horizontal' | 'vertical' | 'both';
export interface Appearance {
  id: number; name: string;
  /** Background "#rrggbbaa"; missing = transparent. */
  color?: string | null;
  /** "symbol:<key>". */
  image?: string | null;
  /** Image tint "#rrggbbaa"; missing = white. */
  image_color?: string | null;
  image_mode?: ImageMode;
  rotation?: number;
  mirror?: Mirror;
}

export const IMAGE_MODES: { mode: ImageMode; label: string }[] = [
  { mode: 'stretch', label: 'Stretch' }, { mode: 'bar', label: 'Bar' }, { mode: 'crop', label: 'Crop' },
  { mode: 'tile', label: 'Tile' }, { mode: 'center', label: 'Center' },
];

/** What can take an appearance. Engine kinds go through set_appearance, ui kinds through set_ui. */
export type LookKind = 'group' | 'preset' | 'sequence' | 'cue' | 'matricks' | 'page' | 'macro' | 'view' | 'layout';
export const UI_LOOK_KEYS = { macro: 'macros', view: 'views', layout: 'layouts' } as const;
export type UiLookKind = keyof typeof UI_LOOK_KEYS;
export const isUiLook = (k: LookKind): k is UiLookKind => k in UI_LOOK_KEYS;

export const appearances = (show: Show | null | undefined): Appearance[] => show?.appearances ?? [];
export const findLook = (show: Show | null | undefined, id: number | null | undefined): Appearance | undefined =>
  id == null ? undefined : show?.appearances?.find((a) => a.id === id);

/** The first free number in the pool. */
export const firstFreeLook = (list: Appearance[], from = 1) => { let n = from; while (list.some((a) => a.id === n)) n++; return n; };

/** "#rrggbbaa" or "#rrggbb" → CSS rgba(); null when unset or fully transparent. */
export function cssColor(c: string | null | undefined): string | null {
  const m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(c ?? '');
  if (!m) return null;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(m[1].slice(i, i + 2), 16));
  const a = m[2] ? parseInt(m[2], 16) / 255 : 1;
  return a === 0 ? null : `rgba(${r},${g},${b},${+a.toFixed(3)})`;
}
/** Splits "#rrggbbaa" into "#rrggbb" and alpha 0..1. */
export function splitColor(c: string | null | undefined, alpha = 1): { hex: string; a: number } {
  const m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(c ?? '');
  return m ? { hex: `#${m[1].toLowerCase()}`, a: m[2] ? parseInt(m[2], 16) / 255 : 1 } : { hex: '#ffffff', a: alpha };
}
export function joinColor(hex: string, a: number): string {
  const aa = Math.round(Math.max(0, Math.min(1, a)) * 255).toString(16).padStart(2, '0');
  return `${hex.slice(0, 7).toLowerCase()}${aa}`;
}

/** How light a colour looks (0..1), so text over it can turn dark. */
export function lightness(c: string | null | undefined): number {
  const m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(c ?? '');
  if (!m) return 0;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(m[1].slice(i, i + 2), 16) / 255);
  const a = m[2] ? parseInt(m[2], 16) / 255 : 1;
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) * a + 0.21 * (1 - a);
}

import { SYMBOLS } from './symbols';
export { SYMBOLS, SYMBOL_GROUPS, type SymbolGroup } from './symbols';

/** The symbol behind an appearance image ("symbol:star"). */
export function symbolOf(image: string | null | undefined) {
  const key = image?.startsWith('symbol:') ? image.slice(7) : null;
  return key ? SYMBOLS.find((s) => s.key === key) : undefined;
}
export const symbolUrl = (svg: string) =>
  `url("data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">${svg}</svg>`)}")`;

/** Mask size and repeat of an image mode (MA3 ImageMode). `center` = original size. */
export function modeCss(m: ImageMode | undefined): string {
  switch (m ?? 'bar') {
    case 'stretch': return 'mask-size:100% 100%;mask-repeat:no-repeat;mask-position:center';
    case 'crop': return 'mask-size:cover;mask-repeat:no-repeat;mask-position:center';
    case 'tile': return 'mask-size:18px 18px;mask-repeat:repeat;mask-position:0 0';
    case 'center': return 'mask-size:22px 22px;mask-repeat:no-repeat;mask-position:center';
    default: return 'mask-size:contain;mask-repeat:no-repeat;mask-position:center';
  }
}
export function transformCss(a: Pick<Appearance, 'rotation' | 'mirror'>): string {
  const t: string[] = [];
  if (a.rotation) t.push(`rotate(${a.rotation}deg)`);
  if (a.mirror === 'horizontal' || a.mirror === 'both') t.push('scaleX(-1)');
  if (a.mirror === 'vertical' || a.mirror === 'both') t.push('scaleY(-1)');
  return t.length ? `transform:${t.join(' ')}` : '';
}

/** Text over a look: dark on a light background. */
export const darkText = (a: Appearance | undefined) => !!a && lightness(a.color) > 0.62;

/** Command words of an object that can take an appearance ("Group 3", "Cue 2 Sequence 5"). */
export function lookWords(kind: LookKind, id: number | string): string {
  if (kind === 'cue') { const [s, c] = String(id).split(':'); return `Sequence ${s} Cue ${c}`; }
  return `${kind[0].toUpperCase()}${kind.slice(1)} ${id}`;
}

/** Sets `appearance` on the ui-map objects `ids` (macros, views, layouts). */
export function withLook<T extends { id: number; appearance?: number | null }>(list: T[], ids: number[], look: number | null): T[] {
  return list.map((x) => {
    if (!ids.includes(x.id)) return x;
    const { appearance: _, ...rest } = x;
    return (look == null ? rest : { ...rest, appearance: look }) as T;
  });
}

/** An executor shows its sequence's appearance (MA3). */
export function execLook(show: Show | null | undefined, e: Executor | null | undefined): Appearance | undefined {
  const a = e?.assignment;
  const sid = a && typeof a === 'object' && 'sequence' in a ? a.sequence : null;
  return sid == null ? undefined : findLook(show, show?.sequences.find((s) => s.id === sid)?.appearance);
}

/**
 * Where a symbol goes in a box (SVG, Layout view): one transform per copy
 * (several for Tile). Symbols are drawn on a 24 x 24 grid.
 */
export function svgPlace(a: Pick<Appearance, 'image_mode' | 'rotation' | 'mirror'>, x: number, y: number, w: number, h: number): string[] {
  const mx = a.mirror === 'horizontal' || a.mirror === 'both' ? -1 : 1;
  const my = a.mirror === 'vertical' || a.mirror === 'both' ? -1 : 1;
  const one = (cx: number, cy: number, sx: number, sy: number) =>
    `translate(${cx} ${cy}) scale(${sx / 24} ${sy / 24}) rotate(${a.rotation ?? 0}) scale(${mx} ${my}) translate(-12 -12)`;
  const cx = x + w / 2, cy = y + h / 2, m = Math.min(w, h), M = Math.max(w, h);
  switch (a.image_mode ?? 'bar') {
    case 'stretch': return [one(cx, cy, w, h)];
    case 'crop': return [one(cx, cy, M, M)];
    case 'center': return [one(cx, cy, m * 0.5, m * 0.5)];
    case 'tile': {
      const t = m / 3, out: string[] = [];
      for (let j = 0; j * t < h && out.length < 80; j++) for (let i = 0; i * t < w && out.length < 80; i++) out.push(one(x + (i + 0.5) * t, y + (j + 0.5) * t, t, t));
      return out;
    }
    default: return [one(cx, cy, m, m)];
  }
}
