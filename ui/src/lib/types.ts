import type { Appearance } from './appearance';
import type { PoolAction } from './poolAction';
// Mirrors the engine's JSON (pult-core serde shapes). Keep in step with
// crates/pult-core/src/model.rs and state.rs.

/** 301 = fixture, "301.3" = cell 3 of fixture 301 (see lib/fixtureId.ts). */
export type FixtureId = number | string;
export type AttributeValues = Record<string, number>;

/** `cell`: 0 or missing = the fixture itself, 1.. = cell (sub-fixture). */
/** A named part of a channel's range (wheel slot, strobe); from/to 0..1.
 *  `image`: the slot's picture (gobo) as a data URL, from the fixture file. */
export interface ChannelRange { from: number; to: number; name: string; color?: string; image?: string }
export interface ChannelDef {
  attribute: string; offset: number; fine?: number; default: number; cell?: number;
  ranges?: ChannelRange[];
  /** Pan/Tilt span in degrees: value 0 → [0], 1 → [1]. */
  physical?: [number, number];
}
export interface Mode {
  name: string; footprint: number; channels: ChannelDef[]; virtual_dimmer?: boolean;
  /** MA3 DMXModes "DMX Curve": curve id per attribute for every fixture of this mode. */
  dmx_curves?: Record<string, number>;
}
/** Size and light for the 3D window: metres, degrees, lumens. */
export interface FixtureLook { /** Width, depth, height. */ body: [number, number, number]; lens: number; beam: number; /** Beam angle at Zoom 0 and 1. */ zoom?: [number, number]; lumens: number }
export interface FixtureType { id: string; manufacturer: string; name: string; modes: Mode[]; look?: FixtureLook }
/** Floor, riser or wall of the 3D window; position = its centre. */
export interface StageObject { id: number; name: string; position: [number, number, number]; rotation?: [number, number, number]; /** Width, depth, height. */ size: [number, number, number] }
export interface DmxAddress { universe: number; address: number }
export interface Fixture {
  /** Always a plain number: cells are not fixtures of their own. */
  id: number; name: string; fixture_type: string; mode: string;
  patch: DmxAddress | null;
  /** MA3 Pos / Rot, metres and degrees: x to stage left, y upstage, z up. No position = not in the 3D window. */
  position?: [number, number, number]; rotation?: [number, number, number];
  invert_pan?: boolean; invert_tilt?: boolean;
  /** Cells patched the other way round: cell 1 goes out on the last cell's channels (output only). */
  reverse_cells?: boolean;
  /** MA3 Parameter List "DMX Curve": own curve id per attribute, over the type's. */
  dmx_curves?: Record<string, number>;
  /** MA3 Store Default: own default values per unit (key = cell, 0 = main unit). */
  defaults?: Record<string, Record<string, number>>;
  /** MA3 Parameter List "Default Preset": the preset a stored default came from (same keys). */
  default_presets?: Record<string, Record<string, number>>;
}
export interface Group { id: number; name: string; fixtures: FixtureId[]; /** Selection grid cell per fixture ([x, y] or [x, y, z]); missing = one row. */ grid?: [number, number, number?][]; /** MA3 Appearance (pool number). */ appearance?: number | null; }
export type PresetKind = 'dimmer' | 'position' | 'gobo' | 'color' | 'beam' | 'focus' | 'control' | 'all';
export interface Preset {
  id: number; name: string; kind: PresetKind; /** MA3 Appearance (pool number). */ appearance?: number | null;
  /** Number inside its pool (Preset 4.11 → 11); the id when missing. */
  number?: number;
  /** The values, in steps (MA3): one step = static, more = a phaser. A value in one step only is
   * fixed, in more it moves (lib/presetSteps.ts). Never relative mode: offsets are in `relative`. */
  content: Phaser;
  /** MA3 preset mode: how a Store or Update without a typed option writes into it. Missing = selective. */
  mode?: 'selective' | 'global' | 'universal';
  /** Phaser presets: the spread at Store (MA3 keeps each fixture's phase). slots = [slot, slots] per fixture, phase = Change Phase degrees, matricks = Blocks/Groups/Wings/Shuffle for fixtures it does not know. */
  spread?: { slots?: Record<string, [number, number]>; phase?: Record<string, number>; matricks?: Record<string, unknown> } | null;
  /** The MAtricks it plays with: fade and delay over the fixtures, a phaser's places. */
  matricks?: Matricks | null;
  /** Takes its values from this preset (id) and follows its changes. */
  follows?: number | null;
  /** Single values that come from other presets (MA3 embedded), kept up to date by the engine. */
  embeds?: PresetEmbed[];
  /** Points the values run through over the fixtures (MA3 MAgic, lib/presetRange.ts). While on, `content` holds the first point's. */
  range?: PresetRange | null;
  /** What a tap on its tile does (Pool action), instead of the window's. */
  action?: string | null;
  /** MA3 Lock: it can be called, not changed. */
  lock?: boolean;
}
/** `attributes` on one level come from preset `from`: `fixture`'s value there. */
export interface PresetEmbed { from: number; level: 'shared' | { type: string } | { fixture: FixtureId }; fixture: FixtureId; attributes: string[] }
export interface PresetRange { on: boolean; points: RangePoint[] }
/** One point: `step` holds its values; feature groups in `from` are a preset's (id), kept up to date by the engine. */
export interface RangePoint { from?: Partial<Record<PresetKind, number>>; step: PhaserStep }
export interface PhaserStep {
  /** Values in the phaser's own layer (relative if the phaser's mode is). */
  values: AttributeValues;
  /** MA3 relative layer: offsets added on top in the same step. */
  relative?: AttributeValues;
  /** This step's width in beats (MA3 Width, 1 = 100 %); missing = the phaser's. Transition overrides the phaser's. */
  width?: number | null; transition?: number | null;
  /** MA3 Width per attribute: this attribute's own step width (beats), over the step's; set by moving one attribute's step in time with the others unticked. */
  widths?: Record<string, number>;
  /** MA3 Accel / Decel (proportional): -1 = eased (default), 0 = linear, 2 = abrupt. */
  accel?: number; decel?: number;
  /** Accel / Decel per attribute, over the step's (a circle eases Pan and Tilt apart). */
  ease?: Record<string, [number, number]>;
  /** MA3 Free spline per attribute: [out, in] handle offsets in value units (not tied to the step values), absolute / own layer; over ease. */
  free?: Record<string, [number, number]>;
  /** Free spline handles of the relative layer. */
  free_rel?: Record<string, [number, number]>;
  /** Per-step values set here, which win over a linked shape. */
  own?: StepField[];
  /** MA3 programmer steps: absolute values per unit ("301", "301.2"), over `values` (a fan in step 2 stays a fan). */
  fixtures?: Record<string, AttributeValues>;
  /** MA3 Global data: absolute values per fixture type, between `fixtures` and `values`. */
  types?: Record<string, AttributeValues>;
}
export type StepField = 'width' | 'transition' | 'accel' | 'decel';
/** MA3 Shape step: how values move into the next step. Width in beats. */
export interface ShapeStep {
  width: number; transition: number; accel: number; decel: number;
  /** Offset per attribute around where the fixtures stand, for a shape that brings its own movement (Circle); missing = curve only. */
  values?: Record<string, number>;
  /** Accel / Decel per attribute that go with `values`. */
  ease?: Record<string, [number, number]>;
}
/** MA3 Shape (pool object). Optional parts are copied into a phaser when it links. */
export interface Shape {
  id: number; name: string; steps: ShapeStep[];
  attributes?: string[]; bpm?: number | null; phase?: [number, number] | null; measure?: number | null;
  nshot?: number | null; direction?: PhaserDirection | null;
  /** Each attribute eased like a sine through its step values (Circle P/T). */
  sine?: boolean;
  /** Calling it rolls new step values each time (Random). */
  random?: boolean;
  /** MA3 Lock: no changes until unlocked (the standard shapes). */
  lock?: boolean;
}
/** MA3 phaser Direction. */
export type PhaserDirection = 'forward' | 'backward' | 'alternate';
/** Own speed and phase of one attribute (MA3 phaser layers). */
export interface AttrLayer { bpm?: number; phase_from?: number; phase_to?: number }
export interface Phaser {
  id: number; name: string; steps: PhaserStep[];
  /** Programmer only: cooked from this phaser preset (MA3); Update writes it back there. */
  from_preset?: number;
  mode?: 'absolute' | 'relative';
  bpm: number; phase_from?: number; phase_to?: number;
  /** Width in beats per step (1 = 100 %). */
  width?: number; transition?: number;
  /** MA3 Measure: beats in one cycle; missing = the widths added. */
  measure?: number | null;
  /** MA3 Sync; missing = on. Off: starts at step 1 when applied. */
  sync?: boolean;
  /** MA3 NShot: cycles to run, then stop (null/missing = loop). Stay keeps the last values. */
  nshot?: number | null; stay?: boolean;
  direction?: PhaserDirection;
  /** MA3 Shape this phaser is linked to (pool id). */
  shape?: number | null;
  layers?: Record<string, AttrLayer>;
  /** Timing format; 2 = beats. Phasers made in the UI must send 2. */
  timing?: number;
  speed_master?: number | null;
  size?: number; wings?: number; blocks?: number;
  /** What it does when it stops; missing = fade. */
  on_stop?: OnStop;
  /** Fade-out seconds for on_stop fade where no cue fade applies; missing = 1. */
  stop_fade?: number;
}
export type OnStop = 'fade' | 'snap' | 'finish';
export type Target = { group: number } | { fixtures: FixtureId[] };
export type LineContent = { values: AttributeValues } | { preset: number } | { phaser: Phaser } | { release: string[] };
/** Individual fade / delay of one fixture on a line (Fade / Delay layers). */
export interface FixtureTiming { fade?: number; delay?: number }
export interface CueLine {
  target: Target; content: LineContent; fade?: number; delay?: number;
  /** Per fixture (key = fixture id as text). */
  timing?: Record<string, FixtureTiming>;
  /** Phaser lines: [slot, slots] per fixture from MAtricks / selection grid. */
  spread?: Record<string, [number, number]>;
  /** MA3 Change Phase: per-fixture phase in degrees, over the spread. */
  phase?: Record<string, number>;
  /** MA3 recipe MAtricks, applied live over the target (pult-core recipe.rs). */
  matricks?: LineMatricks;
  /** A MAtricks pool object the line follows live instead of `matricks`. */
  matricks_pool?: number;
  /** What a group or preset line was cooked into (pult-core cook.rs): the fixtures it plays and their grid. */
  cooked?: { from: { target: Target }; fixtures: FixtureId[]; grid?: [number, number, number?][] };
}
/** Line MAtricks: the MAtricks (X Block/Group/Wings/Shuffle) plus fade / delay fans [from, to]. */
export type LineMatricks = Partial<Matricks> & { fade?: [number, number] | null; delay?: [number, number] | null };
export type Trigger = { kind: 'go' } | { kind: 'follow' } | { kind: 'wait'; seconds: number };
export interface Cue {
  /** Stable id within the sequence (survives renumbering); 0 = not assigned yet. */
  id?: number;
  number: number; name: string; fade: number; delay: number; /** MA3 Appearance (pool number). */ appearance?: number | null;
  /** MA3 Out Fade / Out Delay (intensity going down); missing = same as fade / delay. */
  out_fade?: number | null; out_delay?: number | null;
  trigger: Trigger; lines: CueLine[]; note?: string;
  /** MA3 Assert: tracked values are sent again on a Go into the cue; missing = none. */
  assert?: 'none' | 'assert' | 'x_assert';
  /** MA3 cue Release: nothing tracks into the cue. */
  release?: boolean;
  /** MA3 Tracking Distance: last cue number its values track to. */
  track_until?: number | null;
  /** MA3 Break: feature groups that changes stored earlier can't reach ([] = all); missing = no break. */
  break?: PresetKind[] | null }
export interface Sequence {
  id: number; name: string; cues: Cue[]; tracking: boolean; wrap: boolean; /** MA3 Appearance (pool number). */ appearance?: number | null;
  off_fade: number; auto_start: boolean; auto_stop: boolean;
  /** Missing = normal. */
  priority?: Priority;
  /** Move in black; missing = off. */
  mib?: boolean;
  /** MA3 Speed Master setting (1-16); missing = individual speed (Speed fader). */
  speed_master?: number;
  /** MA3 Rate Master setting (1-16); missing = individual rate. */
  rate_master?: number;
  /** Exclusive group (1-16): a Go here turns the others in the group off. Missing = none. */
  exclusive_group?: number;
  /** MA3 Off when Overridden: turns itself off once others have taken everything it controls. */
  off_when_overridden?: boolean;
  /** MA3 OffCue trigger: Follow / Wait turn the sequence off after its last cue (absent = Go, only Off). */
  off_trigger?: Trigger;
  /** MA3 Restart Mode: where the sequence starts again after Off (missing = first). */
  restart?: 'first' | 'current' | 'next';
}
export type Priority = 'lowest' | 'low' | 'normal' | 'high' | 'highest';
export type Assignment =
  | { sequence: number } | { group_master: number } | { speed_master: number } | 'grand_master' | 'rate_master' | 'empty';
export type FaderFunction = 'master' | 'crossfade' | 'temp' | 'rate' | 'speed';
export type KeyFunction = 'go' | 'go_back' | 'flash' | 'temp' | 'toggle' | 'swap' | 'top' | 'pause' | 'off' | 'select' | 'select_executor' | 'solo' | 'learn' | 'half_speed' | 'double_speed' | 'link' | 'speed1' | 'speed_x1' | 'rate1' | 'black' | 'load' | 'goto' | 'empty';
export interface Executor { id: number; page: number; slot: number; assignment: Assignment; fader: FaderFunction; keys?: KeyFunction[]; /** MA3 Fix: shown at its slot on every page. */ fixed?: boolean;
  /** Turning its encoder / screen knob (MA3 encoder left / right), and with its key held. */ turns?: Turns;
  /** Pult: where the fader goes when let go (touch faders, motor faders that report touch). Missing = stay. */ release?: FaderRelease;
  /** Pult: share of a hardware fader's travel that goes from 0 to full. Missing = 1 (all). */ travel?: number }
export type FaderRelease = 'stay' | 'middle' | 'zero' | 'double_tap';
export type TurnAction = { kind: 'value' } | { kind: 'keys'; left: KeyFunction; right: KeyFunction };
export interface Turns { turn?: TurnAction; hold?: TurnAction | null }
/** A named executor page (MA3 Page pool). */
export interface Page { number: number; name: string; /** MA3 Appearance (pool number). */ appearance?: number | null; }
export interface ArtNetRoute { universe: number; port_address: number; destination: string; enabled?: boolean }
export interface SacnRoute { universe: number; sacn_universe: number; destination?: string; priority: number; enabled?: boolean }
export interface Show {
  format_version: number; name: string;
  fixture_types: FixtureType[]; fixtures: Fixture[]; groups: Group[]; presets: Preset[];
  /** MA3 Shapes pool. */
  shapes?: Shape[];
  /** MA3 MAtricks pool. */
  matricks?: { id: number; name: string; matricks: Matricks; appearance?: number | null }[];
  /** MA3 Appearances pool. */
  appearances?: Appearance[];
  /** Floor, risers and walls of the 3D window. */
  stage?: StageObject[];
  /** MA3 Patch > DMX Curves (see lib/dmxCurve.ts). */
  dmx_curves?: DmxCurve[];
  sequences: Sequence[]; executors: Executor[];
  /** Page names; a page also exists when executors sit on it. */
  pages?: Page[];
  output: {
    artnet: ArtNetRoute[]; sacn?: SacnRoute[];
    /** Labels of nodes by address ("Multicast" for sACN without one). */
    node_labels?: Record<string, string>;
    /** Missing = true. */
    artnet_enabled?: boolean; sacn_enabled?: boolean;
    /** Local IPv4 to send from; missing = OS default. */
    interface?: string;
    sacn_source_name?: string;
    /** Listen on UDP 6454 and answer ArtPoll; missing = off. */
    artpoll_reply?: boolean;
  };
  /** Controller bindings and DMX input. */
  input?: InputConfig;
  /** Console settings saved with the show (set_ui). */
  ui?: Record<string, unknown>;
}

// Controller input (pult-core input.rs).
export type InputControl =
  | { type: 'cc'; channel: number; number: number } | { type: 'note'; channel: number; number: number }
  | { type: 'pitch_bend'; channel: number } | { type: 'dmx'; universe: number; channel: number }
  | { type: 'button'; index: number } | { type: 'axis'; index: number };
export type InputTarget =
  | { kind: 'executor_fader'; slot: number; page?: number } | { kind: 'executor_key'; slot: number; key: number; page?: number }
  | { kind: 'encoder'; index: number } | { kind: 'key'; key: string }
  | { kind: 'grand_master' } | { kind: 'page_next' } | { kind: 'page_prev' } | { kind: 'page'; page: number } | { kind: 'blackout' }
  | { kind: 'executor_knob'; slot: number; func: 'speed' | 'rate'; page?: number }
  | { kind: 'ring_pad'; index: number } | { kind: 'ring_fader'; index: number } | { kind: 'ring_move'; cols?: number; rows?: number } | { kind: 'pads_mode' } | { kind: 'encoders_mode' } | { kind: 'nothing' };
export type InputMode = 'auto' | 'relative_twos' | 'relative_signed' | 'relative_offset' | 'rate' | 'toggle';
export interface Binding { device: string; control: InputControl; target: InputTarget; mode?: InputMode; feedback?: boolean; name?: string; /** Touch-sensitive fader: its touch message (executor On release). */ touch?: InputControl; /** Made by a controller (Menu > Surfaces); re-applying it replaces these. */ surface?: string; /** Section colour [r, g, b] (lights). */ color?: [number, number, number]; /** Learned travel [lo, hi] of a fader / knob. */ range?: [number, number]; /** How its LED ring is reached; none = the profile's (Auto). */ ring?: RingOut; /** What it does while Encoders mode is on (an encoder bar encoder). */ alt?: InputTarget }
/** How Pult talks to an encoder's LED ring (what it shows follows the executor function). */
export type RingOut = 'none' | 'value' | 'mackie';
/** A device's ring: the box of button executors its pads play. */
export interface Ring { device: string; area?: 'buttons' | 'faders'; origin: number; cols: number; rows: number; faders?: number; color?: string }
export interface InputConfig { bindings: Binding[]; artnet_in?: boolean; sacn_in?: boolean; sacn_in_universes?: number[]; rings?: Ring[]; button_grid?: number; /** First executor of the surface the rings move on (the Buttons surface). */ ring_first?: number; /** Controller rings off: pads play their own bindings. */ rings_off?: boolean }
export interface Learned { device: string; control: InputControl; label: string; name: string | null; detected: 'button' | 'fader' | 'encoder' | 'stick'; mode: InputMode;
  /** The mode is certain (an endless encoder was turned both ways). Older engines don't say. */
  settled?: boolean; min: number; max: number }
export interface InputDevice {
  name: string; kind: 'midi' | 'hid' | 'dmx' | 'gamepad'; online: boolean; output: boolean;
  profile: { id: string; name: string; adds: string } | null; bindings: number; last_seen: number | null;
}
export interface InputState { learning: boolean; learned: Learned | null; devices: InputDevice[]; feedback: boolean[]; error: string | null; ring_on?: string[];
  /** Controls that moved lately: last value (0..1) and seconds ago. */
  hw?: { device: string; control: InputControl; value: number; ago: number }[] }

export type SelectionSource = { group: number } | { fixture: FixtureId };
export interface Programmer {
  selection: FixtureId[];
  /** A value was given since the last selection: the next one starts fresh. */
  fresh?: boolean;
  selection_group: number | null;
  sources?: SelectionSource[];
  /** Next/Prev stepping: only this MAtricks step of `selection` is active. */
  step?: number | null;
  /** MA3 grid cursor [x, y] or [x, y, z], the far corner of a grid area, and Move Grid Cursor. */
  cursor?: [number, number, number?];
  cursor_to?: [number, number, number?];
  cursor_mode?: 'append_x' | 'new_line' | 'none';
  /** Selections Down came from (Up goes back). */
  up?: unknown[];
  matricks?: Matricks;
  lines: CueLine[];
  values: Record<string, AttributeValues>;
  inactive_lines?: CueLine[];
  inactive_values?: Record<string, AttributeValues>;
  /** Individual fade / delay per fixture (Fade / Delay layers). */
  timing?: Record<string, FixtureTiming>;
  /** MA3 step bar: the step encoders write (0 = step 1); `all_steps` = All. */
  phaser_step?: number;
  /** Engine seconds each programmer phaser started, by line key ("p<id>", preset "s<id>"). */
  phaser_started?: Record<string, number>;
  all_steps?: boolean;
  /** MA3 Sync off: new programmer phasers start at step 1. */
  sync_off?: boolean;
  /** MA3 Single Step: programmer phasers stand on the step bar's step. */
  single_step?: boolean;
  /** Encoder bar feature group (name) and dynamic preset pool, shared by every screen. */
  feature?: string;
  preset_pool?: string;
}
/** `<` rise, `>` fall, `><` edges, `<>` centre. */
export type Align = 'off' | 'fan' | 'rise' | 'fall' | 'edges' | 'centre';
/** MA3 AlignTransition: how Align spaces the values. */
export type AlignTransition = 'linear' | 'sinus' | 'slow' | 'fast';
/** MA3 MAtricks, one axis (XBlock, XGroup, ... and the X layers). 0 or 1 = off; `shuffle` is a seed, 0 = off. */
export interface MatricksAxis {
  block: number; group: number; wings: number;
  /** Fold the axis into lines of this many (MA3 XWidth; old Interleave). */
  width: number;
  shuffle: number; shift: number;
  /** Stored, no effect yet. */
  invert: boolean;
  /** Y / Z Next-Prev step (X steps are the programmer's). */
  step?: number | null;
  /** Layers [from, to] spread along the axis: seconds, seconds, BPM, degrees. */
  fade?: [number, number] | null; delay?: [number, number] | null; speed?: [number, number] | null; phase?: [number, number] | null;
}
export type MatricksLayer = 'fade' | 'delay' | 'speed' | 'phase';
export interface Matricks {
  /** MA3 Active: off keeps the settings, the selection acts plain. */
  active: boolean;
  x: MatricksAxis; y: MatricksAxis; z: MatricksAxis;
  shuffle_mode: 'auto' | 'linked' | 'unlinked';
  invert_style: 'pan' | 'tilt' | 'pan_tilt' | 'all';
  transform: 'none' | 'mirror';
  align: Align;
  align_transition: AlignTransition;
}
export const NO_AXIS: MatricksAxis = { block: 0, group: 0, wings: 0, width: 0, shuffle: 0, shift: 0, invert: false };
export const NO_MATRICKS: Matricks = { active: true, x: { ...NO_AXIS }, y: { ...NO_AXIS }, z: { ...NO_AXIS }, shuffle_mode: 'auto', invert_style: 'pan', transform: 'none', align: 'off', align_transition: 'linear' };
/** Any MAtricks JSON (engine, line, older shows with blocks / groups / wings / interleave / axis) as a full Matricks. */
export function toMatricks(v: unknown): Matricks {
  const o = (v ?? {}) as Record<string, any>;
  const ax = (a: unknown): MatricksAxis => ({ ...NO_AXIS, ...((a ?? {}) as Partial<MatricksAxis>) });
  const m: Matricks = {
    active: o.active ?? true, x: ax(o.x), y: ax(o.y), z: ax(o.z),
    shuffle_mode: o.shuffle_mode ?? 'auto', invert_style: o.invert_style ?? 'pan', transform: o.transform ?? 'none', align: o.align ?? 'off', align_transition: o.align_transition ?? 'linear',
  };
  if ((o.blocks ?? 0) > 1 || (o.groups ?? 0) > 1 || (o.wings ?? 0) > 1 || (o.shuffle ?? 0) || (o.interleave ?? 0) > 1) {
    const a = o.axis === 'y' ? m.y : m.x;
    Object.assign(a, { block: o.blocks ?? 0, group: o.groups ?? 0, wings: o.wings ?? 0, shuffle: o.shuffle ?? 0 });
    if ((o.interleave ?? 0) > 1) m.x.width = o.interleave;
  }
  return m;
}

export interface EngineState {
  programmer: Programmer;
  playbacks: Record<string, unknown>;
  faders: Record<string, number>;
  grand_master: number;
  blackout: boolean;
  page: number;
  /** BPM per speed master number 1-16 (Learn or speed_bpm). */
  speed_bpm?: Record<string, number>;
  /** Fader level per speed master number 1-16; missing = 0.5 (normal). */
  speed_levels?: Record<string, number>;
  /** Speed masters whose BPM follows Ableton Link (missing = manual). */
  bpm_source?: Record<string, 'manual' | 'link'>;
  /** Programmer modes (MA3 Blind, Highlight, Freeze, Preview, programmer time). */
  blind?: boolean;
  highlight?: boolean;
  freeze?: boolean;
  preview?: { sequence: number; cue: number } | null;
  programmer_fade?: number;
  /** Strip knobs (Menu > Surfaces): Speed / Rate per sequence id, 0..1, missing = 0.5 (normal). */
  seq_speed?: Record<string, number>;
  seq_rate?: Record<string, number>;
  /** MA3 Load: the cue number each sequence is loaded with (next Go / Flash / Temp starts there). */
  loaded?: Record<string, number>;
}
export interface PlaybackView {
  sequence: number; cue_index: number; cue_number: number; cue_name: string;
  next_cue_number: number | null; next_cue_name: string | null;
  paused: boolean; releasing: boolean; flash: boolean;
  /** Fade speed from rate masters, 1 = normal. */
  rate?: number;
  /** Progress 0-1 while a crossfade fader drives the fade. */
  crossfade?: number | null;
  /** The cue the current one fades from (set while a fade runs). */
  from_cue_number?: number | null;
  priority?: Priority; mib?: boolean;
}
export interface Snapshot {
  time: number;
  show: { name: string; version: number | null; dirty: boolean; rev: number };
  state: EngineState;
  playbacks: PlaybackView[];
  /** MAtricks result: active fixtures in order, fan position 0..1, Next/Prev steps. */
  selection?: { active: FixtureId[]; fan: [FixtureId, number][]; steps: number; grid?: [FixtureId, number, number, number?][];
    /** MAtricks per selected fixture (selection order), per axis X/Y/Z: [unit, units, fan position, wing, group]. */
    places?: [number, number, number, number, number][][];
    /** MAtricks layer values per fixture (fade, delay s; speed BPM; phase °). */
    layers?: Record<string, { fade?: number | null; delay?: number | null; speed?: number | null; phase?: number | null }>; /** Step bar "n / m": programmer phaser steps of the selection. */ phaser_steps?: number;
    /** The active selection's values before Highlight, masters and programmer fades (what encoders show). */ live?: Record<string, Record<string, number>> | null };
  fixtures: Record<string, AttributeValues> | null;
  /** While Blind or Preview is on: what the programmer (and preview cue) would look like. */
  blind_fixtures?: Record<string, AttributeValues> | null;
  /** The same as DMX (3D window: Follow Preview); never sent out. */
  blind_dmx?: Record<string, number[]> | null;
  /** Cues whose cooked lines no longer match their recipes (a group or preset changed), kept as stored. */
  stale_cues?: StaleCue[];
  ask_recook?: boolean;
  dmx: Record<string, number[]>;
  output: {
    frames: number; packets_sent: number; send_errors: number; max_late_ms: number; fps: number;
    interface?: string; interface_error?: string | null; artnet_source_port?: number; sacn_cid?: string;
    /** Output switch: false sends nothing. off_by null while off = station.json could not be read; off_at in Unix seconds. */
    enabled?: boolean; off_by?: 'hand' | null; off_at?: number | null;
    artpoll_listening?: boolean; artpoll_error?: string | null;
    overrides?: { artnet_dest: string | null; interface: string | null; no_sacn: boolean };
  };
  input?: InputState;
  /** Menu > Configure display is open on every screen (pultd display_config, runtime only). */
  display_config?: boolean;
  /** Lock pop-up (pultd lock, runtime only): screens and/or controllers locked. */
  lock?: { screens: boolean; controls: boolean; password?: boolean };
  /** The one screen (pultd client id) that acts on controller keys and encoders (input_claim). */
  input_owner?: number | null;
  /** Screen that gets the command keys (a screen with a command line when the owner has none). */
  input_keys?: number | null;
  /** Devices that may not do everything, by id (Menu > Devices). */
  limited?: Record<string, Rights>;
  /** The Ableton Link session pultd listens to while a speed master follows it. */
  link?: { enabled: boolean; peers: number; tempo: number | null; error: string | null };
}

/** A command as the WebSocket API takes it: `{cmd, ...fields}`. */
export type Command = { cmd: string; [field: string]: unknown };

/** A pool tile on screen. */
export interface Tile { id: number; label: string; /** MA3 appearance drawn on the tile. */ look?: Appearance; state?: 'sel' | 'run' | ''; swatch?: string; /** Holds a phaser (preset tiles). */ phaser?: boolean; /** Keeps MAtricks and fades. */ matricks?: boolean; /** Range preset. */ range?: boolean; /** Takes values from other presets, or gives them (MA3 embedded). */ link?: 'embedded' | 'source' | 'both'; /** Its own Pool action, over the window's. */ action?: PoolAction; /** MA3 preset mode letter, then the other data it holds (U, G, S). */ modes?: { mode: string; data: string }; /** MA3 Lock: drawn with a padlock. */ locked?: boolean; /** Something on it runs (pages): a green dot. */ running?: boolean; /** Extra CSS class. */ cls?: string; /** Pool list display: values for the pool's extra columns (Pool colNames). */ cols?: string[] }

/** MA3 preset pool numbers (Preset 4.11 = pool 4 Color, number 11). */
export const PRESET_POOLS: { kind: PresetKind; pool: number; name: string; short: string }[] = [
  { kind: 'dimmer', pool: 1, name: 'Dimmer', short: 'Dim' }, { kind: 'position', pool: 2, name: 'Position', short: 'Pos' },
  { kind: 'gobo', pool: 3, name: 'Gobo', short: 'Gobo' }, { kind: 'color', pool: 4, name: 'Color', short: 'Col' },
  { kind: 'beam', pool: 5, name: 'Beam', short: 'Beam' }, { kind: 'focus', pool: 6, name: 'Focus', short: 'Foc' },
  { kind: 'control', pool: 7, name: 'Control', short: 'Ctrl' }, { kind: 'all', pool: 21, name: 'All', short: 'All' },
];
export const presetNumber = (p: Preset) => p.number ?? p.id;
export const presetAddress = (p: Preset) => `${PRESET_POOLS.find((x) => x.kind === p.kind)?.pool ?? 21}.${presetNumber(p)}`;

// Fixture library (pultd library_* commands).
export type LibrarySource = 'local' | 'pult' | 'ofl' | 'gdtf_share' | 'file';
export interface LibraryHit {
  source: LibrarySource; key: string; manufacturer: string; name: string;
  revision?: string; uploader?: string; rating?: number;
  modes?: { name: string; footprint: number }[];
  in_library: boolean; origin?: LibrarySource;
  /** Pult library: tested on a real fixture. */
  hardware_verified?: 'yes' | 'partly' | 'no';
}
export interface LibrarySearchResult { hits: LibraryHit[]; errors: Partial<Record<LibrarySource, string>>; gdtf_share_configured: boolean }
export interface LibrarySettings { gdtf_share: { user: string; password_set: boolean }; dir: string }

// Devices and their rights (pultd identify / list_devices).
export type Rights = 'full' | 'program' | 'playback';
/** A computer or tablet that opened Pult here once (Menu > Devices). */
export interface KnownDevice { id: string; name: string; kind: string; rights: Rights; /** Last connected, Unix seconds. */ seen: number; online: boolean; local: boolean; addr: string | null; screens: number[] }

/** MA3 DMX curve (pult-core dmx_curve.rs). */
export type CurveShape =
  | { kind: 'linear' } | { kind: 'square' } | { kind: 'inverse_square' } | { kind: 's_curve' }
  | { kind: 'points'; points: [number, number][] };
export interface DmxCurve { id: number; name: string; shape: CurveShape; min: number; max: number; zero_off: boolean }

/** A cue left out of date by a group or preset change (pult-core cook.rs). */
export interface StaleCue {
  sequence: number; number: number;
  /** Line indexes (0-based). */
  lines: number[];
  reasons: ('fixtures' | 'grid' | 'preset_keys')[];
  groups?: number[]; presets?: number[];
  /** Fingerprint of the change: new when another change hits the same cue. */
  change?: string;
}
