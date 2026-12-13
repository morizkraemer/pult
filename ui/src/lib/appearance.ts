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

// --------------------------------------------------------------- symbols ----
// Pult's built-in symbols (MA3 has a Symbols pool). Drawn on a 24 x 24 grid in
// black: they are used as a CSS mask, so the appearance's image colour tints them.

const S = (body: string) => body;
export const SYMBOLS: { key: string; name: string; svg: string }[] = [
  { key: 'bulb', name: 'Bulb', svg: S('<path d="M12 2a7 7 0 0 0-4 12.7V17h8v-2.3A7 7 0 0 0 12 2z"/><rect x="8.5" y="18.5" width="7" height="1.8" rx=".9"/><rect x="9.5" y="21.2" width="5" height="1.6" rx=".8"/>') },
  { key: 'spot', name: 'Spot', svg: S('<path d="M7 3h10l-1.5 6h-7z"/><path d="M9.5 10h5L20 22H4z" opacity=".55"/>') },
  { key: 'wash', name: 'Wash', svg: S('<path d="M5 3h14l-2 5H7z"/><path d="M7 9h10l6 13H1z" opacity=".5"/>') },
  { key: 'movinghead', name: 'Moving head', svg: S('<path d="M5 20h14v2H5z"/><path d="M6 8h2v12H6zM16 8h2v12h-2z"/><circle cx="12" cy="11" r="5"/>') },
  { key: 'par', name: 'Par', svg: S('<path fill-rule="evenodd" d="M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18zm0 3.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11z"/><circle cx="12" cy="12" r="5.5" opacity=".45"/>') },
  { key: 'strobe', name: 'Strobe', svg: S('<path d="M13 1 4 14h6l-2 9 10-13h-6z"/>') },
  { key: 'laser', name: 'Laser', svg: S('<rect x="2" y="16" width="6" height="5" rx="1"/><path d="M7 17 22 3l.7.7L7.7 18zM7 18.5 22 10v1L7.5 19.4zM7.4 19.4 21.5 18v1z"/>') },
  { key: 'blinder', name: 'Blinder', svg: S('<path fill-rule="evenodd" d="M2 5h20v14H2zm5.5 4a3 3 0 1 0 0 6 3 3 0 0 0 0-6zm9 0a3 3 0 1 0 0 6 3 3 0 0 0 0-6z"/><circle cx="7.5" cy="12" r="3" opacity=".45"/><circle cx="16.5" cy="12" r="3" opacity=".45"/>') },
  { key: 'gobo', name: 'Gobo', svg: S('<path fill-rule="evenodd" d="M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20zm0 4a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm-5 5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm10 0a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm-5 5a2 2 0 1 0 0 4 2 2 0 0 0 0-4z"/>') },
  { key: 'haze', name: 'Haze', svg: S('<path d="M7 18a5 5 0 0 1-.6-10A6 6 0 0 1 18 9a4.5 4.5 0 0 1-.5 9z"/>') },
  { key: 'fire', name: 'Fire', svg: S('<path d="M12 2c1 4 6 6.5 6 12a6 6 0 0 1-12 0c0-3 1.5-4.5 3-6 0 2 1 3 2 3-1-3 0-6 1-9z"/>') },
  { key: 'drop', name: 'Drop', svg: S('<path d="M12 2s7 8 7 13a7 7 0 0 1-14 0c0-5 7-13 7-13z"/>') },
  { key: 'snow', name: 'Snow', svg: S('<g stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 2v20M3.3 7l17.4 10M3.3 17 20.7 7"/></g>') },
  { key: 'sun', name: 'Sun', svg: S('<circle cx="12" cy="12" r="5"/><g stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 1.5v3M12 19.5v3M1.5 12h3M19.5 12h3M4.6 4.6l2.1 2.1M17.3 17.3l2.1 2.1M4.6 19.4l2.1-2.1M17.3 6.7l2.1-2.1"/></g>') },
  { key: 'moon', name: 'Moon', svg: S('<path d="M15 2a10 10 0 1 0 7 15A8 8 0 0 1 15 2z"/>') },
  { key: 'star', name: 'Star', svg: S('<path d="m12 2 3 6.5 7 .8-5.2 4.8 1.4 7L12 17.6 5.8 21l1.4-7L2 9.3l7-.8z"/>') },
  { key: 'heart', name: 'Heart', svg: S('<path d="M12 21S2 14.5 2 8a5 5 0 0 1 10-1 5 5 0 0 1 10 1c0 6.5-10 13-10 13z"/>') },
  { key: 'note', name: 'Music', svg: S('<path d="M9 3v12.3A3.5 3.5 0 1 0 11 18V8l9-2v7.3A3.5 3.5 0 1 0 22 16V1z"/>') },
  { key: 'mic', name: 'Mic', svg: S('<rect x="8" y="2" width="8" height="13" rx="4"/><path d="M5 11h2a5 5 0 0 0 10 0h2a7 7 0 0 1-6 6.9V21h3v2H8v-2h3v-3.1A7 7 0 0 1 5 11z"/>') },
  { key: 'person', name: 'Person', svg: S('<circle cx="12" cy="6" r="4"/><path d="M4 22a8 8 0 0 1 16 0z"/>') },
  { key: 'people', name: 'People', svg: S('<circle cx="8" cy="7" r="3.5"/><circle cx="17" cy="8" r="3"/><path d="M1 21a7 7 0 0 1 14 0zM14.5 21a6.5 6.5 0 0 0-1.6-4.3A5.5 5.5 0 0 1 23 20v1z"/>') },
  { key: 'eye', name: 'Eye', svg: S('<path fill-rule="evenodd" d="M12 5c5.5 0 9.5 4.5 11 7-1.5 2.5-5.5 7-11 7S2.5 14.5 1 12c1.5-2.5 5.5-7 11-7zm0 3.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z"/>') },
  { key: 'clock', name: 'Clock', svg: S('<path fill-rule="evenodd" d="M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20zm-1 4v7l5 3 1-1.6-4-2.4V6z"/>') },
  { key: 'video', name: 'Video', svg: S('<rect x="1" y="6" width="15" height="12" rx="2"/><path d="m17 10 6-3.5v11L17 14z"/>') },
  { key: 'warning', name: 'Warning', svg: S('<path fill-rule="evenodd" d="M12 2 23 21H1zm-1 6v7h2V8zm0 9v2h2v-2z"/>') },
  { key: 'stop', name: 'Stop', svg: S('<path d="M7.8 2h8.4L22 7.8v8.4L16.2 22H7.8L2 16.2V7.8z"/>') },
  { key: 'play', name: 'Play', svg: S('<path d="M6 3v18l15-9z"/>') },
  { key: 'pause', name: 'Pause', svg: S('<rect x="5" y="3" width="5" height="18"/><rect x="14" y="3" width="5" height="18"/>') },
  { key: 'check', name: 'Check', svg: S('<path d="M9 16.2 4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4z" stroke="currentColor" stroke-width="1.5"/>') },
  { key: 'cross', name: 'Cross', svg: S('<path d="M5 3.6 12 10.6l7-7L20.4 5l-7 7 7 7-1.4 1.4-7-7-7 7L3.6 19l7-7-7-7z"/>') },
  { key: 'up', name: 'Up', svg: S('<path d="M12 3 3 13h6v8h6v-8h6z"/>') },
  { key: 'down', name: 'Down', svg: S('<path d="M12 21 3 11h6V3h6v8h6z"/>') },
  { key: 'left', name: 'Left', svg: S('<path d="M3 12 13 3v6h8v6h-8v6z"/>') },
  { key: 'right', name: 'Right', svg: S('<path d="M21 12 11 3v6H3v6h8v6z"/>') },
  { key: 'circle', name: 'Circle', svg: S('<circle cx="12" cy="12" r="10"/>') },
  { key: 'ring', name: 'Ring', svg: S('<path fill-rule="evenodd" d="M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20zm0 4a6 6 0 1 0 0 12 6 6 0 0 0 0-12z"/>') },
  { key: 'square', name: 'Square', svg: S('<rect x="3" y="3" width="18" height="18"/>') },
  { key: 'triangle', name: 'Triangle', svg: S('<path d="M12 2 23 21H1z"/>') },
  { key: 'diamond', name: 'Diamond', svg: S('<path d="m12 1 11 11-11 11L1 12z"/>') },
  { key: 'stripes', name: 'Stripes', svg: S('<path d="M0 0h3v24H0zM6 0h3v24H6zM12 0h3v24h-3zM18 0h3v24h-3z"/>') },
  { key: 'checker', name: 'Checker', svg: S('<path d="M0 0h6v6H0zM12 0h6v6h-6zM6 6h6v6H6zM18 6h6v6h-6zM0 12h6v6H0zM12 12h6v6h-6zM6 18h6v6H6zM18 18h6v6h-6z"/>') },
];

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
