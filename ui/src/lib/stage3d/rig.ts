// 3D window (test): turns DMX into what the lamps do. Pure code, no drawing,
// so it runs in the worker. It reads the DMX that goes out (curves, inverts
// and masters are already in it) with the show's own channel lists.
//
// TEST: positions come from testRig.json (Moriz's pult-vis file). The real
// window reads them from the patch.

import type { ChannelDef, Show } from '../types';
import placement from './testRig.json';

export type V3 = [number, number, number];
/** Column vectors of a rotation: x, y, z axis. */
export type Rot = [V3, V3, V3];
export interface StageObject { kind: string; pos: number[]; size: number[]; down: boolean }

/** What a fixture type looks like and how wide it shines. Lengths in metres, angles full, in degrees. */
interface Optics {
  shape: 'par' | 'head' | 'bar' | 'tube' | 'box';
  size: V3; lens: number; angle: number; flux: number;
  /** Beam angle at Zoom 0 and 1. */
  zoom?: [number, number];
  /** Head pivot below the clamp. */
  drop?: number;
}
const OPTICS: Record<string, Optics> = {
  'cameo/led-mini-quad-par-can-8-w': { shape: 'par', size: [0.17, 0.18, 0.17], lens: 0.07, angle: 25, flux: 1.5 },
  'martin/rush-mh-1-profile-plus': { shape: 'head', size: [0.25, 0.35, 0.25], lens: 0.06, angle: 16, flux: 7, drop: 0.4 },
  'involight/led-mh368zw': { shape: 'head', size: [0.3, 0.24, 0.3], lens: 0.12, angle: 18, flux: 6, zoom: [55, 18], drop: 0.28 },
  'remus/remus-quad-zoom-610': { shape: 'par', size: [0.2, 0.24, 0.2], lens: 0.1, angle: 25, flux: 3, zoom: [30, 15] },
  'involight/profx60': { shape: 'head', size: [0.15, 0.2, 0.15], lens: 0.05, angle: 2.5, flux: 2, zoom: [2.5, 35], drop: 0.26 },
  'eurolite/led-pix-16-qcl-bar': { shape: 'bar', size: [1.08, 0.085, 0.065], lens: 0.02, angle: 15, flux: 0.2 },
  'generic/led-tube-1-5m-rgb-x2': { shape: 'tube', size: [1.45, 0.035, 0.035], lens: 0.02, angle: 160, flux: 0.6 },
  'generic/led-tube-1-5m-rgba-x2': { shape: 'tube', size: [1.45, 0.035, 0.035], lens: 0.02, angle: 160, flux: 0.6 },
};

/** The part of the show the 3D needs, small enough to hand to a worker. */
export interface RigFixture { id: number; type: string; universe: number; address: number; channels: ChannelDef[] }
export function rigOf(show: Show): RigFixture[] {
  const out: RigFixture[] = [];
  for (const f of show.fixtures) {
    const mode = show.fixture_types.find((t) => t.id === f.fixture_type)?.modes.find((m) => m.name === f.mode);
    if (!f.patch || !mode) continue;
    out.push({ id: Number(f.id), type: f.fixture_type, universe: f.patch.universe, address: f.patch.address,
      // Without the gobo pictures: they are big and not drawn here.
      channels: mode.channels.map((c) => (c.ranges?.length ? { ...c, ranges: c.ranges.map((r) => ({ ...r, image: undefined })) } : { ...c })) });
  }
  return out;
}

const D2R = Math.PI / 180;
export const mulV = (m: Rot, v: V3): V3 => [
  m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
  m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
  m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2]];
export const mul = (a: Rot, b: Rot): Rot => [mulV(a, b[0]), mulV(a, b[1]), mulV(a, b[2])];
export const rotX = (d: number): Rot => { const c = Math.cos(d * D2R), s = Math.sin(d * D2R); return [[1, 0, 0], [0, c, s], [0, -s, c]]; };
export const rotY = (d: number): Rot => { const c = Math.cos(d * D2R), s = Math.sin(d * D2R); return [[c, 0, -s], [0, 1, 0], [s, 0, c]]; };
export const rotZ = (d: number): Rot => { const c = Math.cos(d * D2R), s = Math.sin(d * D2R); return [[c, s, 0], [-s, c, 0], [0, 0, 1]]; };
export const add = (a: V3, b: V3): V3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];

export interface Beam { pos: V3; dir: V3; color: V3; lens: number; /** tan of the half angle */ tan: number; flux: number }
/** Lights a surface; `half` = half a tube's length along `axis` (0 = a point). */
export interface Light extends Beam { axis: V3; half: number }
export interface Body { round: boolean; pos: V3; rot: Rot; size: V3; color: V3; glow: V3 }

interface Unit { r?: ChannelDef; g?: ChannelDef; b?: ChannelDef; w?: ChannelDef; a?: ChannelDef; uv?: ChannelDef; dim?: ChannelDef }
interface Placed { f: RigFixture; o: Optics; pos: V3; rot: Rot; main: Map<string, ChannelDef>; units: Unit[]; pan: number; tilt: number; toPan: number; toTilt: number; angle: number; toAngle: number; seen: boolean }

const unit = (cs: ChannelDef[]): Unit => {
  const at = (a: string) => cs.find((c) => c.attribute === a);
  return { r: at('ColorR'), g: at('ColorG'), b: at('ColorB'), w: at('ColorW'), a: at('ColorA'), uv: at('ColorUV'), dim: at('Dimmer') };
};

export class Rig {
  objects = placement.objects as StageObject[];
  private placed: Placed[] = [];
  private dmx = new Map<number, Uint8Array>();
  /** Patched light fixtures that have no position. */
  missing = 0;
  get count() { return this.placed.length; }
  /** Something still moves by itself: heads on their way, strobes. */
  moving = false;

  setFixtures(fs: RigFixture[]) {
    const old = new Map(this.placed.map((p) => [p.f.id, p]));
    this.missing = 0;
    this.placed = [];
    for (const f of fs) {
      const at = placement.fixtures.find((p) => p.id === f.id && p.type === f.type);
      const o = OPTICS[f.type];
      if (!at || !o) { this.missing++; continue; }
      const cells = Math.max(0, ...f.channels.map((c) => c.cell ?? 0));
      const units = Array.from({ length: Math.max(1, cells) }, (_, i) => unit(f.channels.filter((c) => (c.cell ?? 0) === (cells ? i + 1 : 0))));
      const [rx, ry, rz] = at.rot;
      const was = old.get(f.id);
      this.placed.push({ f, o, pos: at.pos as V3, rot: mul(mul(rotY(ry), rotX(rx)), rotZ(rz)),
        main: new Map(f.channels.filter((c) => !c.cell).map((c) => [c.attribute, c])), units,
        pan: was?.pan ?? 0, tilt: was?.tilt ?? 0, toPan: 0, toTilt: 0, angle: was?.angle ?? o.angle, toAngle: o.angle, seen: !!was });
    }
    this.retarget();
  }

  setDmx(us: [number, Uint8Array][]) { for (const [u, b] of us) this.dmx.set(u, b); this.retarget(); }

  private read(f: RigFixture, c: ChannelDef | undefined): number {
    const b = c && this.dmx.get(f.universe);
    if (!c || !b) return 0;
    const at = f.address - 1;
    return c.fine != null ? ((b[at + c.offset] << 8) | b[at + c.fine]) / 65535 : b[at + c.offset] / 255;
  }

  private retarget() {
    for (const p of this.placed) {
      const deg = (a: string) => { const c = p.main.get(a); return c?.physical ? c.physical[0] + (c.physical[1] - c.physical[0]) * this.read(p.f, c) : 0; };
      p.toPan = deg('Pan'); p.toTilt = deg('Tilt');
      const z = p.main.get('Zoom');
      let a = z && p.o.zoom ? p.o.zoom[0] + (p.o.zoom[1] - p.o.zoom[0]) * this.read(p.f, z) : p.o.angle;
      const iris = p.main.get('Iris');
      if (iris) a *= 1 - 0.85 * this.read(p.f, iris);
      p.toAngle = a;
      if (!p.seen && this.dmx.has(p.f.universe)) { p.pan = p.toPan; p.tilt = p.toTilt; p.angle = a; p.seen = true; }
    }
  }

  /** Shutter: 0..1 at time t (seconds). */
  private shutter(p: Placed, t: number): number {
    const c = p.main.get('Shutter');
    if (!c?.ranges?.length) return 1;
    const v = this.read(p.f, c), e = 0.5 / 255;
    const r = [...c.ranges].reverse().find((x) => x.from <= v + e && v <= x.to + e);
    if (!r || /^(open|led on)/i.test(r.name)) return 1;
    if (/closed|led off|blackout/i.test(r.name)) return 0;
    if (!/strobe|pulse|rnd|random/i.test(r.name)) return 1;
    this.moving = true;
    const hz = 1 + 14 * Math.min(1, Math.max(0, (v - r.from) / Math.max(1e-3, r.to - r.from)));
    return (t * hz + p.f.id * (/rnd|random/i.test(r.name) ? 0.37 : 0)) % 1 < 0.4 ? 1 : 0;
  }

  /** What to draw at time t; `dt` seconds since the last frame. */
  frame(t: number, dt: number): { beams: Beam[]; lights: Light[]; bodies: Body[] } {
    const beams: Beam[] = [], lights: Light[] = [], bodies: Body[] = [];
    this.moving = false;
    // DMX comes 25 times a second: glide to it, so 60 pictures a second look smooth.
    const k = 1 - Math.exp(-dt / 0.04);
    const glide = (from: number, to: number) => { const d = to - from; if (Math.abs(d) < 0.02) return to; this.moving = true; return from + d * k; };
    const grey: V3 = [0.055, 0.055, 0.06];
    for (const p of this.placed) {
      p.pan = glide(p.pan, p.toPan); p.tilt = glide(p.tilt, p.toTilt); p.angle = glide(p.angle, p.toAngle);
      const { o, f } = p;
      const main = p.main.get('Dimmer');
      const level = (main ? this.read(f, main) : 1) * this.shutter(p, t);
      // Colour wheels tint the light.
      const tint: V3 = [1, 1, 1];
      for (const w of ['ColorWheel', 'Color2']) {
        const c = p.main.get(w);
        if (!c) continue;
        const v = this.read(f, c);
        const hex = c.ranges?.find((r) => v >= r.from - 0.002 && v <= r.to + 0.002)?.color;
        if (hex) for (let i = 0; i < 3; i++) tint[i] *= (parseInt(hex.slice(1 + 2 * i, 3 + 2 * i), 16) / 255) ** 2.2;
      }
      const colors = p.units.map((u): V3 => {
        const own = level * (u.dim && u.dim !== main ? this.read(f, u.dim) : 1);
        if (!u.r && !u.w) return [tint[0] * own, tint[1] * own, tint[2] * own];
        const w = this.read(f, u.w), a = this.read(f, u.a), uv = this.read(f, u.uv);
        return [(this.read(f, u.r) + w + a + uv * 0.2) * own, (this.read(f, u.g) + w * 0.95 + a * 0.45) * own, (this.read(f, u.b) + w * 0.85 + uv * 0.7) * own];
      });
      const lit = (c: V3) => c[0] + c[1] + c[2] > 0.004;
      const tan = Math.tan((p.angle / 2) * D2R);

      if (o.shape === 'tube') {
        bodies.push({ round: false, pos: add(p.pos, mulV(p.rot, [0, -0.035, 0])), rot: p.rot, size: [1.55, 0.07, 0.16], color: grey, glow: [0, 0, 0] });
        colors.forEach((c, i) => {
          const pos = add(p.pos, mulV(p.rot, [0, -0.085, (i - (colors.length - 1) / 2) * 0.084]));
          bodies.push({ round: false, pos, rot: p.rot, size: o.size, color: [0.3, 0.3, 0.3], glow: [c[0] * 1.6, c[1] * 1.6, c[2] * 1.6] });
          if (lit(c)) lights.push({ pos, dir: mulV(p.rot, [0, -1, 0]), color: c, lens: 0.02, tan: 5, flux: o.flux, axis: p.rot[0], half: o.size[0] / 2 });
        });
        continue;
      }
      if (o.shape === 'bar') {
        const dir = mulV(p.rot, [0, -1, 0]), n = colors.length;
        bodies.push({ round: false, pos: add(p.pos, mulV(p.rot, [0, -0.042, 0])), rot: p.rot, size: o.size, color: grey, glow: [0, 0, 0] });
        const at = (i: number) => add(p.pos, mulV(p.rot, [((i + 0.5) / n - 0.5) * 1.0, -0.087, 0]));
        colors.forEach((c, i) => {
          bodies.push({ round: true, pos: at(i), rot: p.rot, size: [0.045, 0.006, 0.045], color: [0.2, 0.2, 0.2], glow: [c[0] * 2, c[1] * 2, c[2] * 2] });
          if (lit(c)) beams.push({ pos: at(i), dir, color: c, lens: o.lens, tan, flux: o.flux });
        });
        // Four cells share one light on the surfaces; one light each would cost more than it shows.
        for (let i = 0; i < n; i += 4) {
          const sum: V3 = [0, 0, 0];
          for (const c of colors.slice(i, i + 4)) for (let j = 0; j < 3; j++) sum[j] += c[j];
          if (lit(sum)) lights.push({ pos: at(i + 1.5), dir, color: sum, lens: 0.1, tan, flux: o.flux, axis: p.rot[0], half: 0.1 });
        }
        continue;
      }
      let rot = p.rot, pivot = p.pos;
      if (o.shape === 'head') {
        bodies.push({ round: false, pos: add(p.pos, mulV(p.rot, [0, -0.05, 0])), rot: p.rot, size: [o.size[0] * 1.35, 0.1, o.size[2] * 1.1], color: grey, glow: [0, 0, 0] });
        const yoke = mul(p.rot, rotY(p.pan));
        const arm = o.drop! - 0.04;
        for (const s of [-1, 1]) bodies.push({ round: false, pos: add(p.pos, mulV(yoke, [s * (o.size[0] / 2 + 0.03), -0.08 - arm / 2, 0])), rot: yoke, size: [0.04, arm, o.size[2] * 0.4], color: grey, glow: [0, 0, 0] });
        rot = mul(yoke, rotX(p.tilt));
        pivot = add(p.pos, mulV(p.rot, [0, -o.drop!, 0]));
      } else pivot = add(p.pos, mulV(p.rot, [0, -0.15, 0]));
      const c = colors[0], dir = mulV(rot, [0, -1, 0]);
      const front = add(pivot, mulV(rot, [0, -o.size[1] / 2 - 0.004, 0]));
      bodies.push({ round: true, pos: pivot, rot, size: o.size, color: grey, glow: [0, 0, 0] });
      bodies.push({ round: true, pos: front, rot, size: [o.lens * 2, 0.01, o.lens * 2], color: [0.15, 0.15, 0.17], glow: [c[0] * 4, c[1] * 4, c[2] * 4] });
      if (lit(c)) {
        const b = { pos: front, dir, color: c, lens: o.lens, tan, flux: o.flux };
        beams.push(b);
        lights.push({ ...b, axis: [1, 0, 0], half: 0 });
      }
    }
    return { beams, lights, bodies };
  }
}
