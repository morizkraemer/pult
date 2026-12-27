// Icons for the Add window dialog, 24 x 24. A new window type needs one here
// (windowIcons.test.ts checks it).
import {
  mdiTableLarge, mdiFormatListNumbered, mdiTableArrowRight, mdiFloorPlan, mdiCubeOutline, mdiClockOutline, mdiPalette, mdiTuneVariant,
  mdiDotsGrid, mdiMatrix, mdiSineWave, mdiVectorCurve, mdiTuneVertical, mdiSpeedometer, mdiPlayCircleOutline, mdiCogOutline, mdiAlbum,
  mdiKnob, mdiDialpad, mdiConsoleLine, mdiHelpCircleOutline, mdiGroup, mdiScriptTextOutline, mdiBookOpenPageVariant, mdiPlaylistPlay,
  mdiViewDashboard, mdiBrush, mdiSync, mdiAsterisk, mdiViewQuilt, mdiSquareWave,
} from '@mdi/js';
import { SYMBOLS } from './symbols';
import type { WindowType } from './layout';
import type { PickEntry } from '../windows/registry';

const ICON: Partial<Record<WindowType, string>> = {
  'fixture-sheet': mdiTableLarge, 'sequence-sheet': mdiFormatListNumbered, 'track-sheet': mdiTableArrowRight, layout: mdiFloorPlan,
  'stage-3d': mdiCubeOutline, clock: mdiClockOutline, 'color-picker': mdiPalette, features: mdiTuneVariant, 'selection-grid': mdiDotsGrid,
  matricks: mdiMatrix, 'phaser-editor': mdiSineWave, 'shape-editor': mdiVectorCurve, playbacks: mdiTuneVertical, masters: mdiSpeedometer,
  'running-playbacks': mdiPlayCircleOutline, 'executor-config': mdiCogOutline, decks: mdiAlbum, 'encoder-bar': mdiKnob,
  'command-keys': mdiDialpad, history: mdiConsoleLine, help: mdiHelpCircleOutline, groups: mdiGroup, layouts: mdiViewQuilt,
  macros: mdiScriptTextOutline, 'matricks-pool': mdiMatrix, pages: mdiBookOpenPageVariant, sequences: mdiPlaylistPlay, views: mdiViewDashboard,
  appearances: mdiBrush, shapes: mdiVectorCurve, 'phaser-forms': mdiSquareWave,
};
const PRESET: Record<string, string> = { dimmer: 'dimmer', position: 'pantilt', gobo: 'gobo', color: 'colorwheel', beam: 'iris', focus: 'focus' };

export const hasIcon = (t: WindowType) => t === 'presets' || t in ICON;

/** SVG body of a window's icon; preset pools use the symbol of their attribute. */
export function windowIcon(e: PickEntry): string {
  const k = e.settings?.pool as string | undefined;
  if (e.type === 'presets') {
    const s = k && PRESET[k] ? SYMBOLS.find((x) => x.key === PRESET[k]) : undefined;
    if (s) return s.svg;
    return `<path d="${k === 'dynamic' ? mdiSync : k === 'all' ? mdiAsterisk : mdiKnob}"/>`;
  }
  return `<path d="${ICON[e.type] ?? mdiViewDashboard}"/>`;
}
