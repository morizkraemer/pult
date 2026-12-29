// 3D window: the real parts of a fixture type, read by the engine from its
// GDTF file (/fixture-body, crates/pult-gdtf/src/model.rs). Drawing
// coordinates, the fixture hanging at rest.
import { add, mul, mulV, rotAbout, sub, type Rot, type V3 } from './geo';

export interface Joint { at: V3; axis: V3 }
/** A light opening; `part`: 0 hangs still, 1 pans, 2 tilts. `size` = its lit face, when the file gives one.
 *  `cell` = whose channels light it, when the file says so. `glow`: shines without a beam (an LED ring), by its own shape `mesh`. */
export interface Lens { part: number; at: V3; dir: V3; side: V3; radius: number; size?: V3; cell?: number; glow?: boolean; mesh?: number; /** Cells whose dimmer and shutter also work on it. */ masters?: number[] }
/** Where a shutter channel strobes (values 0..1). `flash`: on and off, or fading up and down, opening slowly, shutting slowly. `hz`: flashes a second at both ends, when the file tells. */
export interface Strobe { from: number; to: number; flash: 'strobe' | 'pulse' | 'open' | 'close'; random: boolean; hz?: [number, number] }
export interface TypeBody { pan: Joint | null; tilt: Joint | null; lenses: Lens[]; /** By the channel's place in the mode. */ shutters?: { offset: number; strobes: Strobe[] }[]; /** Corners per part, then per lit shape. */ corners: number[] }

/** Splits the engine's answer: the description, and position + normal per corner. */
export function readBody(data: ArrayBuffer): { body: TypeBody; mesh: Float32Array } {
  const n = new DataView(data).getUint32(0, true);
  return { body: JSON.parse(new TextDecoder().decode(new Uint8Array(data, 4, n))), mesh: new Float32Array(data, 4 + n) };
}

/** How each part sits when panned and tilted (degrees): a turn, then a shift. */
export function posed(b: TypeBody, pan: number, tilt: number): { rot: Rot; at: V3 }[] {
  const still: { rot: Rot; at: V3 } = { rot: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], at: [0, 0, 0] };
  const turn = (j: Joint | null, d: number) => { if (!j) return still; const rot = rotAbout(j.axis, d); return { rot, at: sub(j.at, mulV(rot, j.at)) }; };
  const p = turn(b.pan, pan), t = turn(b.tilt, tilt);
  return [still, p, { rot: mul(p.rot, t.rot), at: add(mulV(p.rot, t.at), p.at) }];
}

/** The lenses of each cell. Null when the file has fewer lenses than cells: then it says nothing about them. */
export function lensesOf(b: TypeBody, cells: number): Lens[][] | null {
  const n = b.lenses.length;
  // The file says which lens is whose. A cell may have none: a dimmer over other cells.
  const told = Array.from({ length: cells }, (_, c) => b.lenses.filter((l) => l.cell === c + 1));
  if (n && told.flat().length === n) return told;
  if (n < cells) return null;
  return Array.from({ length: cells }, (_, c) => b.lenses.filter((_, i) => Math.floor((i * cells) / n) === c));
}
