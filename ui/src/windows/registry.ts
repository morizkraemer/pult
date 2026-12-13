import { screens } from '../lib/screen.svelte';
// Every window that can be placed on a screen: its name, where it sits in
// the Add window dialog (tabs as on MA3), its minimum size and its settings.

import type { Component } from 'svelte';
import type { WindowSettings, WindowSpec, WindowType } from '../lib/layout';
import { PRESET_POOLS, type Show } from '../lib/types';
import FixtureSheet from '../components/FixtureSheet.svelte';
import ExecutorConfig from '../components/ExecutorConfig.svelte';
import { ui } from '../lib/ui.svelte';
import { execName } from '../lib/executors';
import EncoderBar from '../components/EncoderBar.svelte';
import PoolWindow from './PoolWindow.svelte';
import PresetsWindow from './PresetsWindow.svelte';
import SequenceSheet from './SequenceSheet.svelte';
import SequenceSheetBar from './SequenceSheetBar.svelte';
import TrackSheet from './TrackSheet.svelte';
import Playbacks from './Playbacks.svelte';
import CommandKeysWindow from './CommandKeysWindow.svelte';
import History from './History.svelte';
import Clock from './Clock.svelte';
import PhaserEditor from './PhaserEditor.svelte';
import PhaserForms from './PhaserForms.svelte';
import ShapesPool from './ShapesPool.svelte';
import ShapeEditor from './ShapeEditor.svelte';
import LayoutView from './LayoutView.svelte';
import MatricksWindow from './MatricksWindow.svelte';
import MatricksPool from './MatricksPool.svelte';
import SelectionGrid from './SelectionGrid.svelte';
import MacrosWindow from './MacrosWindow.svelte';
import { layoutTitle, readLayouts } from '../lib/layouts';
import Masters from './Masters.svelte';
import PagesPool from './PagesPool.svelte';
import RunningPlaybacks from './RunningPlaybacks.svelte';
import PageSelector from '../components/PageSelector.svelte';
import ButtonExecutors from './ButtonExecutors.svelte';
import KnobExecutors from './KnobExecutors.svelte';
import ConsoleWindow from './ConsoleWindow.svelte';
import { CONSOLES } from '../lib/consoles';
import { gridWidth, rings } from '../lib/ring.svelte';
import ColorPicker from '../components/ColorPicker.svelte';
import ColorPickerBar from './ColorPickerBar.svelte';
import Help from '../components/Help.svelte';
import AppearancesPool from './AppearancesPool.svelte';

export type Tab = 'Common' | 'Pools' | 'Presets' | 'Playback' | 'Tools';
export const TABS: (Tab | 'All')[] = ['Common', 'Pools', 'Presets', 'Playback', 'Tools', 'All'];

export interface Choice { value: string | number | boolean; label: string }
export interface SettingDef { key: string; label: string; choices: (show: Show | null) => Choice[]; default: string | number | boolean;
  /** Heading the setting is listed under in the window settings pop-up (in order of first use). */
  section?: string;
  /** One short line under the setting. */
  hint?: string }

export interface WindowDef {
  type: WindowType;
  name: string;
  tabs: Tab[];
  /** Smallest size; cells: smallest area (pools need their title plus one object, so 1 x 2 or 2 x 1). */
  min: { w: number; h: number; cells?: number };
  /** Props for the body component. */
  props?: (w: WindowSpec) => Record<string, unknown>;
  body: Component<any>;
  settings?: SettingDef[];
  title?: (w: WindowSpec, show: Show | null) => string;
  /** Controls in the title bar after the title (Playbacks: the page selector). */
  bar?: Component<any>;
  /** 'tile': no title bar; the body draws a title tile in its first cell (MA3 pools). */
  header?: 'tile';
  /** Colour of a pool's title block and top line. Not yellow, red or green: those mean selected, programmer, running. */
  color?: string;
}

const COLUMNS: SettingDef = { key: 'columns', label: 'Columns', default: 'auto',
  choices: () => [{ value: 'auto', label: 'Auto' }, ...[3, 4, 5, 6, 8, 10].map((n) => ({ value: n, label: String(n) }))] };
const EMPTY: SettingDef = { key: 'empty', label: 'Empty slots', default: true,
  choices: () => [{ value: true, label: 'Show' }, { value: false, label: 'Hide' }] };

// MA3: a pool window can be one cell wide; its objects wrap to one per row and scroll vertically.
const POOL_MIN = { w: 1, h: 1, cells: 2 };
const POOL_COLOR = { groups: '#2b5278', presets: '#55407a', sequences: '#1f6464', views: '#4a5568', macros: '#7a3560', pages: '#6a4a3a', matricks: '#6a5a2c', layouts: '#6a4050', appearances: '#3c5a6e' };
const pool = (type: WindowType, name: string, kind: keyof typeof POOL_COLOR, tabs: Tab[] = ['Pools']): WindowDef =>
  ({ type, name, tabs, min: POOL_MIN, header: 'tile', color: POOL_COLOR[kind], body: PoolWindow, props: (w) => ({ kind, settings: w.settings ?? {} }), settings: [COLUMNS, EMPTY] });

export const WINDOWS: WindowDef[] = [
  { type: 'fixture-sheet', name: 'Fixture sheet', tabs: ['Common'], min: { w: 3, h: 2 }, body: FixtureSheet },
  { type: 'layout', name: 'Layout view', tabs: ['Common'], min: { w: 4, h: 3 }, body: LayoutView,
    props: (w) => ({ id: w.id, settings: w.settings ?? {} }),
    // MA3 Layout View Settings, grouped by what you do with them.
    settings: [{ section: 'Layout', key: 'layout', label: 'Shows', default: 'selected', hint: 'Selected follows the Layouts pool and Layout n.',
      choices: (show) => [{ value: 'selected', label: 'Selected' }, ...readLayouts(show?.ui).map((l) => ({ value: l.id, label: `${l.id} ${l.name}` }))] },
      { section: 'Live', key: 'lock', label: 'Lock', default: false, hint: 'Play only: no Setup key, nothing moves, no zoom.',
        choices: () => [{ value: false, label: 'Off' }, { value: true, label: 'On' }] },
      { section: 'Live', key: 'showsel', label: 'Show selection', default: true,
        choices: () => [{ value: true, label: 'On' }, { value: false, label: 'Off' }] },
      { section: 'Live', key: 'layer', label: 'Fixture values', default: 'output',
        choices: () => [{ value: 'output', label: 'Output' }, { value: 'programmer', label: 'Programmer' }, { value: 'dmx', label: 'DMX' }, { value: 'off', label: 'Off' }] },
      { section: 'Live', key: 'matricks', label: 'Show MAtricks', default: true, hint: 'Wing / group colour and fan number on selected fixtures.',
        choices: () => [{ value: true, label: 'On' }, { value: false, label: 'Off' }] },
      // MA3 Selection Mode.
      { section: 'Lasso', key: 'selection', label: 'Into selection grid', default: '2d',
        choices: () => [{ value: '2d', label: '2D grid (rows and columns)' }, { value: 'linear', label: 'One row' }] },
      { section: 'Lasso', key: 'lassofilter', label: 'In Setup picks', default: 'all',
        choices: () => [{ value: 'all', label: 'All elements' }, { value: 'fixtures', label: 'Fixtures only' }, { value: 'others', label: 'Not fixtures' }] },
      { section: 'Plan', key: 'grid', label: 'Grid', default: 'dots',
        choices: () => [{ value: 'dots', label: 'Dots' }, { value: 'lines', label: 'Lines' }, { value: 'off', label: 'Off' }] },
      { section: 'Plan', key: 'snap', label: 'Snap', default: 0.5,
        choices: () => [{ value: 0.25, label: '¼ unit' }, { value: 0.5, label: '½ unit' }, { value: 1, label: '1 unit' }] },
      { section: 'Plan', key: 'fit', label: 'Fit to', default: 'elements',
        choices: () => [{ value: 'elements', label: 'Elements' }, { value: 'canvas', label: 'Canvas' }, { value: 'both', label: 'Both' }] }],
    title: (w, show) => { const ls = readLayouts(show?.ui); const want = typeof w.settings?.layout === 'number' ? w.settings.layout : screens.selLayout; const l = ls.find((x) => x.id === want) ?? ls[0]; return l ? layoutTitle(l) : 'Layout view'; } },
  { type: 'matricks', name: 'MAtricks', tabs: ['Common', 'Tools'], min: { w: 4, h: 4 }, body: MatricksWindow },
  { type: 'matricks-pool', name: 'MAtricks pool', tabs: ['Pools', 'Tools'], min: POOL_MIN, header: 'tile', color: POOL_COLOR.matricks, body: MatricksPool,
    props: (w) => ({ settings: w.settings ?? {} }), settings: [COLUMNS, EMPTY], title: () => 'MAtricks' },
  // MA3 Appearances pool (Pools tab): looks for pool objects, cues and pages.
  { type: 'appearances', name: 'Appearances', tabs: ['Pools'], min: POOL_MIN, header: 'tile', color: POOL_COLOR.appearances, body: AppearancesPool,
    props: (w) => ({ settings: w.settings ?? {} }), settings: [COLUMNS, EMPTY], title: () => 'Appearances' },
  { type: 'selection-grid', name: 'Selection grid', tabs: ['Common', 'Tools'], min: { w: 4, h: 2 }, body: SelectionGrid,
    props: (w) => ({ id: w.id, settings: w.settings ?? {} }),
    // MA3 Selection Grid setting "MAtricks Transformation".
    settings: [{ key: 'matricks', label: 'MAtricks view', default: true,
      choices: () => [{ value: true, label: 'On (draw cells where MAtricks put them)' }, { value: false, label: 'Off (cells as arranged)' }] }] },
  // MA3 Sequence sheet: the cue list of one sequence, the selected cue's lines
  // (recipes) and cue settings. Sequence settings are a pop-up (Settings in the
  // title bar, Edit Sequence n). Panels = cue list only makes the calm playback list.
  { type: 'sequence-sheet', name: 'Sequence sheet', tabs: ['Common', 'Playback'], min: { w: 3, h: 2 }, body: SequenceSheet, bar: SequenceSheetBar,
    props: (w) => ({ settings: w.settings ?? {} }),
    settings: [{ key: 'sequence', label: 'Shows', default: 'selected',
      choices: (show) => [{ value: 'selected', label: 'Selected sequence' }, ...(show?.sequences ?? []).map((s) => ({ value: s.id, label: `${s.id} ${s.name}` }))] },
      { key: 'panels', label: 'Panels', default: 'all',
        choices: () => [{ value: 'all', label: 'Cue list, Lines and Cue settings' }, { value: 'lines', label: 'Cue list and Lines' }, { value: 'list', label: 'Cue list only (playback)' }] },
      { key: 'lines', label: 'Lines (also in the title bar)', default: true,
        choices: () => [{ value: true, label: 'Show the cue lines editor' }, { value: false, label: 'Hide it' }] },
      { key: 'tap', label: 'Tap a selected cue again', default: 'edit',
        choices: () => [{ value: 'edit', label: 'Edit the tapped cell' }, { value: 'goto', label: 'Go to the cue (live)' }] },
      { key: 'follow', label: 'Follow current cue', default: 'auto',
        choices: () => [{ value: 'auto', label: 'Auto (pauses 5 s after you scroll)' }, { value: 'off', label: 'Off (chip only)' }] }],
    title: (w, show) => typeof w.settings?.sequence === 'number' ? `Sequence sheet · ${show?.sequences.find((s) => s.id === w.settings!.sequence)?.name ?? w.settings.sequence}` : 'Sequence sheet' },
  { type: 'track-sheet', name: 'Tracking sheet', tabs: ['Playback'], min: { w: 6, h: 3 }, body: TrackSheet,
    props: (w) => ({ settings: w.settings ?? {} }),
    settings: [{ key: 'sequence', label: 'Shows', default: 'selected',
      choices: (show) => [{ value: 'selected', label: 'Selected executor' }, ...(show?.sequences ?? []).map((s) => ({ value: s.id, label: `${s.id} ${s.name}` }))] },
      { key: 'attributes', label: 'Attributes', default: 'feature',
        choices: () => [{ value: 'feature', label: 'Current feature group' }, { value: 'all', label: 'All' }] }],
    title: (w, show) => typeof w.settings?.sequence === 'number' ? `Tracking sheet · ${show?.sequences.find((s) => s.id === w.settings!.sequence)?.name ?? w.settings.sequence}` : 'Tracking sheet' },
  pool('groups', 'Groups', 'groups', ['Common', 'Pools']),
  { type: 'presets', name: 'Presets', tabs: ['Common', 'Presets'], min: POOL_MIN, header: 'tile', color: POOL_COLOR.presets, body: PresetsWindow,
    props: (w) => ({ id: w.id, settings: w.settings ?? {} }),
    settings: [{ key: 'pool', label: 'Pool', default: 'dynamic',
      choices: () => [{ value: 'dynamic', label: 'Dynamic' }, ...PRESET_POOLS.map((p) => ({ value: p.kind, label: `${p.pool} ${p.name}` }))] },
      COLUMNS, EMPTY],
    title: (w) => {
      const k = w.settings?.pool;
      const p = PRESET_POOLS.find((x) => x.kind === k);
      return p ? `Presets ${p.pool} ${p.name}` : 'Presets · dynamic';
    } },
  // The old Phasers pool (phasers are presets now): saved views show the All pool there.
  { type: 'phasers', name: 'Presets 21 All', tabs: [], min: POOL_MIN, header: 'tile', color: POOL_COLOR.presets, body: PresetsWindow,
    props: (w) => ({ id: w.id, settings: { ...(w.settings ?? {}), pool: 'all' } }), title: () => 'Presets 21 All' },
  { type: 'phaser-editor', name: 'Phaser editor', tabs: ['Common', 'Presets', 'Tools'], min: { w: 6, h: 4 }, body: PhaserEditor,
    props: (w) => ({ settings: w.settings ?? {} }),
    settings: [{ key: 'pool', label: 'Phaser presets', default: true, choices: () => [{ value: true, label: 'Show' }, { value: false, label: 'Hide' }] }] },
  { type: 'shapes', name: 'Shapes', tabs: ['Pools', 'Tools'], min: POOL_MIN, header: 'tile', color: POOL_COLOR.presets, body: ShapesPool },
  { type: 'shape-editor', name: 'Shape editor', tabs: ['Tools'], min: { w: 3, h: 3 }, body: ShapeEditor },
  { type: 'phaser-forms', name: 'Phaser forms', tabs: ['Presets', 'Tools'], min: POOL_MIN, header: 'tile', color: POOL_COLOR.presets, body: PhaserForms, title: () => 'Forms' },
  pool('sequences', 'Sequences', 'sequences', ['Common', 'Pools', 'Playback']),
  pool('views', 'Views', 'views', ['Pools']),
  // MA3 Layouts pool: tap = show that layout in this screen's Layout views.
  pool('layouts', 'Layouts', 'layouts', ['Pools']),
  { type: 'macros', name: 'Macros', tabs: ['Pools', 'Tools'], min: POOL_MIN, header: 'tile', color: POOL_COLOR.macros, body: MacrosWindow,
    props: (w) => ({ settings: w.settings ?? {} }), settings: [COLUMNS, EMPTY] },
  { type: 'playbacks', name: 'Playbacks', tabs: ['Common', 'Playback'], min: { w: 6, h: 1 }, body: Playbacks, title: () => 'Playbacks', bar: PageSelector,
    props: (w) => ({ settings: w.settings ?? {} }),
    // PROTOTYPE knob executors (mockups A/B).
    settings: [
      { key: 'strip', label: 'Strip', default: 'pult', choices: () => [{ value: 'pult', label: 'Pult (3 keys + fader)' }, { value: 'f1', label: 'Traktor F1' }, { value: 'xtouch', label: 'X-Touch' }, { value: 'nano', label: 'nanoKONTROL2' }, { value: 'lcxl', label: 'Launch Control XL' }] },
      { key: 'display', label: 'Display', default: 'full', choices: () => [{ value: 'full', label: 'Faders, knobs and keys' }, { value: 'labels', label: 'Labels only (slim)' }] },
      { key: 'knobMode', label: 'Knobs play', default: 'fn', choices: () => [{ value: 'fn', label: 'The strip executor (second function)' }, { value: 'own', label: 'Their own executor' }] },
    ] },
  // PROTOTYPE console builder: a console layout (usually shaped like a controller).
  { type: 'console', name: 'Console', tabs: ['Common', 'Playback'], min: { w: 2, h: 2 }, body: ConsoleWindow, bar: PageSelector,
    title: (w) => CONSOLES.find((c) => c.id === w.settings?.console)?.name ?? CONSOLES[0].name,
    props: (w) => ({ settings: w.settings ?? {} }),
    settings: [{ key: 'console', label: 'Console', default: 'f1', choices: () => CONSOLES.map((c) => ({ value: c.id, label: c.name })) }] },
  // PROTOTYPE knob executors mockup C.
  { type: 'knob-executors', name: 'Knob executors', tabs: ['Common', 'Playback'], min: { w: 4, h: 1 }, body: KnobExecutors, title: () => 'Knobs', bar: PageSelector,
    props: (w) => ({ settings: w.settings ?? {} }),
    settings: [
      { key: 'rows', label: 'Rows', default: 2, choices: () => [{ value: 1, label: '1 (301 …)' }, { value: 2, label: '2 (401 …, 301 …)' }] },
      { key: 'look', label: 'Look', default: 'dial', choices: () => [{ value: 'dial', label: 'Dials' }, { value: 'tile', label: 'Tiles' }] },
      { key: 'align', label: 'Line up with Playbacks', default: true, choices: () => [{ value: true, label: 'Yes' }, { value: false, label: 'No' }] },
    ] },
  { type: 'button-executors', name: 'Button executors', tabs: ['Common', 'Playback'], min: { w: 2, h: 2 }, body: ButtonExecutors,
    props: (w) => ({ settings: w.settings ?? {} }),
    settings: [
      { key: 'page', label: 'Page', default: 'follow',
        choices: (show) => {
          const top = Math.max(10, ...(show?.pages ?? []).map((p) => p.number), ...(show?.executors ?? []).map((e) => e.page));
          return [{ value: 'follow', label: 'Follows current page' },
            ...Array.from({ length: top }, (_, i) => ({ value: i + 1, label: `Page ${i + 1}${show?.pages?.find((p) => p.number === i + 1)?.name ? ' ' + show!.pages!.find((p) => p.number === i + 1)!.name : ''}` }))];
        } },
      // The row the window starts at (rows of the button grid, so columns
      // stay fixed); two windows can show different rows of buttons.
      { key: 'first', label: 'First executor', default: 101,
        choices: (show) => {
          const g = gridWidth(show?.input);
          return Array.from({ length: 16 }, (_, i) => 101 + i * g).map((n) => ({ value: n, label: `${n} (row ${Math.round((n - 101) / g) + 1})` }));
        } },
      // Rows in the window's bank (columns = the button grid width), MA3 fixed layout.
      { key: 'rows', label: 'Rows', default: 4,
        choices: () => [1, 2, 3, 4, 5, 6, 8, 10, 12, 16].map((n) => ({ value: n, label: String(n) })) },
      // Wide enough for a row of the button grid, the window draws every ring;
      // narrower, it shows this ring's buttons (laid out like the pads).
      { key: 'ring', label: 'Controller ring', default: 'first',
        choices: (show) => [{ value: 'first', label: 'First ring' }, ...rings(show).map((r) => ({ value: r.device, label: `${r.tag} · ${r.device}` })), { value: 'none', label: 'None' }] },
      EMPTY,
      { key: 'label', label: 'Label', default: 'full', choices: () => [{ value: 'full', label: 'Number, name and key' }, { value: 'name', label: 'Name only' }] },
    ],
    title: (w, show) => {
      const p = w.settings?.page;
      if (typeof p !== 'number') return 'Button executors';
      const n = show?.pages?.find((x) => x.number === p)?.name;
      return `Button executors · page ${p}${n ? ' ' + n : ''}`;
    } },
  { type: 'pages', name: 'Pages', tabs: ['Pools', 'Playback'], min: POOL_MIN, header: 'tile', color: POOL_COLOR.pages, body: PagesPool },
  { type: 'running-playbacks', name: 'Running playbacks', tabs: ['Playback'], min: { w: 3, h: 2 }, body: RunningPlaybacks },
  { type: 'masters', name: 'Masters', tabs: ['Common', 'Playback'], min: { w: 3, h: 3 }, body: Masters },
  { type: 'executor-config', name: 'Executor config', tabs: ['Playback'], min: { w: 3, h: 3 }, body: ExecutorConfig,
    title: (_w, show) => {
      const e = show?.executors.find((x) => x.id === ui.selectedExecutor);
      return e && show ? `Executor ${e.page}.${e.slot} ${execName(show, e)}` : 'Executor config';
    } },
  { type: 'encoder-bar', name: 'Encoder bar', tabs: ['Common', 'Tools'], min: { w: 8, h: 2 }, body: EncoderBar, props: () => ({ inWindow: true }) },
  { type: 'command-keys', name: 'Command keys', tabs: ['Common', 'Tools'], min: { w: 3, h: 4 }, body: CommandKeysWindow },
  { type: 'history', name: 'Command line history', tabs: ['Tools'], min: { w: 2, h: 2 }, body: History },
  // MA3 Special Dialog > Color: HSB field, faders, gels, wheel slots. Also the
  // encoder bar Picker key (pop-up). Canvas "Pult: Color picker".
  { type: 'color-picker', name: 'Color picker', tabs: ['Common', 'Presets', 'Tools'], min: { w: 3, h: 3 }, body: ColorPicker, bar: ColorPickerBar,
    props: (w) => ({ mode: w.settings?.mode ?? 'hsb' }),
    settings: [{ key: 'mode', label: 'Mode', default: 'hsb',
      choices: () => [{ value: 'hsb', label: 'HSB' }, { value: 'fader', label: 'Fader' }, { value: 'gels', label: 'Gels' }, { value: 'wheels', label: 'Wheels' }] }] },
  // MA3 Help window (Add Window > More > Help): the user manual.
  { type: 'help', name: 'Help (manual)', tabs: ['Tools'], min: { w: 4, h: 3 }, body: Help, title: () => 'Help' },
  { type: 'clock', name: 'Clock', tabs: ['Tools'], min: { w: 2, h: 1 }, body: Clock },
];

// Pult addition (Moriz, 12 Dec): any pool can show its objects as a list, one per row, with columns.
const DISPLAY: SettingDef = { key: 'display', label: 'Display', default: 'tiles',
  choices: () => [{ value: 'tiles', label: 'Tiles' }, { value: 'list', label: 'List' }] };
for (const d of WINDOWS) if (d.header === 'tile') d.settings = [DISPLAY, ...(d.settings ?? [])];

export const windowDef = (t: WindowType): WindowDef | undefined => WINDOWS.find((w) => w.type === t);

/** Settings every window has, before its own. */
export const COMMON_SETTINGS: SettingDef[] = [
  { section: 'Window', key: 'titleBar', label: 'Title bar', default: true, choices: () => [{ value: true, label: 'Show' }, { value: false, label: 'Hide' }] },
  { section: 'Window', key: 'font', label: 'Font size', default: 'default',
    choices: () => [{ value: 'small', label: 'Small' }, { value: 'default', label: 'Default' }, { value: 'large', label: 'Large' }] },
];

export function settingValue(w: WindowSpec, d: SettingDef): string | number | boolean {
  const v = (w.settings as WindowSettings | undefined)?.[d.key];
  return v === undefined ? d.default : v;
}
