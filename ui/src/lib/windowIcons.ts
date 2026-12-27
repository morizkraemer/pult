// Pictures for the Add window dialog: an icon per window type (24 x 24) and a
// small drawing of the window itself (64 x 36).
import {
  mdiTableLarge, mdiFormatListNumbered, mdiTableArrowRight, mdiFloorPlan, mdiCubeOutline, mdiClockOutline, mdiPalette, mdiTuneVariant,
  mdiDotsGrid, mdiMatrix, mdiSineWave, mdiVectorCurve, mdiTuneVertical, mdiSpeedometer, mdiPlayCircleOutline, mdiCogOutline, mdiAlbum,
  mdiKnob, mdiDialpad, mdiConsoleLine, mdiHelpCircleOutline, mdiGroup, mdiScriptTextOutline, mdiBookOpenPageVariant, mdiPlaylistPlay,
  mdiViewDashboard, mdiBrush, mdiSync, mdiAsterisk, mdiViewQuilt, mdiSquareWave,
} from '@mdi/js';
import { SYMBOLS } from './symbols';
import type { PickEntry } from '../windows/registry';

const M: Record<string, string> = {
  'fixture-sheet': mdiTableLarge, 'sequence-sheet': mdiFormatListNumbered, 'track-sheet': mdiTableArrowRight, layout: mdiFloorPlan,
  'stage-3d': mdiCubeOutline, clock: mdiClockOutline, 'color-picker': mdiPalette, features: mdiTuneVariant, 'selection-grid': mdiDotsGrid,
  matricks: mdiMatrix, 'phaser-editor': mdiSineWave, 'shape-editor': mdiVectorCurve, playbacks: mdiTuneVertical, masters: mdiSpeedometer,
  'running-playbacks': mdiPlayCircleOutline, 'executor-config': mdiCogOutline, decks: mdiAlbum, 'encoder-bar': mdiKnob,
  'command-keys': mdiDialpad, history: mdiConsoleLine, help: mdiHelpCircleOutline, groups: mdiGroup, layouts: mdiViewQuilt,
  macros: mdiScriptTextOutline, 'matricks-pool': mdiMatrix, pages: mdiBookOpenPageVariant, sequences: mdiPlaylistPlay, views: mdiViewDashboard,
  appearances: mdiBrush, shapes: mdiVectorCurve, 'phaser-forms': mdiSquareWave,
};
const PRESET: Record<string, string> = { dimmer: 'dimmer', position: 'pantilt', gobo: 'gobo', color: 'colorwheel', beam: 'iris', focus: 'focus' };

export function windowIcon(e: PickEntry): string {
  const k = e.settings?.pool as string | undefined;
  if (e.type === 'presets') {
    const s = k && PRESET[k] ? SYMBOLS.find((x) => x.key === PRESET[k]) : undefined;
    if (s) return s.svg;
    return `<path d="${k === 'dynamic' ? mdiSync : k === 'all' ? mdiAsterisk : mdiKnob}"/>`;
  }
  return `<path d="${M[e.type] ?? mdiViewDashboard}"/>`;
}

// ---- small drawings
const R = (x: number, y: number, w: number, h: number, f = '#5a5a5a', r = 0.8) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${f}"/>`;
const P = (d: string, c = '#b9b9b9', w = 1.5) => `<path d="${d}" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"/>`;
const O = (x: number, y: number, r: number, f = '#b9b9b9') => `<circle cx="${x}" cy="${y}" r="${r}" fill="${f}"/>`;
const n = (k: number) => Array.from({ length: k }, (_, i) => i);
const Y = '#e3c04d', G = '#7fb383', X = '#8a8a8a', D = '#3d3d3d', RED = '#e58b7f';
const table = (cols: number[], paint: (r: number, c: number) => string) =>
  R(4, 3, 56, 4, '#4a4a4a') + n(5).map((r) => cols.map((x, c) => R(x, 9.5 + r * 5, (cols[c + 1] ?? 61) - x - 1.5, 3.4, paint(r, c))).join('')).join('');
const fader = (x: number, v: number, c = X) => R(x, 4, 7, 19, D) + R(x, 4 + 19 * (1 - v), 7, 19 * v, c) + R(x, 25.5, 7, 6.5, '#5a5a5a');

const DRAW: Record<string, string> = {
  'fixture-sheet': table([4, 12, 28, 39, 50], (r, c) => (c === 0 ? X : c === 1 ? '#a8a8a8' : c === 2 && r < 2 ? RED : r === 1 ? '#7a7a7a' : D)),
  'sequence-sheet': table([4, 12, 40, 50], (r, c) => (r === 1 ? G : c === 1 ? '#a8a8a8' : c === 0 ? X : D)),
  'track-sheet': table([4, 16, 25, 34, 43, 52], (r, c) => (c === 0 ? '#a8a8a8' : (r + c) % 3 === 0 ? '#6fa8c9' : c > r ? '#34505f' : D)),
  layout: [[14, 9], [26, 6], [38, 6], [50, 9]].map(([x, y]) => O(x, y, 3.2, Y)).join('') + n(5).map((i) => R(10 + i * 9.5, 18, 6.5, 6.5, i % 2 ? '#6fa8c9' : '#a8a8a8')).join('') + R(18, 29, 28, 3.5, '#5a5a5a'),
  'stage-3d': `<path d="M4 33 16 21h32l12 12z" fill="#3a3a3a"/>` + R(10, 4, 44, 2.4, X) + `<path d="M18 7 10 30h14zM46 7 40 30h14z" fill="${Y}" opacity=".45"/><path d="M32 7 27 28h10z" fill="#6fa8c9" opacity=".6"/>` + [18, 32, 46].map((x) => O(x, 7.5, 2.4)).join(''),
  clock: `<text x="32" y="24.5" text-anchor="middle" font-size="18" font-weight="600" fill="#d6d6d6" font-family="ui-monospace,monospace">21:47</text>`,
  'color-picker': '<defs><linearGradient id="wph"><stop offset="0" stop-color="#e04b4b"/><stop offset=".2" stop-color="#e0d04b"/><stop offset=".4" stop-color="#4bd060"/><stop offset=".6" stop-color="#4bc8e0"/><stop offset=".8" stop-color="#5a5ae0"/><stop offset="1" stop-color="#e04bc0"/></linearGradient><linearGradient id="wpv" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#fff"/></linearGradient></defs><rect x="4" y="4" width="44" height="28" fill="url(#wph)"/><rect x="4" y="4" width="44" height="28" fill="url(#wpv)"/>' + '<circle cx="35" cy="13" r="3" fill="none" stroke="#111" stroke-width="1.4"/>' + R(51, 4, 9, 28, '#5a9ae0'),
  features: n(8).map((i) => { const x = 4 + (i % 4) * 14.5, y = 4 + Math.floor(i / 4) * 14.5; return R(x, y, 12.5, 12.5, i === 1 ? '#3b3317' : D) + (i % 3 === 0 ? O(x + 6.2, y + 6.2, 3.4) : i % 3 === 1 ? P(`M${x + 3} ${y + 9.5}l3.2-6.5 3.2 6.5z`, i === 1 ? Y : '#b9b9b9') : P(`M${x + 3.5} ${y + 3.5}l5.5 5.5m0-5.5-5.5 5.5`)); }).join(''),
  'selection-grid': n(32).map((i) => { const c = i % 8, r = Math.floor(i / 8); const on = r === 1 || r === 2; return R(4.5 + c * 7, 4.5 + r * 7, 5.6, 5.6, on && c > 0 && c < 7 ? Y : D); }).join(''),
  matricks: ['X', 'Y', 'Z'].map((t, i) => `<text x="5" y="${11.4 + i * 10.5}" font-size="8" font-weight="700" fill="#b9b9b9">${t}</text>` + R(14, 4.5 + i * 10.5, 13, 8, i ? D : '#6a5a2c') + R(29, 4.5 + i * 10.5, 13, 8, i === 1 ? '#6a5a2c' : D) + R(44, 4.5 + i * 10.5, 16, 8, D)).join(''),
  'phaser-editor': R(4, 4, 56, 28, '#262626') + P('M4 18h56', '#4a4a4a', 1) + P('M4 18C10 2 16 2 18 10S26 34 32 18 42 2 46 10 54 34 60 18', '#b08ae0', 2) + [[14, 6.4], [28, 26.6], [42, 6.4], [56, 26.6]].map(([x, y]) => O(x, y, 2.2, '#e6e6e6')).join(''),
  'shape-editor': R(14, 3, 36, 30, '#262626') + P('M18 29C18 12 46 24 46 7', '#b08ae0', 2) + P('M18 29V15M46 7v14', '#6a6a6a', 1) + O(18, 29, 2.4, '#e6e6e6') + O(46, 7, 2.4, '#e6e6e6') + O(18, 15, 1.8, X) + O(46, 21, 1.8, X),
  playbacks: [0.8, 0.45, 1, 0.3, 0.65].map((v, i) => fader(6 + i * 11.2, v, i === 0 || i === 2 ? G : X)).join(''),
  masters: ['60', '128', '90'].map((t, i) => R(4 + i * 19, 4, 17, 28, D) + `<text x="${12.5 + i * 19}" y="15" text-anchor="middle" font-size="8" font-weight="600" fill="#d6d6d6">${t}</text>` + R(7 + i * 19, 24, 11, 3, '#5a5a5a') + R(7 + i * 19, 24, [5, 10, 7][i], 3, '#6fa8c9')).join(''),
  'running-playbacks': n(3).map((i) => R(4, 4 + i * 10, 56, 8, '#2b3a2d') + `<path d="M7 ${5.6 + i * 10}l5 2.4-5 2.4z" fill="${G}"/>` + R(15, 6.4 + i * 10, [22, 16, 26][i], 3.2, '#a8a8a8') + R(47, 6.4 + i * 10, 10, 3.2, G)).join(''),
  'executor-config': fader(6, 0.7, G) + n(3).map((i) => R(18, 4 + i * 10, 14, 8, D) + R(34, 4 + i * 10, 26, 8, i ? D : '#3b3317') + R(37, 6.6 + i * 10, 16, 2.8, i ? '#8a8a8a' : Y)).join(''),
  decks: [16, 48].map((x) => O(x, 14, 10.5, '#4a4a4a') + O(x, 14, 3.4, '#b9b9b9') + P(`M${x} 14l6-7`, '#e6e6e6', 1.4)).join('') + n(28).map((i) => { const h = 1.5 + 5 * Math.abs(Math.sin(i * 1.7) * Math.cos(i * 0.4)); return R(4 + i * 2, 30.5 - h / 2, 1.2, h, '#6fa8c9', 0); }).join(''),
  'encoder-bar': n(4).map((i) => R(4 + i * 14.5, 6, 12.5, 24, D) + O(10.2 + i * 14.5, 20, 4.6, X) + P(`M${10.2 + i * 14.5} 20l${[-2.4, 2.4, 0, 3][i]} ${[-2.4, -2.4, -3.4, 1][i]}`, '#111', 1.4) + R(6.5 + i * 14.5, 9, 7.5, 2.6, '#b9b9b9')).join(''),
  'command-keys': n(18).map((i) => R(4.5 + (i % 6) * 9.3, 4 + Math.floor(i / 6) * 9.8, 7.8, 8.2, i === 17 ? '#6fa8c9' : i % 6 > 2 ? '#7a7a7a' : '#4a4a4a')).join(''),
  history: n(4).map((i) => P(`M5 ${5 + i * 8}l2.6 2.2-2.6 2.2`, i === 3 ? Y : X, 1.4) + R(11, 5.6 + i * 8, [30, 42, 22, 34][i], 3.2, i === 3 ? '#d6d6d6' : '#6a6a6a')).join(''),
  help: R(4, 4, 15, 28, D) + n(4).map((i) => R(6.5, 7 + i * 6, 10, 2.4, i ? '#6a6a6a' : Y)).join('') + R(23, 5, 24, 4, '#d6d6d6') + n(4).map((i) => R(23, 13 + i * 5, [36, 33, 36, 20][i], 2.4, '#6a6a6a')).join(''),
};
/** A pool: its coloured title cell, then objects. */
function poolDraw(color: string, icon: string) {
  const stored = [1, 2, 3, 4, 5, 6];
  return n(8).map((i) => R(4 + (i % 4) * 14.2, 4 + Math.floor(i / 4) * 14.4, 13.2, 13.4, i === 0 ? color : stored.includes(i) ? '#4a4a4a' : '#262626', 0)
    + (stored.includes(i) ? `<svg x="${6.6 + (i % 4) * 14.2}" y="${6.7 + Math.floor(i / 4) * 14.4}" width="8" height="8" viewBox="0 0 24 24" fill="currentColor" color="#c4c4c4">${icon}</svg>` : '')).join('');
}
export const windowDrawing = (e: PickEntry, color?: string) => DRAW[e.type] ?? poolDraw(color ?? '#4a5568', windowIcon(e));
