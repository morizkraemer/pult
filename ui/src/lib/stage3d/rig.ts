// 3D window: turns DMX into what the lamps do. Pure code, no drawing, so it
// runs in the worker. It reads the DMX that goes out (curves, inverts and
// masters are already in it) with the show's own channel lists.

import type { ChannelDef, FixtureLook, Show, StageObject } from '../types';
import { add, mul, mulV, rotX, rotY, toView, turned, type Rot, type V3 } from './geo';

/** The part of the show the 3D needs, small enough to hand to a worker. */
export interface RigFixture { id: number; pos: V3; rot?: V3; look: FixtureLook; universe: number; address: number; channels: ChannelDef[] }
/** Where one fixture goes, as the engine's place_fixtures takes it. */
export interface Place { fixture: number; position: V3; rotation: V3 | null }
export function rigOf(show: Show): RigFixture[] {
  const out: RigFixture[] = [];
  for (const f of show.fixtures) {
    if (!f.position) continue;
    const type = show.fixture_types.find((t) => t.id === f.fixture_type);
    const channels = type?.modes.find((m) => m.name === f.mode)?.channels ?? [];
    // Unpatched (universe 0): the body shows, dark.
    out.push({ id: Number(f.id), pos: f.position, rot: f.rotation, look: type?.look ?? guessLook(channels), universe: f.patch?.universe ?? 0, address: f.patch?.address ?? 1,
      // Without the gobo pictures: they are big and not drawn here.
      channels: channels.map((c) => (c.ranges?.length ? { ...c, ranges: c.ranges.map((r) => ({ ...r, image: undefined })) } : { ...c })) });
  }
  return out;
}

/** A type whose file says nothing about its size or beam: a bar when it has many cells, else a small lamp. */
export function guessLook(channels: ChannelDef[]): FixtureLook {
  const cells = Math.max(0, ...channels.map((c) => c.cell ?? 0));
  return cells >= 4 ? { body: [1, 0.1, 0.1], lens: 0.03, beam: 25, lumens: 4000 / cells } : { body: [0.25, 0.25, 0.25], lens: 0.08, beam: 25, lumens: 3000 };
}

const D2R = Math.PI / 180;
/** How bright the drawing makes one lumen. */
const FLUX = 0.001;

export interface Beam { pos: V3; dir: V3; color: V3; lens: number; /** tan of the half angle */ tan: number; flux: number }
/** Lights a surface; `half` = half a tube's length along `axis` (0 = a point). */
export interface Light extends Beam { axis: V3; half: number }
export interface Body { round: boolean; pos: V3; rot: Rot; size: V3; color: V3; glow: V3 }

interface Unit { r?: ChannelDef; g?: ChannelDef; b?: ChannelDef; w?: ChannelDef; a?: ChannelDef; uv?: ChannelDef; dim?: ChannelDef }
type Shape = 'par' | 'head' | 'bar' | 'tube' | 'box';
interface Placed { f: RigFixture; shape: Shape; /** Body in drawing order: width, height, depth. */ size: V3; pos: V3; rot: Rot; main: Map<string, ChannelDef>; units: Unit[]; pan: number; tilt: number; toPan: number; toTilt: number; angle: number; toAngle: number; seen: boolean }

const unit = (cs: ChannelDef[]): Unit => {
  const at = (a: string) => cs.find((c) => c.attribute === a);
  return { r: at('ColorR'), g: at('ColorG'), b: at('ColorB'), w: at('ColorW'), a: at('ColorA'), uv: at('ColorUV'), dim: at('Dimmer') };
};

export class Rig {
  objects: { id: number; pos: V3; rot: Rot; size: V3 }[] = [];
  /** Selected fixtures are outlined yellow. */
  selected = new Set<number>();
  private placed: Placed[] = [];
  private dmx = new Map<number, Uint8Array>();
  get count() { return this.placed.length; }
  /** Something still moves by itself: heads on their way, strobes. */
  moving = false;

  setFixtures(fs: RigFixture[]) {
    const old = new Map(this.placed.map((p) => [p.f.id, p]));
    this.placed = fs.map((f) => {
      const l = f.look, cells = Math.max(0, ...f.channels.map((c) => c.cell ?? 0));
      const units = Array.from({ length: Math.max(1, cells) }, (_, i) => unit(f.channels.filter((c) => (c.cell ?? 0) === (cells ? i + 1 : 0))));
      const has = (re: RegExp) => f.channels.some((c) => re.test(c.attribute));
      const shape: Shape = has(/^(Pan|Tilt)$/) ? 'head' : !has(/^(Dimmer|Color)/) ? 'box' : l.beam >= 90 ? 'tube' : cells > 1 ? 'bar' : 'par';
      const was = old.get(f.id);
      return { f, shape, size: [l.body[0], l.body[2], l.body[1]] as V3, pos: toView(f.pos), rot: turned(f.rot),
        main: new Map(f.channels.filter((c) => !c.cell).map((c) => [c.attribute, c])), units,
        pan: was?.pan ?? 0, tilt: was?.tilt ?? 0, toPan: 0, toTilt: 0, angle: was?.angle ?? l.beam, toAngle: l.beam, seen: !!was };
    });
    this.retarget();
  }

  /** Fixtures on the move (Setup drag): only where they are. */
  place(ps: Place[]) {
    for (const { fixture, position, rotation } of ps) {
      const p = this.placed.find((x) => x.f.id === fixture);
      if (p) { p.pos = toView(position); p.rot = turned(rotation); }
    }
  }

  setObjects(os: StageObject[]) {
    this.objects = os.map((o) => ({ id: o.id, pos: toView(o.position), rot: turned(o.rotation), size: [o.size[0], o.size[2], o.size[1]] }));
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
      const l = p.f.look;
      let a = z && l.zoom ? l.zoom[0] + (l.zoom[1] - l.zoom[0]) * this.read(p.f, z) : l.beam;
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
    for (const p of this.placed) {
      p.pan = glide(p.pan, p.toPan); p.tilt = glide(p.tilt, p.toTilt); p.angle = glide(p.angle, p.toAngle);
      const { f, size } = p, { lens, lumens } = f.look, flux = lumens * FLUX;
      const on = this.selected.has(f.id);
      const grey: V3 = on ? [0.5, 0.4, 0.02] : [0.055, 0.055, 0.06], dark: V3 = on ? [0.35, 0.27, 0.01] : [0, 0, 0];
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

      const box = (pos: V3, rot: Rot, sz: V3, round = false) => bodies.push({ round, pos, rot, size: sz, color: grey, glow: dark });
      if (p.shape === 'box') { box(p.pos, p.rot, size); continue; }
      if (p.shape === 'tube' || p.shape === 'bar') {
        const down = mulV(p.rot, [0, -1, 0]), n = colors.length;
        box(p.pos, p.rot, size);
        // Cells lie along the longer side; a tube's cells are tubes side by side.
        const wide = size[0] >= size[2], face = -size[1] / 2 - 0.004;
        const at = (i: number): V3 => { const k = ((i + 0.5) / n - 0.5) * 0.96; return add(p.pos, mulV(p.rot, p.shape === 'tube' === wide ? [0, face, k * size[2]] : [k * size[0], face, 0])); };
        const long = wide ? p.rot[0] : p.rot[2], half = Math.max(size[0], size[2]) * 0.48;
        if (p.shape === 'tube') {
          const thick = Math.min(size[0], size[2]) / n * 0.7;
          colors.forEach((c, i) => {
            bodies.push({ round: false, pos: at(i), rot: p.rot, size: wide ? [half * 2, 0.02, thick] : [thick, 0.02, half * 2], color: [0.3, 0.3, 0.3], glow: [c[0] * 1.6, c[1] * 1.6, c[2] * 1.6] });
            if (lit(c)) lights.push({ pos: at(i), dir: down, color: c, lens, tan: Math.min(5, tan), flux, axis: long, half });
          });
          continue;
        }
        const d = Math.min(lens * 2.2, Math.max(size[0], size[2]) / n * 0.9);
        colors.forEach((c, i) => {
          bodies.push({ round: true, pos: at(i), rot: p.rot, size: [d, 0.006, d], color: [0.2, 0.2, 0.2], glow: [c[0] * 2, c[1] * 2, c[2] * 2] });
          if (lit(c)) beams.push({ pos: at(i), dir: down, color: c, lens, tan, flux });
        });
        // Four cells share one light on the surfaces; one light each would cost more than it shows.
        for (let i = 0; i < n; i += 4) {
          const sum: V3 = [0, 0, 0], part = colors.slice(i, i + 4);
          for (const c of part) for (let j = 0; j < 3; j++) sum[j] += c[j];
          if (lit(sum)) lights.push({ pos: at(i + (part.length - 1) / 2), dir: down, color: sum, lens: 0.1, tan, flux, axis: long, half: (half * part.length) / n });
        }
        continue;
      }
      let rot = p.rot, pivot = p.pos;
      if (p.shape === 'head') {
        // Base at the clamp, two arms, the head between them.
        const drop = 0.1 + Math.hypot(size[1], size[2]) / 2, arm = drop - 0.04, yoke = mul(p.rot, rotY(p.pan));
        box(add(p.pos, mulV(p.rot, [0, -0.05, 0])), p.rot, [size[0] * 1.35, 0.1, size[2] * 1.1]);
        for (const s of [-1, 1]) box(add(p.pos, mulV(yoke, [s * (size[0] / 2 + 0.03), -0.08 - arm / 2, 0])), yoke, [0.04, arm, size[2] * 0.4]);
        rot = mul(yoke, rotX(p.tilt));
        pivot = add(p.pos, mulV(p.rot, [0, -drop, 0]));
      }
      const c = colors[0], dir = mulV(rot, [0, -1, 0]);
      const front = add(pivot, mulV(rot, [0, -size[1] / 2 - 0.004, 0]));
      box(pivot, rot, size, Math.abs(size[0] - size[2]) < 0.03);
      const d = Math.min(lens * 2, size[0], size[2]);
      bodies.push({ round: true, pos: front, rot, size: [d, 0.01, d], color: [0.15, 0.15, 0.17], glow: [c[0] * 4, c[1] * 4, c[2] * 4] });
      if (lit(c)) {
        const b = { pos: front, dir, color: c, lens, tan, flux };
        beams.push(b);
        lights.push({ ...b, axis: [1, 0, 0], half: 0 });
      }
    }
    return { beams, lights, bodies };
  }
}
