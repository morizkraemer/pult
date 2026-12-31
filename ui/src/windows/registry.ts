import { screens } from '../lib/screen.svelte';
// Every window that can be placed on a screen: its name, where it sits in
// its minimum size and its settings. Where it sits in the Add window dialog: PICKER below.

import { POOL_COLOR } from '../lib/poolColors';
import type { Component } from 'svelte';
import type { WindowSettings, WindowSpec, WindowType } from '../lib/layout';
import { PRESET_POOLS, type Show } from '../lib/types';
import { FEATURE_GROUPS } from '../lib/attributes';
import FixtureSheet from '../components/FixtureSheet.svelte';
import FixtureSheetBar from './FixtureSheetBar.svelte';
import ExecutorConfig from '../components/ExecutorConfig.svelte';
import { ui } from '../lib/ui.svelte';
import { execName } from '../lib/executors';
import EncoderBar from '../components/EncoderBar.svelte';
import PoolWindow from './PoolWindow.svelte';
import PresetsWindow from './PresetsWindow.svelte';
import FeaturesWindow from './FeaturesWindow.svelte';
import SequenceSheet from './SequenceSheet.svelte';
import SequenceSheetBar from './SequenceSheetBar.svelte';
import TrackSheet from './TrackSheet.svelte';
import Playbacks from './Playbacks.svelte';
import AlignBarWindow from './AlignBarWindow.svelte';
import CommandKeysWindow from './CommandKeysWindow.svelte';
import DecksSettings from './DecksSettings.svelte';
import SmallKeysPicker from './SmallKeysPicker.svelte';
import { KEYPAD_MIN } from '../lib/smallKeys';
import History from './History.svelte';
import Clock from './Clock.svelte';
import Decks from './DecksLazy.svelte';
import Stage3d from './Stage3dLazy.svelte';
import PhaserEditor from './PhaserEditor.svelte';
import ShapesPool from './ShapesPool.svelte';
import ShapeEditor from './ShapeEditor.svelte';
import LayoutView from './LayoutView.svelte';
import MatricksWindow from './MatricksWindow.svelte';
import MatricksPool from './MatricksPool.svelte';
import SelectionGrid from './SelectionGrid.svelte';
import MacrosWindow from './MacrosWindow.svelte';
import { layoutTitle, readLayouts } from '../lib/layouts';
import { pickSurface, readControllers } from '../lib/controllers';
import Masters from './Masters.svelte';
import PagesPool from './PagesPool.svelte';
import RunningPlaybacks from './RunningPlaybacks.svelte';
import PageSelector from '../components/PageSelector.svelte';
import PlaybacksBar from '../components/PlaybacksBar.svelte';
import ButtonExecutors from './ButtonExecutors.svelte';
import { gridWidth, ringFirst, rings } from '../lib/ring.svelte';
import ColorPicker from '../components/ColorPicker.svelte';
import ColorPickerBar from './ColorPickerBar.svelte';
import { actionLabel, poolActions } from '../lib/poolAction';
import Help from '../components/Help.svelte';
import AppearancesPool from './AppearancesPool.svelte';


export interface Choice { value: string | number | boolean; label: string }
export interface SettingDef { key: string; label: string; choices: (show: Show | null) => Choice[]; default: string | number | boolean;
  /** Heading the setting is listed under in the window settings pop-up (in order of first use). */
  section?: string;
  /** One short line under the setting. */
  hint?: string;
  /** The choices are things from the show or the hardware (lib/pickRule: two of them don't switch on a tap). */
  objects?: boolean;
  /** A typed number (opens the calculator) instead of a list. */
  number?: { min: number; max: number };
  /** A slider in percent (no choices). The pop-up then opens beside the window, so the change is seen. */
  slider?: { min: number; max: number } }

export interface WindowDef {
  type: WindowType;
  name: string;
  /** Smallest size; cells: smallest area (pools need their title plus one object, so 1 x 2 or 2 x 1). */
  min: { w: number; h: number; cells?: number };
  /** Props for the body component. */
  props?: (w: WindowSpec) => Record<string, unknown>;
  body: Component<any>;
  settings?: SettingDef[];
  /** Smallest size to resize this window to, when its settings allow less than `min`. */
  minOf?: (w: WindowSpec) => { w: number; h: number; cells?: number };
  /** ≡ in a strip on the left instead of the title bar (windows too low for one). */
  sideBar?: (w: WindowSpec) => boolean;
  /** The window's own part of its settings pop-up, above the settings. */
  panel?: Component<{ win: WindowSpec }>;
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
const pool = (type: WindowType, name: string, kind: keyof typeof POOL_COLOR): WindowDef =>
  ({ type, name, min: POOL_MIN, header: 'tile', color: POOL_COLOR[kind], body: PoolWindow, props: (w) => ({ kind, settings: w.settings ?? {} }), settings: [COLUMNS, EMPTY] });

export const WINDOWS: WindowDef[] = [
  // Sub-fixtures (cells) fold under their fixture, MA3 style (arrow left of
  // the name, folded by default); `open` = unfolded fixtures, "all" or "301,302".
  { type: 'fixture-sheet', name: 'Fixture sheet', min: { w: 3, h: 2 }, body: FixtureSheet, bar: FixtureSheetBar,
    props: (w) => ({ id: w.id, settings: w.settings ?? {} }),
    settings: [{ key: 'cells', label: 'Sub-fixtures', default: 'fold',
      choices: () => [{ value: 'fold', label: 'Fold' }, { value: 'hide', label: 'Hide' }] }] },
  { type: 'layout', name: 'Layout view', min: { w: 4, h: 3 }, body: LayoutView,
    props: (w) => ({ id: w.id, settings: w.settings ?? {} }),
    // MA3 Layout View Settings, grouped by what you do with them.
    settings: [{ section: 'Layout', key: 'layout', objects: true, label: 'Shows', default: 'selected', hint: 'Selected follows the Layouts pool and Layout n.',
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
        choices: () => [{ value: 0.25, label: '¼ unit' }, { value: 0.5, label: '½ unit' }, { value: 1, label: '1 unit' }, { value: 0, label: 'Off' }],
        hint: 'Dragged elements line up with other elements\' edges and centres (blue guide), else with the grid. Hold Alt for no snapping.' },
      { section: 'Plan', key: 'guides', label: 'Align to elements', default: true,
        choices: () => [{ value: true, label: 'On' }, { value: false, label: 'Off' }],
        hint: 'Off: no blue guide lines; dragged elements snap to the grid only.' },
      { section: 'Plan', key: 'fit', label: 'Fit to', default: 'elements',
        choices: () => [{ value: 'elements', label: 'Elements' }, { value: 'canvas', label: 'Canvas' }, { value: 'both', label: 'Both' }] }],
    title: (w, show) => { const ls = readLayouts(show?.ui); const want = typeof w.settings?.layout === 'number' ? w.settings.layout : screens.selLayout; const l = ls.find((x) => x.id === want) ?? ls[0]; return l ? layoutTitle(l) : 'Layout view'; } },
  { type: 'matricks', name: 'MAtricks', min: { w: 4, h: 4 }, body: MatricksWindow },
  { type: 'matricks-pool', name: 'MAtricks pool', min: POOL_MIN, header: 'tile', color: POOL_COLOR.matricks, body: MatricksPool,
    props: (w) => ({ settings: w.settings ?? {} }), settings: [COLUMNS, EMPTY], title: () => 'MAtricks' },
  // MA3 Appearances pool (Pools tab): looks for pool objects, cues and pages.
  { type: 'appearances', name: 'Appearances', min: POOL_MIN, header: 'tile', color: POOL_COLOR.appearances, body: AppearancesPool,
    props: (w) => ({ settings: w.settings ?? {} }), settings: [COLUMNS, EMPTY], title: () => 'Appearances' },
  { type: 'selection-grid', name: 'Selection grid', min: { w: 4, h: 2 }, body: SelectionGrid,
    props: (w) => ({ id: w.id, settings: w.settings ?? {} }),
    // MA3 Selection Grid setting "MAtricks Transformation".
    settings: [{ key: 'matricks', label: 'MAtricks view', default: true,
      choices: () => [{ value: true, label: 'On (draw cells where MAtricks put them)' }, { value: false, label: 'Off (cells as arranged)' }] },
      // MA3 Selection Grid setting "Align Bar".
      { key: 'align', label: 'Align bar', default: true, hint: 'Hidden while the window is small.',
        choices: () => [{ value: true, label: 'On' }, { value: false, label: 'Off' }] }] },
  // MA3 Sequence sheet: the cue list of one sequence and a Values panel with the
  // selected cue's Lines (recipes), Content (MA3 Content sheet) or cue settings. Sequence settings are a pop-up (Settings in the
  // title bar, Edit Sequence n). Panels = cue list only makes the calm playback list.
  { type: 'sequence-sheet', name: 'Sequence sheet', min: { w: 3, h: 2 }, body: SequenceSheet, bar: SequenceSheetBar,
    props: (w) => ({ settings: w.settings ?? {}, winId: w.id }),
    settings: [{ key: 'sequence', objects: true, label: 'Shows', default: 'selected',
      choices: (show) => [{ value: 'selected', label: 'Selected sequence' }, ...(show?.sequences ?? []).map((s) => ({ value: s.id, label: `${s.id} ${s.name}` }))] },
      { key: 'panels', label: 'Panels', default: 'all',
        choices: () => [{ value: 'all', label: 'Cue list and Values (Lines, Content, Cue settings)' }, { value: 'lines', label: 'Cue list and Values without Cue settings' }, { value: 'list', label: 'Cue list only (playback)' }] },
      { key: 'lines', label: 'Values (also in the title bar)', default: true,
        choices: () => [{ value: true, label: 'Show it' }, { value: false, label: 'Hide it (the list takes the whole width)' }] },
      { key: 'link', label: 'Selected cue', default: 'selected',
        choices: () => [{ value: 'selected', label: 'Selected (tap a cue; shared with other windows)' }, { value: 'lastgo', label: 'Last Go (each Go selects its cue, MA3 LastGo)' }] },
      { key: 'rows', label: 'Rows', default: 'big',
        choices: () => [{ value: 'big', label: 'Big (touch)' }, { value: 'normal', label: 'Normal' }] },
      { key: 'tap', label: 'Tap a selected cue again', default: 'edit',
        choices: () => [{ value: 'edit', label: 'Edit the tapped cell' }, { value: 'goto', label: 'Go to the cue (live)' }] },
      { key: 'follow', label: 'Follow current cue', default: 'auto',
        choices: () => [{ value: 'auto', label: 'Auto (pauses 5 s after you scroll)' }, { value: 'off', label: 'Off (chip only)' }] }],
    title: (w, show) => typeof w.settings?.sequence === 'number' ? `Sequence sheet · ${show?.sequences.find((s) => s.id === w.settings!.sequence)?.name ?? w.settings.sequence}` : 'Sequence sheet' },
  { type: 'track-sheet', name: 'Tracking sheet', min: { w: 6, h: 3 }, body: TrackSheet,
    props: (w) => ({ settings: w.settings ?? {} }),
    settings: [{ key: 'sequence', objects: true, label: 'Shows', default: 'selected',
      choices: (show) => [{ value: 'selected', label: 'Selected executor' }, ...(show?.sequences ?? []).map((s) => ({ value: s.id, label: `${s.id} ${s.name}` }))] },
      { key: 'attributes', label: 'Attributes', default: 'feature',
        choices: () => [{ value: 'feature', label: 'Current feature group' }, { value: 'all', label: 'All' }] }],
    title: (w, show) => typeof w.settings?.sequence === 'number' ? `Tracking sheet · ${show?.sequences.find((s) => s.id === w.settings!.sequence)?.name ?? w.settings.sequence}` : 'Tracking sheet' },
  pool('groups', 'Groups', 'groups'),
  { type: 'presets', name: 'Presets', min: POOL_MIN, header: 'tile', color: POOL_COLOR.presets, body: PresetsWindow,
    props: (w) => ({ id: w.id, settings: w.settings ?? {} }),
    settings: [{ key: 'pool', label: 'Pool', default: 'dynamic',
      choices: () => [{ value: 'dynamic', label: 'Dynamic' }, ...PRESET_POOLS.map((p) => ({ value: p.kind, label: `${p.pool} ${p.name}` }))] },
      COLUMNS, EMPTY],
    title: (w) => {
      const k = w.settings?.pool;
      const p = PRESET_POOLS.find((x) => x.kind === k);
      return p ? `Presets ${p.pool} ${p.name}` : 'Presets · dynamic';
    } },
  // MA3 sMArt: the selection's channel sets (gobos, shutter, prism) from the fixture files.
  { type: 'features', name: 'Features', min: POOL_MIN, header: 'tile', color: POOL_COLOR.features, body: FeaturesWindow,
    props: (w) => ({ id: w.id, settings: w.settings ?? {} }),
    settings: [{ key: 'group', label: 'Shows', default: 'dynamic', hint: 'Follow: the feature group picked on the encoder bar.',
      choices: () => [{ value: 'dynamic', label: 'Follow encoder bar' }, ...FEATURE_GROUPS.map((g) => ({ value: g.kind, label: g.name })), { value: 'all', label: 'All groups' }] }] },
  // The old Phasers pool (phasers are presets now): saved views show the All pool there.
  { type: 'phasers', name: 'Presets 21 All', min: POOL_MIN, header: 'tile', color: POOL_COLOR.presets, body: PresetsWindow,
    props: (w) => ({ id: w.id, settings: { ...(w.settings ?? {}), pool: 'all' } }), title: () => 'Presets 21 All' },
  { type: 'phaser-editor', name: 'Phaser editor', min: { w: 6, h: 4 }, body: PhaserEditor,
    props: (w) => ({ settings: w.settings ?? {} }),
    settings: [{ key: 'pool', label: 'Phaser presets', default: true, choices: () => [{ value: true, label: 'Show' }, { value: false, label: 'Hide' }] }] },
  { type: 'shapes', name: 'Shapes', min: POOL_MIN, header: 'tile', color: POOL_COLOR.presets, body: ShapesPool },
  { type: 'shape-editor', name: 'Shape editor', min: { w: 3, h: 3 }, body: ShapeEditor },
  pool('sequences', 'Sequences', 'sequences'),
  pool('views', 'Views', 'views'),
  // MA3 Layouts pool: tap = show that layout in this screen's Layout views.
  pool('layouts', 'Layouts', 'layouts'),
  { type: 'macros', name: 'Macros', min: POOL_MIN, header: 'tile', color: POOL_COLOR.macros, body: MacrosWindow,
    props: (w) => ({ settings: w.settings ?? {} }), settings: [COLUMNS, EMPTY] },
  { type: 'playbacks', name: 'Playbacks', min: { w: 2, h: 1 }, body: Playbacks,
    title: (w, show) => { const c = pickSurface(show, w.settings?.surface ?? w.settings?.controller); return c ? `Playbacks · ${c.number} ${c.name}` : 'Playbacks'; }, bar: PlaybacksBar,
    props: (w) => ({ id: w.id, settings: w.settings ?? {} }),
    // A surface from Menu > Surfaces, drawn in its shape.
    settings: [
      { key: 'surface', objects: true, label: 'Surface', default: '', choices: (show) => [
        { value: '', label: 'Ask (pick in the window)' },
        ...readControllers(show).map((c) => ({ value: c.id, label: `${c.number} ${c.name}` }))] },
      { key: 'display', label: 'Display', default: 'auto', choices: () => [{ value: 'auto', label: 'Auto (controls when they fit)' }, { value: 'controls', label: 'Faders, knobs and keys' }, { value: 'labels', label: 'Labels only (slim)' }, { value: 'info', label: 'Display only (no keys or knobs)' }] },
      { key: 'master', label: 'Grand master', default: true, choices: () => [{ value: true, label: 'Show (wide windows)' }, { value: false, label: 'Hide' }] },
    ] },
  { type: 'button-executors', name: 'Button executors', min: { w: 2, h: 2 }, body: ButtonExecutors,
    props: (w) => ({ settings: w.settings ?? {} }),
    settings: [
      { key: 'page', objects: true, label: 'Page', default: 'follow',
        choices: (show) => {
          const top = Math.max(10, ...(show?.pages ?? []).map((p) => p.number), ...(show?.executors ?? []).map((e) => e.page));
          return [{ value: 'follow', label: 'Follows current page' },
            ...Array.from({ length: top }, (_, i) => ({ value: i + 1, label: `Page ${i + 1}${show?.pages?.find((p) => p.number === i + 1)?.name ? ' ' + show!.pages!.find((p) => p.number === i + 1)!.name : ''}` }))];
        } },
      // The row the window starts at (rows of the button grid, so columns
      // stay fixed); two windows can show different rows of buttons.
      { key: 'first', objects: true, label: 'First executor', default: 'auto',
        choices: (show) => {
          const g = gridWidth(show?.input), f = ringFirst(show?.input);
          return [{ value: 'auto', label: `${f} (first of the ring surface)` },
            ...Array.from({ length: Math.ceil(99 / g) }, (_, i) => f + i * g).map((n) => ({ value: n, label: `${n} (row ${Math.round((n - f) / g) + 1})` }))];
        } },
      // Rows in the window's bank (columns = the button grid width), MA3 fixed layout.
      { key: 'rows', label: 'Rows', default: 4,
        choices: () => [1, 2, 3, 4, 5, 6, 8, 10, 12, 16].map((n) => ({ value: n, label: String(n) })) },
      // Wide enough for a row of the button grid, the window draws every ring;
      // narrower, it shows this ring's buttons (laid out like the pads).
      { key: 'ring', objects: true, label: 'Controller ring', default: 'first',
        choices: (show) => [{ value: 'first', label: 'First ring' }, ...(rings(show).length > 1 ? rings(show) : []).map((r) => ({ value: r.device, label: `${r.tag} · ${r.device}` })), { value: 'none', label: 'None' }] },
      EMPTY,
      { key: 'label', label: 'Label', default: 'full', choices: () => [{ value: 'full', label: 'Number, name and key' }, { value: 'name', label: 'Name only' }] },
    ],
    title: (w, show) => {
      const p = w.settings?.page;
      if (typeof p !== 'number') return 'Button executors';
      const n = show?.pages?.find((x) => x.number === p)?.name;
      return `Button executors · page ${p}${n ? ' ' + n : ''}`;
    } },
  { type: 'pages', name: 'Pages', min: POOL_MIN, header: 'tile', color: POOL_COLOR.pages, body: PagesPool },
  { type: 'running-playbacks', name: 'Running playbacks', min: { w: 3, h: 2 }, body: RunningPlaybacks },
  { type: 'masters', name: 'Masters', min: { w: 3, h: 3 }, body: Masters },
  { type: 'executor-config', name: 'Executor config', min: { w: 3, h: 3 }, body: ExecutorConfig,
    title: (_w, show) => {
      const e = show?.executors.find((x) => x.id === ui.selectedExecutor);
      return e && show ? `Executor ${e.page}.${e.slot} ${execName(show, e)}` : 'Executor config';
    } },
  { type: 'encoder-bar', name: 'Encoder bar', min: { w: 8, h: 2 }, body: EncoderBar, props: () => ({ inWindow: true }) },
  { type: 'align-bar', name: 'Align bar', min: { w: 4, h: 1, cells: 8 }, body: AlignBarWindow },
  { type: 'command-keys', name: 'Command keys', min: KEYPAD_MIN, body: CommandKeysWindow, panel: SmallKeysPicker,
    // With chosen keys the window may be a single cell; one row high has no title bar.
    minOf: (w) => (w.settings?.mode === 'own' ? { w: 1, h: 1 } : KEYPAD_MIN),
    sideBar: (w) => w.settings?.mode === 'own' && (w.h === 1 || w.settings?.titleBar === false),
    props: (w) => ({ settings: w.settings ?? {} }) },
  { type: 'history', name: 'Command line history', min: { w: 2, h: 2 }, body: History },
  // MA3 Special Dialog > Color: HSB field, faders, gels, wheel slots. Also the
  // encoder bar Picker key (pop-up). Canvas "Pult: Color picker".
  { type: 'color-picker', name: 'Color picker', min: { w: 3, h: 3 }, body: ColorPicker, bar: ColorPickerBar,
    props: (w) => ({ mode: w.settings?.mode ?? 'hsb' }),
    settings: [{ key: 'mode', label: 'Mode', default: 'hsb',
      choices: () => [{ value: 'hsb', label: 'HSB' }, { value: 'fader', label: 'Fader' }, { value: 'gels', label: 'Gels' }, { value: 'wheels', label: 'Wheels' }] }] },
  // MA3 Help window (Add Window > More > Help): the user manual.
  { type: 'help', name: 'Help (manual)', min: { w: 4, h: 3 }, body: Help, title: () => 'Help' },
  // MA3 3D Viewer: the rig live, Setup places fixtures and stage objects. `cam` = the window's own view.
  { type: 'stage-3d', name: '3D', min: { w: 3, h: 2 }, body: Stage3d,
    props: (w) => ({ id: w.id, settings: w.settings ?? {} }),
    // MA3 3D Viewer settings: tabs Rendering, Label and Misc.
    settings: [
      { key: 'beam', label: 'Beam', section: 'Rendering', default: 100, hint: 'Light in the haze.', slider: { min: 0, max: 200 }, choices: () => [] },
      { key: 'spot', label: 'Spot', section: 'Rendering', default: 100, hint: 'Light on floors, walls and fixtures.', slider: { min: 0, max: 200 }, choices: () => [] },
      { key: 'ambient', label: 'Ambient', section: 'Rendering', default: 30, hint: 'Room light. Setup always has it on.', slider: { min: 0, max: 100 }, choices: () => [] },
      { key: 'fps', label: 'Pictures a second', section: 'Rendering', default: 0, hint: '30 is easier on a small computer.',
        choices: () => [{ value: 0, label: 'As fast as the screen' }, { value: 30, label: '30' }] },
      { key: 'labels', label: 'Labels', section: 'Label', default: 'off', hint: 'Setup shows them all.',
        choices: () => [{ value: 'off', label: 'Off' }, { value: 'selected', label: 'Selected' }, { value: 'all', label: 'All' }] },
      { key: 'label', label: 'Text', section: 'Label', default: 'id',
        choices: () => [{ value: 'id', label: 'ID' }, { value: 'name', label: 'Name' }, { value: 'both', label: 'ID + name' }] },
      { key: 'grid', label: 'Grid', section: 'Misc', default: false, hint: '1 m squares on the floor. Setup always shows it.',
        choices: () => [{ value: false, label: 'Off' }, { value: true, label: 'On' }] },
      { key: 'lines', label: 'Direction lines', section: 'Misc', default: 'off', hint: 'Where fixtures point, also at dimmer 0.',
        choices: () => [{ value: 'off', label: 'Off' }, { value: 'selected', label: 'Selected' }, { value: 'all', label: 'All' }] },
      { key: 'preview', label: 'Follow Preview', section: 'Misc', default: false, hint: 'In Blind and Preview: show that, not the stage.',
        choices: () => [{ value: false, label: 'Off' }, { value: true, label: 'On' }] }] },
  { type: 'clock', name: 'Clock', min: { w: 2, h: 1 }, body: Clock },
  // Pult addition: the DJ's Pro DJ Link players, as linkscope sees them.
  { type: 'decks', name: 'DJ decks', min: { w: 3, h: 2 }, body: Decks, panel: DecksSettings,
    props: (w) => ({ mode: w.settings?.mode ?? 'all', wave: w.settings?.wave ?? 'both' }),
    settings: [{ key: 'mode', label: 'Show', default: 'all',
      choices: () => [{ value: 'all', label: 'All decks' }, { value: 'single', label: 'Single deck' }] },
    { key: 'wave', label: 'Waveform', default: 'both',
      choices: () => [{ value: 'both', label: 'Scrolling + overview' }, { value: 'overview', label: 'Overview only' }] }] },
];

// Pult addition (Moriz, 12 Dec): any pool can show its objects as a list, one per row, with columns.
const DISPLAY: SettingDef = { key: 'display', label: 'Display', default: 'tiles',
  choices: () => [{ value: 'tiles', label: 'Tiles' }, { value: 'list', label: 'List' }] };
// MA3 pool window setting First Index: the window starts at this object number (Sequences from 41).
const FIRST_INDEX: SettingDef = { key: 'firstIndex', label: 'First index', default: 1, number: { min: 1, max: 9999 },
  hint: 'The pool starts at this number. Search still finds every object.',
  choices: () => [] };
// MA3 pool window setting Default Pool Action: what a tap on a tile does with an empty command line.
const poolAction = (t: WindowType): SettingDef[] => {
  const a = poolActions(t);
  return a.length ? [{ key: 'action', label: 'Pool action', default: a[0], hint: 'What a tap on a tile does when nothing is typed.',
    choices: () => a.map((x) => ({ value: x, label: actionLabel(t, x) })) }] : [];
};
for (const d of WINDOWS) if (d.header === 'tile' && d.type !== 'features') d.settings = [...poolAction(d.type), DISPLAY, FIRST_INDEX, ...(d.settings ?? [])];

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

// ---- Add window dialog, tabs and sections as on MA3 (grandMA3 2.x Add Window),
// except: MA3's Data Pools and Pools are one Pools tab, and no Common tab
// (it only repeated windows of the other tabs; Moriz, 28 Dec).
// Within a tab: MA3's own order where MA3 has the window, Pult's additions after.
// `ma3`: MA3's name for it when ours differs (the Filter field finds it too);
// `pult`: no MA3 window like it. Windows left out stay only for saved views
// (old Phasers pool; Button executors = Playbacks on a button surface now;
// Executor config = the Executor settings pop-up).
export interface PickEntry { type: WindowType; label?: string; settings?: WindowSettings; ma3?: string; pult?: boolean;
  /** Name in the All tab when the tab's label needs its tab to make sense. */ allLabel?: string }
export interface PickSection { name?: string; items: PickEntry[] }
export const PICK_TABS = ['Pools', 'Presets', 'Tools', 'More', 'All'] as const;
export type PickTab = (typeof PICK_TABS)[number];

const SPECIAL = 'Special Dialog';
export const PICKER: Record<Exclude<PickTab, 'All'>, PickSection[]> = {
  // MA3 splits Data Pools and Pools; one Pools tab here (Moriz, 14 Dec), A–Z.
  'Pools': [{ name: 'Pools', items: [
    { type: 'appearances' }, { type: 'groups' }, { type: 'layouts' }, { type: 'macros' }, { type: 'matricks-pool', label: 'MAtricks', allLabel: 'MAtricks pool' }, { type: 'pages' }, { type: 'sequences' }, { type: 'views' },
  ] }, { name: 'Phasers', items: [
    { type: 'shapes', pult: true },
  ] }],
  'Presets': [{ items: [
    { type: 'presets', label: 'Dynamic', settings: { pool: 'dynamic' }, allLabel: 'Presets Dynamic' },
    ...[...PRESET_POOLS].sort((a, b) => (a.kind === 'all' ? -1 : b.kind === 'all' ? 1 : a.pool - b.pool))
      // The All pool is MA3's 21; just "All" here (Moriz).
      .map((x): PickEntry => { const l = x.kind === 'all' ? x.name : `${x.pool} ${x.name}`; return { type: 'presets', label: l, settings: { pool: x.kind }, allLabel: `Presets ${l}` }; }),
  ] }],
  'Tools': [
    { name: 'Sheets', items: [{ type: 'fixture-sheet' }, { type: 'sequence-sheet' }, { type: 'track-sheet', pult: true }] },
    { name: 'Programmer Tools', items: [{ type: 'selection-grid' }, { type: 'color-picker', ma3: SPECIAL }, { type: 'features', ma3: 'sMArt' }] },
    { name: 'Viewers and Editors', items: [{ type: 'stage-3d', ma3: '3D Viewer' }, { type: 'clock', ma3: 'Clock Viewer' }, { type: 'layout', ma3: 'Layout Viewer' },
      { type: 'matricks', ma3: 'MAtricks Editor' }, { type: 'phaser-editor' }, { type: 'shape-editor', pult: true }] },
  ],
  'More': [
    { name: 'Bars', items: [{ type: 'align-bar' }, { type: 'encoder-bar' }, { type: 'command-keys', pult: true }] },
    { name: 'Playback', items: [{ type: 'masters', ma3: 'Custom Master Section' }, { type: 'running-playbacks' }, { type: 'playbacks' }, { type: 'decks', pult: true }] },
    { name: 'Info and System', items: [{ type: 'history' }, { type: 'help', label: 'Help' }] },
  ],
};

/** Every pickable window once, A–Z (the All tab). */
export const pickAll = (): PickEntry[] => {
  const seen = new Map<string, PickEntry>();
  for (const secs of Object.values(PICKER)) for (const sec of secs) for (const e of sec.items) {
    const key = e.type + JSON.stringify(e.settings ?? {});
    if (!seen.has(key)) seen.set(key, e.allLabel ? { ...e, label: e.allLabel } : e);
  }
  return [...seen.values()].sort((a, b) => pickLabel(a).localeCompare(pickLabel(b), undefined, { numeric: true }));
};
export const pickLabel = (e: PickEntry) => e.label ?? windowDef(e.type)?.name ?? e.type;

/** How many columns each section gets: one each, spare ones to the section with the longest columns. */
export function pickColumns(secs: PickSection[], cols: number): number[] {
  const out = secs.map(() => 1);
  const len = (i: number) => secs[i].items.length / out[i];
  for (let n = secs.length; n < cols; n++) out[out.reduce((best, _, i) => (len(i) > len(best) ? i : best), 0)]++;
  return out;
}
