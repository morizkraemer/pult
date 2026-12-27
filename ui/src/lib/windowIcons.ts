// Icons for the Add window dialog. A new window type needs one here
// (windowIcons.test.ts checks it). A pool and its editor share an icon.
import type { IconName } from './icons';
import type { WindowType } from './layout';
import type { PickEntry } from '../windows/registry';

const ICON: Partial<Record<WindowType, IconName>> = {
  'fixture-sheet': 'table', 'sequence-sheet': 'list', sequences: 'list', 'track-sheet': 'tracking', layout: 'layout', layouts: 'layout',
  'stage-3d': 'cube', clock: 'clock', 'color-picker': 'palette', features: 'features', 'selection-grid': 'selGrid',
  matricks: 'matricks', 'matricks-pool': 'matricks', 'phaser-editor': 'sine', 'phaser-forms': 'forms', 'shape-editor': 'curve', shapes: 'curve',
  playbacks: 'faders', masters: 'masters', 'running-playbacks': 'running', 'executor-config': 'settings', decks: 'decks', 'encoder-bar': 'knob',
  'command-keys': 'keyboard', history: 'terminal', help: 'help', groups: 'groups', macros: 'macro', pages: 'pages', views: 'views', appearances: 'brush',
};
const PRESET: Record<string, IconName> = { dynamic: 'refresh', all: 'all', dimmer: 'dimmer', position: 'position', gobo: 'gobo', color: 'color', beam: 'beam', focus: 'focus', control: 'power' };

/** Icon of a feature group: its key on the encoder bar and its preset pool. */
export const presetIcon = (kind: string): IconName => PRESET[kind] ?? 'all';
export const PRESET_ACCENT = '#a98be0';
export const hasIcon = (t: WindowType) => t === 'presets' || t in ICON;

/** A window's icon; preset pools have one per attribute. */
export const windowIcon = (e: PickEntry): IconName =>
  (e.type === 'presets' ? PRESET[(e.settings?.pool as string | undefined) ?? 'all'] : ICON[e.type]) ?? 'views';

/** The coloured part says what a window is about: the colour of the pools it works
 * with, yellow for the selection, green for what is running. Pool tiles have their
 * own background, so there it is a light tint. */
const SEQ = '#3fc1b8', PRE = '#a98be0', LAY = '#dd8ca6', FIX = '#5fa4e6', SYS = '#93a8c6';
const ACCENT: Partial<Record<WindowType, string>> = {
  'fixture-sheet': FIX, 'sequence-sheet': SEQ, 'track-sheet': SEQ, playbacks: SEQ, masters: SEQ, decks: SEQ, 'executor-config': SEQ,
  'running-playbacks': 'var(--run)', 'selection-grid': 'var(--sel)', matricks: '#d2ab52', layout: LAY, 'stage-3d': LAY,
  'phaser-editor': PRE, 'shape-editor': PRE,
};
export const windowAccent = (e: PickEntry, pool?: string): string => (pool ? `color-mix(in srgb, ${pool} 30%, #fff)` : ACCENT[e.type] ?? SYS);
