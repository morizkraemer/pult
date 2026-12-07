// Mirrors the engine's JSON (pult-core serde shapes). Keep in step with
// crates/pult-core/src/model.rs and state.rs.

export type FixtureId = number;
export type AttributeValues = Record<string, number>;

export interface ChannelDef { attribute: string; offset: number; fine?: number; default: number }
export interface Mode { name: string; footprint: number; channels: ChannelDef[]; virtual_dimmer?: boolean }
export interface FixtureType { id: string; manufacturer: string; name: string; modes: Mode[] }
export interface DmxAddress { universe: number; address: number }
export interface Fixture {
  id: FixtureId; name: string; fixture_type: string; mode: string;
  patch: DmxAddress | null; position?: [number, number, number];
}
export interface Group { id: number; name: string; fixtures: FixtureId[] }
export type PresetKind = 'dimmer' | 'color' | 'position' | 'beam' | 'gobo' | 'all';
export interface Preset {
  id: number; name: string; kind: PresetKind;
  global?: AttributeValues;
  per_type?: Record<string, AttributeValues>;
  per_fixture?: Record<string, AttributeValues>;
}
export interface Phaser { id: number; name: string; steps: AttributeValues[]; bpm: number }
export type Target = { group: number } | { fixtures: FixtureId[] };
export type LineContent = { values: AttributeValues } | { preset: number } | { phaser: number };
export interface CueLine { target: Target; content: LineContent; fade?: number; delay?: number }
export type Trigger = { kind: 'go' } | { kind: 'follow' } | { kind: 'wait'; seconds: number };
export interface Cue { number: number; name: string; fade: number; delay: number; trigger: Trigger; lines: CueLine[] }
export interface Sequence {
  id: number; name: string; cues: Cue[]; tracking: boolean; wrap: boolean;
  off_fade: number; auto_start: boolean; auto_stop: boolean;
}
export type Assignment =
  | { sequence: number } | { group_master: number } | 'grand_master' | 'fx_speed' | 'empty';
export type FaderFunction = 'master' | 'crossfade' | 'temp';
export interface Executor { id: number; page: number; slot: number; assignment: Assignment; fader: FaderFunction }
export interface ArtNetRoute { universe: number; port_address: number; destination: string }
export interface SacnRoute { universe: number; sacn_universe: number; destination?: string; priority: number }
export interface Show {
  format_version: number; name: string;
  fixture_types: FixtureType[]; fixtures: Fixture[]; groups: Group[]; presets: Preset[];
  phasers: Phaser[]; sequences: Sequence[]; executors: Executor[];
  output: { artnet: ArtNetRoute[]; sacn?: SacnRoute[] };
}

export interface Programmer {
  selection: FixtureId[];
  selection_group: number | null;
  lines: CueLine[];
  values: Record<string, AttributeValues>;
}
export interface EngineState {
  programmer: Programmer;
  playbacks: Record<string, unknown>;
  faders: Record<string, number>;
  grand_master: number;
  blackout: boolean;
  page: number;
}
export interface PlaybackView {
  sequence: number; cue_index: number; cue_number: number; cue_name: string;
  next_cue_number: number | null; next_cue_name: string | null;
  paused: boolean; releasing: boolean; flash: boolean;
}
export interface Snapshot {
  time: number;
  show: { name: string; version: number | null; dirty: boolean; rev: number };
  state: EngineState;
  playbacks: PlaybackView[];
  fixtures: Record<string, AttributeValues> | null;
  dmx: Record<string, number[]>;
  output: { frames: number; packets_sent: number; send_errors: number; max_late_ms: number; fps: number };
}

/** A command as the WebSocket API takes it: `{cmd, ...fields}`. */
export type Command = { cmd: string; [field: string]: unknown };

/** A pool tile on screen. */
export interface Tile { id: number; label: string; state?: 'sel' | 'run' | ''; swatch?: string }
