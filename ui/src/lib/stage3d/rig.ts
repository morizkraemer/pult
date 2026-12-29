// 3D window: turns DMX into what the lamps do. Pure code, no drawing, so it
// runs in the worker. It reads the DMX that goes out (curves, inverts and
// masters are already in it) with the show's own channel lists.

import type { ChannelDef, FixtureLook, Show, StageObject } from '../types';
import { lensesOf, posed, type Strobe, type TypeBody } from './body';
import type { Flashing } from './feed';
import { add, cross, mul, mulV, rotX, rotY, sub, toView, turned, type Rot, type V3 } from './geo';

/** The part of the show the 3D needs, small enough to hand to a worker. */
export interface RigFixture { id: number; /** Type and mode, the key of its real body. */ body: string; pos: V3; rot?: V3; look: FixtureLook; universe: number; address: number; channels: ChannelDef[] }
/** Where one fixture goes, as the engine's place_fixtures takes it. */
export interface Place { fixture: number; position: V3; rotation: V3 | null }
export function rigOf(show: Show): RigFixture[] {
  const out: RigFixture[] = [];
  for (const f of show.fixtures) {
    if (!f.position) continue;
    const type = show.fixture_types.find((t) => t.id === f.fixture_type);
    const channels = type?.modes.find((m) => m.name === f.mode)?.channels ?? [];
    // Unpatched (universe 0): the body shows, dark.
    out.push({ id: Number(f.id), body: bodyKey(f.fixture_type, f.mode), pos: f.position, rot: f.rotation, look: type?.look ?? guessLook(channels), universe: f.patch?.universe ?? 0, address: f.patch?.address ?? 1,
      channels: channels.map((c) => (c.ranges?.length ? { ...c, ranges: c.ranges.map((r) => ({ ...r, image: r.image && pictureKey(r.image) })) } : { ...c })) });
  }
  return out;
}

/** Gobo pictures by a short name, so the fixture lists stay small: the drawing gets each picture once. */
const pictures = new Map<string, string>();
const pictureKey = (url: string) => { let k = pictures.get(url); if (!k) pictures.set(url, k = `p${pictures.size}`); return k; };
export const pictureList = () => [...pictures].map(([url, key]) => ({ key, url }));

export const bodyKey = (type: string, mode: string) => JSON.stringify([type, mode]);

/** A type whose file says nothing about its size or beam: a bar when it has many cells, else a small lamp. */
export function guessLook(channels: ChannelDef[]): FixtureLook {
  const cells = Math.max(0, ...channels.map((c) => c.cell ?? 0));
  return cells >= 4 ? { body: [1, 0.1, 0.1], lens: 0.03, beam: 25, lumens: 4000 / cells } : { body: [0.25, 0.25, 0.25], lens: 0.08, beam: 25, lumens: 3000 };
}

const SPINS = /spin|rotat|scroll|^[<>]+$/i;
/** Most turns a second of a gobo, prism or wheel. */
const FASTEST = 0.55;
/** What an index/rotation channel does at `v`: stands at an angle (in turns), or turns by itself (turns a second). */
export function spinAt(c: ChannelDef, v: number): { angle: number } | number {
  const rs = c.ranges ?? [], deg = (n: string) => { const m = /^(-?\d+(?:\.\d+)?)\s*(?:deg|°)/i.exec(n); return m ? Number(m[1]) / 360 : null; };
  if (!rs.length) return { angle: v };
  let i = 0;
  while (i + 1 < rs.length && rs[i + 1].from <= v + 0.002) i++;
  const r = rs[i], next = rs[i + 1], a = deg(r.name);
  if (a !== null) { const b = next ? deg(next.name) : null; return { angle: b === null ? a : a + (b - a) * Math.min(1, Math.max(0, (v - r.from) / (next.from - r.from))) }; }
  if (/stop/i.test(r.name)) return 0;
  if (!SPINS.test(r.name)) return { angle: (v - r.from) / Math.max(1e-3, r.to - r.from) };
  // Slow next to Stop, faster away from it, the other way round on the other side.
  const stop = rs.find((x) => /stop/i.test(x.name));
  if (!stop) return FASTEST * Math.max(0.02, (v - r.from) / Math.max(1e-3, r.to - r.from));
  const low = v < stop.from, far = low ? stop.from - Math.min(...rs.filter((x) => SPINS.test(x.name)).map((x) => x.from)) : 1 - stop.to;
  const way = /ccw|reverse/i.test(r.name) ? -1 : /cw|forward/i.test(r.name) ? 1 : low ? 1 : -1;
  return way * FASTEST * Math.max(0.02, Math.min(1, (low ? stop.from - v : v - stop.to) / Math.max(1e-3, far)));
}

const D2R = Math.PI / 180;
/** How bright the drawing makes one lumen. */
const FLUX = 0.001;

export interface Beam { pos: V3; dir: V3; color: V3; lens: number; /** tan of the half angle */ tan: number; flux: number; /** Which way the gobo picture's x lies. */ side: V3; gobo?: Gobo }
/** Pictures in the light, each turned (radians), and how soft: 0 sharp .. 1 only light left. */
export interface Gobo { slots: { key: string; turn: number }[]; blur: number }
/** Lights a surface; `half` = half a tube's length along `axis` (0 = a point). */
export interface Light extends Beam { axis: V3; half: number }
/** Where a fixture points, lit or not (MA3 Show Lines). */
export interface Aim { pos: V3; dir: V3; selected: boolean }
/** One part of a real body (see body.ts). */
export interface MeshPart { key: string; part: number; pos: V3; rot: Rot; color: V3; glow: V3 }
export interface Body { round: boolean; pos: V3; rot: Rot; size: V3; color: V3; glow: V3 }

/** Speeds when the fixture's file has none. */
const HZ: [number, number] = [1, 15];
/** Part of a flash that is light. */
const LIT = 0.4;
/** What a shutter channel does at `v`: how open it stands (0 or 1), or a strobe. The file's own word on strobes comes first, then the names of the ranges. */
export function shutterAt(c: ChannelDef, v: number, body?: TypeBody): number | Strobe {
  const e = 0.5 / 255, at = <R extends { from: number; to: number }>(rs: R[]) => [...rs].reverse().find((x) => x.from <= v + e && v <= x.to + e);
  const name = at(c.ranges ?? [])?.name.trim() ?? '';
  if (/^(open|led on)/i.test(name)) return 1;
  if (/^(shutter )?(closed?|led off|blackout)\b/i.test(name)) return 0;
  const told = body?.shutters ?? [], strobes = (told.find((s) => s.offset === c.offset) ?? told[0])?.strobes ?? [];
  const s = at(strobes);
  // Without a speed: like the plain strobe on the same channel.
  if (s) return s.hz ? s : { ...s, hz: strobes.find((x) => x.hz)?.hz };
  // Nothing known but that light comes out at 0: a strobe from slow to fast.
  if (!c.ranges?.length) return body || c.default || v <= e ? 1 : { from: 1 / 255, to: 1, flash: 'strobe', random: false };
  if (!/strobe|pulse|rnd|random|ramp|lightning|spikes|burst/i.test(name)) return /closed|led off|blackout/i.test(name) ? 0 : 1;
  const { from, to } = at(c.ranges)!;
  const flash = /\binc|pulse open|ramp ?up(?! ?down)/i.test(name) ? 'open' : /\bdec|pulse close|ramp ?down/i.test(name) ? 'close' : /pulse|ramp/i.test(name) ? 'pulse' : 'strobe';
  return { from, to, flash, random: /rnd|random|lightning|burst/i.test(name) };
}

/** A strobe on its way: `phase` of a flash that is `long` (1, or uneven when random), and the light it gave at time `at`. */
interface Strobing { at: number; phase: number; long: number; seed: number; light: number }

interface Unit { /** Channels only this cell has (empty without cells). */ own: Map<string, ChannelDef>; r?: ChannelDef; g?: ChannelDef; b?: ChannelDef; w?: ChannelDef; a?: ChannelDef; uv?: ChannelDef; lime?: ChannelDef; dim?: ChannelDef }
type Shape = 'par' | 'head' | 'bar' | 'tube' | 'box';
interface Placed { f: RigFixture; shape: Shape; /** Body in drawing order: width, height, depth. */ size: V3; pos: V3; rot: Rot; main: Map<string, ChannelDef>; units: Unit[]; pan: number; tilt: number; toPan: number; toTilt: number; /** Beam angle of each unit. */ angle: number[]; toAngle: number[]; seen: boolean; /** How far what turns by itself has come, by attribute (turns). */ spun: Map<string, number>; /** By channel. */ strobing: Map<number, Strobing> }

const unit = (cs: ChannelDef[]): Unit => {
  const at = (a: string) => cs.find((c) => c.attribute === a);
  return { own: new Map(cs.filter((c) => c.cell).map((c) => [c.attribute, c])), r: at('ColorR'), g: at('ColorG'), b: at('ColorB'), w: at('ColorW'), a: at('ColorA'), uv: at('ColorUV'), lime: at('ColorAdd_GY'), dim: at('Dimmer') };
};

export class Rig {
  objects: { id: number; pos: V3; rot: Rot; size: V3 }[] = [];
  /** Selected fixtures are outlined yellow. */
  selected = new Set<number>();
  /** Which fixtures show where they point. */
  lines: 'off' | 'selected' | 'all' = 'off';
  /** Real bodies from GDTF files; a type without one gets a simple shape. */
  bodies = new Map<string, TypeBody>();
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
        pan: was?.pan ?? 0, tilt: was?.tilt ?? 0, toPan: 0, toTilt: 0, angle: units.map((_, i) => was?.angle[i] ?? l.beam), toAngle: units.map(() => l.beam), seen: !!was, spun: was?.spun ?? new Map(), strobing: was?.strobing ?? new Map() };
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

  /** The channels that switch light on and off. */
  flashing(): Flashing {
    const out: Flashing = new Map();
    for (const { f } of this.placed) for (const c of f.channels) {
      if (!/^(Dimmer|Shutter|Color(R|G|B|W|A|UV))$/.test(c.attribute)) continue;
      const list = out.get(f.universe) ?? [], at = f.address - 1;
      list.push({ at: at + c.offset, fine: c.fine == null ? null : at + c.fine });
      out.set(f.universe, list);
    }
    return out;
  }

  setDmx(us: Iterable<[number, Uint8Array]>) { for (const [u, b] of us) this.dmx.set(u, b); this.retarget(); }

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
      const l = p.f.look;
      p.toAngle = p.units.map(({ own }) => {
        const z = own.get('Zoom') ?? p.main.get('Zoom'), iris = own.get('Iris') ?? p.main.get('Iris');
        const a = z && l.zoom ? l.zoom[0] + (l.zoom[1] - l.zoom[0]) * this.read(p.f, z) : l.beam;
        return iris ? a * (1 - 0.85 * this.read(p.f, iris)) : a;
      });
      if (!p.seen && this.dmx.has(p.f.universe)) { p.pan = p.toPan; p.tilt = p.toTilt; p.angle = p.toAngle; p.seen = true; }
    }
  }

  /** Shutter: 0..1 at time t (seconds). */
  private shutter(p: Placed, t: number, c: ChannelDef | undefined): number {
    if (!c) return 1;
    const v = this.read(p.f, c), what = shutterAt(c, v, this.bodies.get(p.f.body));
    if (typeof what === 'number') { p.strobing.delete(c.offset); return what; }
    this.moving = true;
    // Its own clock, so it runs on evenly while the speed changes. It starts with a flash.
    let s = p.strobing.get(c.offset);
    if (!s) p.strobing.set(c.offset, s = { at: t, phase: 0, long: 1, seed: 1 + p.f.id * 7919 + c.offset, light: 0 });
    // Several cells may ask in one picture.
    else if (s.at === t) return s.light;
    const [slow, fast] = what.hz ?? HZ, k = Math.min(1, Math.max(0, (v - what.from) / Math.max(1e-3, what.to - what.from)));
    s.phase += Math.min(0.1, Math.max(0, t - s.at)) * Math.min(30, Math.max(0.3, slow + (fast - slow) * k));
    s.at = t;
    let next = false;
    while (s.phase >= s.long) {
      s.phase -= s.long; next = true;
      s.seed = (s.seed * 16807) % 2147483647;
      s.long = what.random ? 0.5 + s.seed / 2147483647 : 1;
    }
    const x = s.phase / s.long;
    if (what.flash === 'open') return s.light = x;
    if (what.flash === 'close') return s.light = 1 - x;
    if (what.flash === 'pulse') return s.light = 1 - Math.abs(2 * x - 1);
    // A flash between two pictures still gets its picture, and so does the dark before it.
    return s.light = next ? (s.light ? 0 : 1) : s.phase < LIT ? 1 : 0;
  }

  private rangeAt(c: ChannelDef, v: number) { return [...c.ranges ?? []].reverse().find((r) => r.from <= v + 0.002 && v <= r.to + 0.002); }

  /** An index or rotation channel, in turns: a fixed angle, or how far it has spun. */
  private turnOf(p: Placed, names: string[], dt: number): number {
    for (const n of names) {
      const c = p.main.get(n);
      if (!c) continue;
      const v = this.read(p.f, c), t = spinAt(c, v);
      if (typeof t === 'object') return t.angle;
      if (t) this.moving = true;
      const at = ((p.spun.get(n) ?? 0) + t * dt) % 1;
      p.spun.set(n, at);
      return at;
    }
    return 0;
  }

  /** Gobos, prism and frost: changes the beams a single-lens lamp has just added. */
  private optics(p: Placed, t: number, dt: number, beams: Beam[], from: number, lights: Light[], lightsFrom: number) {
    const slots: Gobo['slots'] = [];
    for (const [wheel, turn] of [['Gobo', ['GoboRotation', 'Gobo1Pos', 'Gobo1PosRotate']], ['Gobo2', ['Gobo2Rotation', 'Gobo2Pos', 'Gobo2PosRotate']]] as const) {
      const c = p.main.get(wheel);
      if (!c) continue;
      const v = this.read(p.f, c), r = this.rangeAt(c, v), angle = this.turnOf(p, [...turn], dt);
      let key = r?.image, wobble = 0;
      if (r && !key && SPINS.test(r.name)) {
        // The whole wheel runs through: one picture after the other.
        const all = [...new Set(c.ranges!.flatMap((x) => x.image ?? []))], s = spinAt(c, v);
        if (typeof s === 'number' && all.length) {
          const at = (((p.spun.get(wheel) ?? 0) + s * dt) % 1 + 1) % 1;
          p.spun.set(wheel, at); key = all[Math.floor(at * all.length) % all.length];
          if (s) this.moving = true;
        }
      } else if (r && key && /shake/i.test(r.name)) {
        wobble = 0.03 * Math.sin(t * Math.PI * 2 * (1 + 5 * (v - r.from) / Math.max(1e-3, r.to - r.from)));
        this.moving = true;
      }
      if (key) slots.push({ key, turn: (angle + wobble) * 2 * Math.PI });
    }
    const f = p.main.get('Frost'), fr = f && this.rangeAt(f, this.read(p.f, f));
    const frost = !f ? 0 : fr && /^(on|in|frost)$/i.test(fr.name) ? 1 : fr && /^(off|open|out|no frost)$/i.test(fr.name) ? 0 : this.read(p.f, f);
    const pc = p.main.get('Prism'), pr = pc && this.rangeAt(pc, this.read(p.f, pc));
    const prism = pr && !/^(out|open|off|no\b.*|none)$/i.test(pr.name);
    const facets = prism ? Math.max(3, Math.min(5, Number(/\d+/.exec(pr.name)?.[0] ?? 3))) : 1;
    const spin = prism ? this.turnOf(p, SPINS.test(pr.name) ? ['Prism'] : ['PrismRotation', 'Prism1Pos', 'Prism1PosRotate'], dt) : 0;
    if (!slots.length && !frost && !prism) return;
    const change = <B extends Beam>(b: B): B[] => {
      const wide = b.tan * (1 + frost * 0.6) + frost * 0.05, gobo = slots.length ? { slots, blur: frost } : undefined;
      const one = { ...b, tan: wide, gobo };
      if (!prism) return [one];
      const up = cross(b.dir, b.side);
      return Array.from({ length: facets }, (_, i) => {
        const a = (spin + i / facets) * 2 * Math.PI, k = b.tan * 0.95, x = Math.cos(a) * k, y = Math.sin(a) * k;
        const d = b.dir.map((v, j) => v + b.side[j] * x + up[j] * y) as V3, n = Math.hypot(...d);
        return { ...one, dir: [d[0] / n, d[1] / n, d[2] / n] as V3, flux: b.flux * 1.6 / facets };
      });
    };
    beams.push(...beams.splice(from).flatMap(change));
    lights.push(...lights.splice(lightsFrom).flatMap(change));
  }

  /** What to draw at time t; `dt` seconds since the last frame. */
  frame(t: number, dt: number): { beams: Beam[]; lights: Light[]; bodies: Body[]; meshes: MeshPart[]; aims: Aim[] } {
    const beams: Beam[] = [], lights: Light[] = [], bodies: Body[] = [], meshes: MeshPart[] = [], aims: Aim[] = [];
    this.moving = false;
    // DMX comes 30 times a second: glide to it, so 60 pictures a second look smooth.
    const k = 1 - Math.exp(-dt / 0.04);
    const glide = (from: number, to: number) => { const d = to - from; if (Math.abs(d) < 0.02) return to; this.moving = true; return from + d * k; };
    for (const p of this.placed) {
      p.pan = glide(p.pan, p.toPan); p.tilt = glide(p.tilt, p.toTilt); p.angle = p.toAngle.map((a, i) => glide(p.angle[i], a));
      const b = beams.length, l = lights.length;
      const aim = this.lamp(p, t, beams, lights, bodies, meshes), selected = this.selected.has(p.f.id);
      if (aim && (this.lines === 'all' || (this.lines === 'selected' && selected))) aims.push({ ...aim, selected });
      if (p.units.length === 1 && lights.length > l) this.optics(p, t, dt, beams, b, lights, l);
    }
    return { beams, lights, bodies, meshes, aims };
  }

  /** One fixture as it stands and shines now; gives back where it points. */
  private lamp(p: Placed, t: number, beams: Beam[], lights: Light[], bodies: Body[], meshes: MeshPart[]): Omit<Aim, 'selected'> | null {
    const { f, size } = p, { lens, lumens } = f.look, flux = lumens * FLUX;
    const on = this.selected.has(f.id);
    const grey: V3 = on ? [0.5, 0.4, 0.02] : [0.055, 0.055, 0.06], dark: V3 = on ? [0.35, 0.27, 0.01] : [0, 0, 0];
    const main = p.main.get('Dimmer');
    const level = (main ? this.read(f, main) : 1) * this.shutter(p, t, p.main.get('Shutter'));
    // Colour wheels tint the light.
    const wheels = (cs: Map<string, ChannelDef>, start: V3 = [1, 1, 1]): V3 => {
      const out: V3 = [...start];
      for (const w of ['ColorWheel', 'Color2']) {
        const c = cs.get(w);
        if (!c) continue;
        const v = this.read(f, c);
        const hex = c.ranges?.find((r) => v >= r.from - 0.002 && v <= r.to + 0.002)?.color;
        if (hex) for (let i = 0; i < 3; i++) out[i] *= (parseInt(hex.slice(1 + 2 * i, 3 + 2 * i), 16) / 255) ** 2.2;
      }
      return out;
    };
    const mainTint = wheels(p.main);
    const colors = p.units.map((u): V3 => {
      // A cell's own shutter and wheel only touch that cell.
      const tint = wheels(u.own, mainTint);
      const own = level * (u.dim && u.dim !== main ? this.read(f, u.dim) : 1) * this.shutter(p, t, u.own.get('Shutter'));
      if (!u.r && !u.w) return [tint[0] * own, tint[1] * own, tint[2] * own];
      const w = this.read(f, u.w), a = this.read(f, u.a), uv = this.read(f, u.uv), y = this.read(f, u.lime);
      return [(this.read(f, u.r) + w + a + uv * 0.2 + y * 0.6) * own, (this.read(f, u.g) + w * 0.95 + a * 0.45 + y) * own, (this.read(f, u.b) + w * 0.85 + uv * 0.7) * own];
    });
    const lit = (c: V3) => c[0] + c[1] + c[2] > 0.004;
    const tans = p.angle.map((a) => Math.tan((a / 2) * D2R));

    const box = (pos: V3, rot: Rot, sz: V3, round = false) => bodies.push({ round, pos, rot, size: sz, color: grey, glow: dark });
    // The real thing from the GDTF file.
    const real = this.bodies.get(f.body), cells = real && (p.shape === 'box' ? [] : lensesOf(real, colors.length));
    if (real && cells) {
      const pose = posed(real, p.pan, p.tilt).map((q) => ({ rot: mul(p.rot, q.rot), at: add(p.pos, mulV(p.rot, q.at)) }));
      real.corners.slice(0, 3).forEach((n, part) => { if (n) meshes.push({ key: f.body, part, pos: pose[part].at, rot: pose[part].rot, color: grey, glow: dark }); });
      const inCell: Beam[] = [];
      cells.forEach((ls, i) => {
        if (!ls.length) return;
        // Another cell's dimmer and shutter may work on this one.
        const under = (ls[0].masters ?? []).map((m) => p.units[m - 1]).reduce((v, u) => (u ? v * (u.dim ? this.read(f, u.dim) : 1) * this.shutter(p, t, u.own.get('Shutter')) : v), 1);
        const c = colors[i].map((v) => v * under) as V3, glow = (k: number): V3 => [c[0] * k, c[1] * k, c[2] * k];
        const q = pose[ls[0].part], dir = mulV(q.rot, ls[0].dir), at = ls.map((l) => add(pose[l.part].at, mulV(pose[l.part].rot, l.at)));
        let tube = false;
        ls.forEach((l, k) => {
          const w = pose[l.part].rot;
          if (l.mesh !== undefined) { meshes.push({ key: f.body, part: l.mesh, pos: pose[l.part].at, rot: w, color: [0.15, 0.15, 0.17], glow: glow(2) }); return; }
          const long = l.size && Math.max(l.size[0], l.size[2]) > 4 * Math.min(l.size[0], l.size[2]);
          bodies.push({ round: !l.size, pos: add(at[k], mulV(w, [l.dir[0] * 0.004, l.dir[1] * 0.004, l.dir[2] * 0.004])), rot: w, size: l.size ?? [l.radius * 2, 0.01, l.radius * 2], color: [0.15, 0.15, 0.17], glow: glow(long ? 1.6 : cells.length > 1 ? 2 : 4) });
          if (long && !l.glow && f.look.beam >= 90) {
            tube = true;
            const x = l.size![0] >= l.size![2];
            if (lit(c)) lights.push({ pos: at[k], dir, side: mulV(w, l.side), color: c, lens: l.radius, tan: Math.min(5, tans[i]), flux, axis: x ? mulV(w, l.side) : w[2], half: Math.max(l.size![0], l.size![2]) / 2 });
          }
        });
        // A glowing ring is seen, but throws no beam.
        const mids = ls.flatMap((l, k) => (l.glow ? [] : [{ at: at[k], radius: l.radius }]));
        if (tube || !lit(c) || !mids.length) return;
        // Several lenses of one cell shine as one beam as wide as all of them.
        const mid = mids.map((m) => m.at).reduce(add).map((v) => v / mids.length) as V3;
        const wide = Math.max(...mids.map((m) => Math.hypot(m.at[0] - mid[0], m.at[1] - mid[1], m.at[2] - mid[2]) + m.radius));
        inCell.push({ pos: mid, dir, side: mulV(q.rot, ls[0].side), color: c, lens: wide, tan: tans[i], flux: flux * mids.length });
      });
      beams.push(...inCell);
      // On the surfaces, up to four neighbours share one light; one each would cost more than it shows.
      const share = cells.length > 4 ? 4 : 1;
      for (let i = 0; i < inCell.length; i += share) {
        const some = inCell.slice(i, i + share), first = some[0], last = some[some.length - 1];
        const sum = some.reduce((a, b) => add(a, b.color), [0, 0, 0] as V3), gap = sub(last.pos, first.pos), long = Math.hypot(...gap);
        lights.push({ ...first, pos: [first.pos[0] + gap[0] / 2, first.pos[1] + gap[1] / 2, first.pos[2] + gap[2] / 2], color: sum, lens: Math.max(first.lens, long ? 0.1 : 0), axis: long ? [gap[0] / long, gap[1] / long, gap[2] / long] : [1, 0, 0], half: long / 2 });
      }
      const every = cells.flat(), beaming = every.filter((l) => !l.glow), all = beaming.length ? beaming : every, first = all[0];
      return { dir: mulV(pose[first.part].rot, first.dir), pos: all.map((l) => add(pose[l.part].at, mulV(pose[l.part].rot, l.at))).reduce(add).map((v) => v / all.length) as V3 };
    }
    if (p.shape === 'box') { box(p.pos, p.rot, size); return null; }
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
          if (lit(c)) lights.push({ pos: at(i), dir: down, side: p.rot[0], color: c, lens, tan: Math.min(5, tans[i]), flux, axis: long, half });
        });
        return { pos: p.pos, dir: down };
      }
      const d = Math.min(lens * 2.2, Math.max(size[0], size[2]) / n * 0.9);
      colors.forEach((c, i) => {
        bodies.push({ round: true, pos: at(i), rot: p.rot, size: [d, 0.006, d], color: [0.2, 0.2, 0.2], glow: [c[0] * 2, c[1] * 2, c[2] * 2] });
        if (lit(c)) beams.push({ pos: at(i), dir: down, side: p.rot[0], color: c, lens, tan: tans[i], flux });
      });
      // Four cells share one light on the surfaces; one light each would cost more than it shows.
      for (let i = 0; i < n; i += 4) {
        const sum: V3 = [0, 0, 0], part = colors.slice(i, i + 4);
        for (const c of part) for (let j = 0; j < 3; j++) sum[j] += c[j];
        if (lit(sum)) lights.push({ pos: at(i + (part.length - 1) / 2), dir: down, side: p.rot[0], color: sum, lens: 0.1, tan: tans[i], flux, axis: long, half: (half * part.length) / n });
      }
      return { pos: p.pos, dir: down };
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
      const b = { pos: front, dir, side: rot[0], color: c, lens, tan: tans[0], flux };
      beams.push(b);
      lights.push({ ...b, axis: [1, 0, 0], half: 0 });
    }
    return { pos: front, dir };
  }
}
