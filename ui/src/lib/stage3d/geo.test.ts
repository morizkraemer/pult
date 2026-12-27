import { describe, expect, it } from 'vitest';
import { posed, type TypeBody } from './body';
import { add, evenly, facing, frame, hitBox, mulV, newRow, onPlane, project, rayAt, rotX, rotY, thru, toShow, toView, turned, type Camera, type V3 } from './geo';

const cam: Camera = { yaw: 30, pitch: 20, dist: 12, target: [1, 2, -1] };
const near = (a: number[], b: number[]) => a.forEach((v, i) => expect(v).toBeCloseTo(b[i], 5));

describe('3D window geometry', () => {
  it('turns fixtures the way the MA3 manual says', () => {
    const top = (r: V3) => toShow(mulV(turned(r), toView([0, 0, 1])));
    near(top([90, 0, 0]), [0, -1, 0]); // Rot X + : top goes downstage
    near(top([0, 90, 0]), [1, 0, 0]); // Rot Y + : top goes to stage left
    near(toShow(mulV(turned([0, 0, 90]), toView([1, 0, 0]))), [0, 1, 0]); // Rot Z + : counter-clockwise from above
  });
  it('stage left is on the right seen from the audience, upstage further away', () => {
    const c = frame([], 1.6), a = project(c, 800, 500, toView([2, 0, 3]))!, b = project(c, 800, 500, toView([-2, 0, 3]))!, far = project(c, 800, 500, toView([2, 5, 3]))!;
    expect(a[0]).toBeGreaterThan(b[0]);
    expect(far[2]).toBeGreaterThan(a[2]);
  });
  it('a ray through a projected point goes back through that point', () => {
    for (const p of [[2, 3, -4], [-3, 0.5, 1]] as V3[]) {
      const [x, y] = project(cam, 900, 500, p)!;
      for (const axis of [0, 1, 2] as const) near(onPlane(rayAt(cam, 900, 500, x, y), axis, p[axis])!, p);
      expect(hitBox(rayAt(cam, 900, 500, x, y), p, turned([10, 20, 30]), [0.2, 0.2, 0.2])).not.toBeNull();
      expect(hitBox(rayAt(cam, 900, 500, x + 80, y), p, turned([10, 20, 30]), [0.2, 0.2, 0.2])).toBeNull();
    }
  });
  it('drags in the plane the view faces', () => {
    expect([facing({ ...cam, pitch: 89 }), facing({ ...cam, yaw: 0, pitch: 8 }), facing({ ...cam, yaw: 90, pitch: 8 })]).toEqual([1, 2, 0]);
  });
  it('frames every point, from each side', () => {
    const ps: V3[] = [[-6, 4, 2], [6, 5, -5], [0, 0, 3]];
    for (const [y, p] of [[0, 8], [90, 8], [0, 89]]) for (const q of ps) {
      const s = project(frame(ps, 1.5, y, p), 900, 600, q)!;
      expect(s[0] > 0 && s[0] < 900 && s[1] > 0 && s[1] < 600).toBe(true);
    }
  });
  it('a real head pans and tilts like the simple one, about its own axes', () => {
    const b: TypeBody = { pan: { at: [0, -0.1, 0], axis: [0, 1, 0] }, tilt: { at: [0, -0.3, 0], axis: [1, 0, 0] }, lenses: [], corners: [] };
    const [still, yoke, head] = posed(b, 40, 70);
    near(still.at, [0, 0, 0]);
    near(add(yoke.at, mulV(yoke.rot, [0, -0.3, 0])), [0, -0.3, 0]); // the tilt axis stays where it is
    near(mulV(head.rot, [0, -1, 0]), mulV(rotY(40), mulV(rotX(70), [0, -1, 0])));
    near(add(head.at, mulV(head.rot, [0, -0.3, 0])), [0, -0.3, 0]);
  });
  it('spreads and places rows', () => {
    expect(thru(-3, 3, 4)).toEqual([-3, -1, 1, 3]);
    expect(evenly([[0, 0, 4], [9, 9, 9], [4, 2, 4]])).toEqual([[0, 0, 4], [2, 1, 4], [4, 2, 4]]);
    const a = newRow(5, []);
    expect(a.map((p) => p[0])).toEqual([-2, -1, 0, 1, 2]);
    expect(newRow(3, a)[0][1]).toBe(1); // not into the row that hangs there
  });
});
