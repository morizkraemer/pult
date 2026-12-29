// 3D window: the geometry the page and the drawing worker share.
//
// The show stores positions the MA3 way: x to stage left (right, seen from
// the audience), y upstage, z up. The drawing works with y up and z towards
// the audience; toView / turned translate.

export type V3 = [number, number, number];
/** Column vectors of a rotation: x, y, z axis. */
export type Rot = [V3, V3, V3];
/** Turned around the target; the audience is at yaw 0. Drawing coordinates. */
export interface Camera { yaw: number; pitch: number; dist: number; target: V3 }

const D2R = Math.PI / 180;
export const add = (a: V3, b: V3): V3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const mulV = (m: Rot, v: V3): V3 => [
  m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
  m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
  m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2]];
export const mul = (a: Rot, b: Rot): Rot => [mulV(a, b[0]), mulV(a, b[1]), mulV(a, b[2])];
export const rotX = (d: number): Rot => { const c = Math.cos(d * D2R), s = Math.sin(d * D2R); return [[1, 0, 0], [0, c, s], [0, -s, c]]; };
export const rotY = (d: number): Rot => { const c = Math.cos(d * D2R), s = Math.sin(d * D2R); return [[c, 0, -s], [0, 1, 0], [s, 0, c]]; };
export const rotZ = (d: number): Rot => { const c = Math.cos(d * D2R), s = Math.sin(d * D2R); return [[c, s, 0], [-s, c, 0], [0, 0, 1]]; };

/** Turned by `d` degrees about `a` (length 1). */
export const rotAbout = (a: V3, d: number): Rot => {
  const c = Math.cos(d * D2R), s = Math.sin(d * D2R), k = 1 - c, [x, y, z] = a;
  return [[c + x * x * k, x * y * k + z * s, x * z * k - y * s], [x * y * k - z * s, c + y * y * k, y * z * k + x * s], [x * z * k + y * s, y * z * k - x * s, c + z * z * k]];
};
export const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const sub = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];

export const toView = (p: V3): V3 => [p[0], p[2], -p[1]];
export const toShow = (p: V3): V3 => [p[0], -p[2], p[1]];
/** A show rotation (x first, then y, then z) in drawing coordinates. */
export const turned = (r: V3 | null | undefined): Rot => (r ? mul(mul(rotY(r[2]), rotZ(-r[1])), rotX(r[0])) : rotX(0));

/** Where the camera is and which way it looks: forward, right, up. */
export function eyeOf(c: Camera): { eye: V3; fwd: V3; right: V3; up: V3 } {
  const y = c.yaw * D2R, p = c.pitch * D2R;
  const fwd: V3 = [-Math.sin(y) * Math.cos(p), -Math.sin(p), -Math.cos(y) * Math.cos(p)];
  const right: V3 = [Math.cos(y), 0, -Math.sin(y)];
  const up: V3 = [right[1] * fwd[2] - right[2] * fwd[1], right[2] * fwd[0] - right[0] * fwd[2], right[0] * fwd[1] - right[1] * fwd[0]];
  return { eye: [c.target[0] - fwd[0] * c.dist, c.target[1] - fwd[1] * c.dist, c.target[2] - fwd[2] * c.dist], fwd, right, up };
}
/** Zoom of the lens per axis: 45° high; in a narrow window 45° wide, so the stage stays in the picture. */
export function lens(aspect: number): [number, number] {
  const g = 1 / Math.tan(Math.PI / 8), y = aspect < 1.2 ? (g * aspect) / 1.2 : g;
  return [y / aspect, y];
}

/** A point (drawing coordinates) on a w x h window, and how far away it is; null behind the camera. */
export function project(c: Camera, w: number, h: number, p: V3): [number, number, number] | null {
  const { eye, fwd, right, up } = eyeOf(c), [lx, ly] = lens(w / h);
  const d: V3 = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]], z = dot(d, fwd);
  if (z < 0.1) return null;
  return [(1 + (dot(d, right) * lx) / z) * (w / 2), (1 - (dot(d, up) * ly) / z) * (h / 2), z];
}
export interface Ray { eye: V3; dir: V3 }
export function rayAt(c: Camera, w: number, h: number, x: number, y: number): Ray {
  const { eye, fwd, right, up } = eyeOf(c), [lx, ly] = lens(w / h);
  const a = ((x / w) * 2 - 1) / lx, b = (1 - (y / h) * 2) / ly;
  return { eye, dir: [fwd[0] + right[0] * a + up[0] * b, fwd[1] + right[1] * a + up[1] * b, fwd[2] + right[2] * a + up[2] * b] };
}
/** Where a ray meets the plane across `axis` (0 x, 1 height, 2 depth) at `at`; null when it doesn't within 100 m. */
export function onPlane(r: Ray, axis: 0 | 1 | 2, at: number): V3 | null {
  const t = (at - r.eye[axis]) / r.dir[axis];
  return t > 0 && t < 100 ? add(r.eye, [r.dir[0] * t, r.dir[1] * t, r.dir[2] * t]) : null;
}
/** The plane a drag moves in: the one the view faces most (from above: the floor plan; from the front: sideways and up). */
export const facing = (c: Camera): 0 | 1 | 2 => (Math.abs(c.pitch) > 35 ? 1 : Math.abs(Math.sin(c.yaw * D2R)) > 0.71 ? 0 : 2);
/** Distance along a ray to a turned box around `pos` (drawing coordinates); null = missed. */
export function hitBox(r: Ray, pos: V3, rot: Rot, size: V3): number | null {
  const q: V3 = [r.eye[0] - pos[0], r.eye[1] - pos[1], r.eye[2] - pos[2]];
  let near = 0, far = Infinity;
  for (let i = 0; i < 3; i++) {
    const o = dot(q, rot[i]), d = dot(r.dir, rot[i]), s = size[i] / 2;
    if (Math.abs(d) < 1e-9) { if (Math.abs(o) > s) return null; continue; }
    const a = (-s - o) / d, b = (s - o) / d;
    near = Math.max(near, Math.min(a, b)); far = Math.min(far, Math.max(a, b));
  }
  return near <= far ? near : null;
}

/** The view (the audience's when not given) with all these points (drawing coordinates) in the picture; `floor`: and the floor below them. */
export function frame(points: V3[], aspect: number, yaw = 0, pitch = 8, floor = true): Camera {
  const ps: V3[] = points.length ? points : [[-4, 0, 2], [4, 4, -4]];
  const lo = [0, 1, 2].map((i) => Math.min(...ps.map((p) => p[i]))), hi = [0, 1, 2].map((i) => Math.max(...ps.map((p) => p[i])));
  if (floor) lo[1] = Math.min(lo[1], 0);
  const cam: Camera = { yaw, pitch, dist: 4, target: [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, (lo[2] + hi[2]) / 2] };
  const corners = [0, 1, 2, 3, 4, 5, 6, 7].map((k): V3 => [k & 1 ? hi[0] : lo[0], k & 2 ? hi[1] : lo[1], k & 4 ? hi[2] : lo[2]]);
  const fits = () => corners.every((p) => { const q = project(cam, aspect, 1, p); return !!q && q[0] > 0.06 * aspect && q[0] < 0.94 * aspect && q[1] > 0.08 && q[1] < 0.92; });
  while (!fits() && cam.dist < 60) cam.dist *= 1.08;
  return cam;
}

// ---- Setup: placing several fixtures. Show coordinates.

const cm = (v: number) => Math.round(v * 100) / 100 + 0; // no -0
/** n values from a to b, both ends included (Thru over a selection). */
export const thru = (a: number, b: number, n: number): number[] => Array.from({ length: n }, (_, i) => cm(n > 1 ? a + ((b - a) * i) / (n - 1) : a));
/** The positions in one straight line with even gaps between the first and the last. */
export function evenly(ps: V3[]): V3[] {
  const a = ps[0], b = ps[ps.length - 1];
  const [x, y, z] = [0, 1, 2].map((i) => thru(a[i], b[i], ps.length));
  return ps.map((_, i) => [x[i], y[i], z[i]]);
}
/** Spots for fixtures without a position: a row across the stage, 4 m up, with 1 m gaps (closer when 12 m is not enough). Clear of rows already there. */
export function newRow(n: number, taken: V3[]): V3[] {
  const half = Math.min(6, (n - 1) / 2);
  let y = 0;
  while (taken.some((p) => Math.abs(p[1] - y) < 0.5 && Math.abs(p[2] - 4) < 0.5 && Math.abs(p[0]) <= half + 0.5)) y += 1;
  return thru(-half, half, n).map((x) => [x, y, 4]);
}
/** 0.1 m steps for dragging. */
export const snapped = (v: number) => Math.round(v * 10) / 10;

/** Which two axes an arrangement uses (MA3 Axis Group Type): lying flat, upright across the stage, upright along its depth. */
export type Plane = 'floor' | 'front' | 'side';
/** MA3 Setup > Arrangement: the selected fixtures as a grid or a circle around `center`. */
export interface Arrangement {
  kind: 'grid' | 'circle'; plane: Plane; center: V3;
  /** Grid: fixtures in a row, metres between them and between rows; which way it fills. */
  columns: number; gapX: number; gapY: number; down: boolean; flipX: boolean; flipY: boolean;
  /** Circle: metres, how much further out the last one is (spiral), degrees counter-clockwise from the right. */
  radius: number; grow: number; start: number; range: number;
  /** Circle: bases turned to the centre, plus so many degrees; null = left as they are. */
  face: number | null;
}
const AXES: Record<Plane, [0 | 1 | 2, 0 | 1 | 2]> = { floor: [0, 1], front: [0, 2], side: [1, 2] };
const upright = (d: number) => { const r = ((cm(d) % 360) + 360) % 360; return r > 180 ? r - 360 : r; };
/** Where n fixtures go, in selection order. A grid starts at the top left (floor: upstage, stage right). */
export function arranged(a: Arrangement, rotations: (V3 | null | undefined)[]): { position: V3; rotation: V3 | null }[] {
  const n = rotations.length, [u, v] = AXES[a.plane];
  const put = (x: number, y: number): V3 => { const p = [...a.center] as V3; p[u] = cm(p[u] + x); p[v] = cm(p[v] + y); return p; };
  if (a.kind === 'grid') {
    const columns = Math.max(1, Math.min(n, a.columns)), rows = Math.ceil(n / columns);
    return rotations.map((r, i) => {
      let x = a.down ? Math.floor(i / rows) : i % columns, y = a.down ? i % rows : Math.floor(i / columns);
      if (a.flipX) x = columns - 1 - x;
      if (a.flipY) y = rows - 1 - y;
      return { position: put((x - (columns - 1) / 2) * a.gapX, ((rows - 1) / 2 - y) * a.gapY), rotation: r ?? null };
    });
  }
  // Whole turns close the circle: the last one doesn't land on the first.
  const steps = a.range % 360 === 0 ? n : Math.max(1, n - 1);
  return rotations.map((r, i) => {
    const angle = a.start + (a.range * i) / steps, out = a.radius + (n > 1 ? (a.grow * i) / (n - 1) : 0);
    let rotation = r ?? null;
    if (a.face !== null) {
      const old = r ?? [0, 0, 0];
      // Flat: turned about its hanging point. Upright: it shines at the centre.
      rotation = a.plane === 'floor' ? [old[0], old[1], upright(angle - 90 + a.face)] : a.plane === 'front' ? [0, upright(90 - angle + a.face), 0] : [upright(angle - 90 + a.face), 0, 0];
    }
    return { position: put(out * Math.cos(angle * D2R), out * Math.sin(angle * D2R)), rotation };
  });
}
