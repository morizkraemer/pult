import { describe, expect, it } from 'vitest';
import {
  DEFAULT_GRID, DEFAULT_VIEWS, defaultScreen, fitGrid, fits, fitScreen, growFrom, maximize, offSquare, placeMoved, placeResized, readScreen, readViews,
  sanitize, scaleWindows, screenFromQuery, storeView, firstFreeView, type WindowSpec,
} from './layout';

const g = { cols: 10, rows: 6 };
const A = { x: 0, y: 0, w: 4, h: 3 };
const B = { x: 6, y: 0, w: 4, h: 6 };

describe('grid geometry', () => {
  it('grows a new window from a tapped cell into free space', () => {
    expect(growFrom(4, 0, g, [A, B])).toEqual({ x: 4, y: 0, w: 2, h: 6 });
    expect(growFrom(0, 3, g, [A, B])).toEqual({ x: 0, y: 3, w: 6, h: 3 });
    expect(growFrom(1, 1, g, [A, B])).toBeNull();
  });

  it('keeps size on a free drop, shrinks against a neighbour, refuses a full spot', () => {
    expect(placeMoved({ x: 0, y: 3, w: 4, h: 3 }, g, [A, B])).toEqual({ x: 0, y: 3, w: 4, h: 3 });
    expect(placeMoved({ x: 3, y: 3, w: 4, h: 3 }, g, [A, B])).toEqual({ x: 3, y: 3, w: 3, h: 3 });
    expect(placeMoved({ x: 7, y: 1, w: 2, h: 2 }, g, [A, B])).toBeNull();
    // Dragged past the edge: clamped back in.
    expect(placeMoved({ x: -2, y: 5, w: 3, h: 3 }, g, [])).toEqual({ x: 0, y: 3, w: 3, h: 3 });
  });

  it('stops a resize at the next window', () => {
    expect(placeResized(A, 9, 3, g, [B])).toEqual({ x: 0, y: 0, w: 6, h: 3 });
    expect(placeResized(A, 2, 2, g, [B])).toEqual({ x: 0, y: 0, w: 2, h: 2 });
    expect(placeResized(A, 1, 1, g, [B], { w: 3, h: 2 })).toEqual({ x: 0, y: 0, w: 3, h: 2 });
  });

  it('lets a pool go one cell wide but never 1 x 1 (title plus one object)', () => {
    const pool = { w: 1, h: 1, cells: 2 };
    expect(placeResized(A, 1, 6, g, [B], pool)).toEqual({ x: 0, y: 0, w: 1, h: 6 });
    expect(placeResized(A, 1, 1, g, [B], pool)).toEqual({ x: 0, y: 0, w: 1, h: 2 });
    // At the bottom of the grid it grows right instead.
    const low = { x: 0, y: g.rows - 1, w: 3, h: 1 };
    expect(placeResized(low, 1, 1, g, [], pool)).toEqual({ x: 0, y: g.rows - 1, w: 2, h: 1 });
  });

  it('maximizes into the free space around a window', () => {
    expect(maximize(A, g, [B])).toEqual({ x: 0, y: 0, w: 6, h: 6 });
  });

  it('scales a view to another grid without overlaps', () => {
    const ws: WindowSpec[] = [{ id: 'a', type: 'groups', ...A }, { id: 'b', type: 'views', ...B }];
    const out = scaleWindows(ws, g, { cols: 20, rows: 12 });
    expect(out.map(({ x, y, w, h }) => ({ x, y, w, h }))).toEqual([{ x: 0, y: 0, w: 8, h: 6 }, { x: 12, y: 0, w: 8, h: 12 }]);
    const small = scaleWindows(ws, g, { cols: 3, rows: 2 });
    for (const w of small) expect(fits(w, { cols: 3, rows: 2 }, small.filter((o) => o !== w))).toBe(true);
  });

  it('fills any area with nearly square cells', () => {
    for (const area of [{ w: 1354, h: 552 }, { w: 1354, h: 618 }, { w: 1354, h: 820 }, { w: 1834, h: 798 }, { w: 2474, h: 1158 }, { w: 938, h: 486 }, { w: 724, h: 798 }]) {
      expect(offSquare(fitGrid(undefined, area), area)).toBeLessThan(0.03);
      expect(offSquare(fitGrid(24, area), area)).toBeLessThan(0.08);
    }
    expect(fitGrid(27, { w: 1354, h: 552 })).toEqual({ cols: 27, rows: 11 });
  });

  it('keeps every window, gap and shared edge, however short the area', () => {
    for (const v of DEFAULT_VIEWS) for (const h of [150, 300, 552, 754, 1100]) {
      const s = { ...defaultScreen(1, [v]), windows: v.windows, grid: v.grid };
      const f = fitScreen(s, { w: 1354, h });
      expect(f.windows.map((w) => w.id)).toEqual(v.windows.map((w) => w.id));
      for (const w of f.windows) expect(fits(w, f.grid, f.windows.filter((o) => o !== w))).toBe(true);
      // The default views leave no cell empty; neither does the fitted one.
      expect(f.windows.reduce((a, w) => a + w.w * w.h, 0)).toBe(f.grid.cols * f.grid.rows);
    }
  });

  it('does not lose one-row windows when there are fewer rows', () => {
    const ws: WindowSpec[] = Array.from({ length: 6 }, (_, y) => ({ id: `r${y}`, type: 'groups', x: 0, y, w: 20, h: 1 }));
    expect(scaleWindows(ws, { cols: 20, rows: 11 }, { cols: 27, rows: 7 })).toHaveLength(6);
  });

  it('picks cells that hold a name until a screen has its own number', () => {
    expect(fitGrid(undefined, { w: 1354, h: 618 }).cols).toBe(22);
    expect(fitGrid(undefined, { w: 1834, h: 798 }).cols).toBe(25);
    expect(fitGrid(undefined, { w: 938, h: 486 }).cols).toBe(15);
    expect(readScreen({ 'screen.1': { grid: DEFAULT_GRID, windows: [] } }, 1, []).across).toBeUndefined();
    expect(readScreen({ 'screen.1': { grid: DEFAULT_GRID, across: 24, windows: [] } }, 1, []).across).toBe(24);
  });

  it('sanitize drops overlapping leftovers', () => {
    const ws: WindowSpec[] = [{ id: 'a', type: 'groups', ...A }, { id: 'b', type: 'views', x: 1, y: 1, w: 2, h: 2 }];
    expect(sanitize(ws, g).map((w) => w.id)).toEqual(['a']);
  });

  it('default views fit the default grid', () => {
    for (const v of DEFAULT_VIEWS) expect(sanitize(v.windows, DEFAULT_GRID)).toHaveLength(v.windows.length);
  });
});

describe('show storage', () => {
  it('uses default views and screen 1 layout for a new show', () => {
    const views = readViews(undefined);
    expect(views.map((v) => v.name)).toEqual(['Program', 'Playback', 'Phaser', 'Cues', 'Tracking', 'Shapes']);
    const s1 = readScreen(undefined, 1, views);
    expect(s1.view).toBe(1);
    expect(s1.windows).toHaveLength(5);
    expect(s1.buttons.slice(0, 5)).toEqual([1, 2, 3, 4, 5]);
    expect(readScreen(undefined, 2, views).windows).toEqual([]);
  });

  it('reads stored screens defensively', () => {
    const ui = { views: [{ id: 3, name: 'Busk', grid: { cols: 4, rows: 4 }, windows: [{ id: 'x', type: 'clock', x: 0, y: 0, w: 9, h: 9 }] }],
      'screen.2': { grid: { cols: 8, rows: 6 }, windows: 'nonsense', bars: { commandLine: false }, buttons: [3] } };
    const views = readViews(ui);
    expect(views[0].windows[0]).toMatchObject({ w: 4, h: 4 });
    const s = readScreen(ui, 2, views);
    expect(s.grid).toEqual({ cols: 8, rows: 6 });
    expect(s.windows).toEqual([]);
    expect(s.bars).toEqual({ viewBar: true, commandLine: false, encoderBar: false, playbackBar: true });
    expect(s.buttons).toHaveLength(10);
  });

  it('stores and numbers views', () => {
    const s = readScreen(undefined, 1, DEFAULT_VIEWS);
    const v = storeView(DEFAULT_VIEWS, 6, 'Busk', s);
    expect(v.map((x) => x.id)).toEqual([1, 2, 3, 4, 5, 6]);
    expect(storeView(v, 1, undefined, s).find((x) => x.id === 1)?.name).toBe('Program');
    expect(firstFreeView(v)).toBe(7);
  });

  it('reads ?screen=', () => {
    expect(screenFromQuery('?screen=3')).toBe(3);
    expect(screenFromQuery('?a=1&screen=0')).toBeNull();
    expect(screenFromQuery('')).toBeNull();
  });
});

describe('Sequence sheet migration (13 Dec: Cue sheet and Sequence sheet merged)', () => {
  const ui = (windows: unknown[]) => ({ views: [{ id: 1, name: 'V', grid: { cols: 20, rows: 11 }, windows }] });
  it('turns an old Cue sheet into a Sequence sheet with every panel', () => {
    const w = readViews(ui([{ id: 'w1', type: 'cue-sheet', x: 0, y: 0, w: 10, h: 6, settings: { sequence: 3 } }]))[0].windows[0];
    expect(w).toMatchObject({ type: 'sequence-sheet', settings: { sequence: 3, panels: 'all' } });
  });
  it('turns a Forms window into the Shapes pool in the same place', () => {
    const w = readViews(ui([{ id: 'w1', type: 'phaser-forms', x: 2, y: 5, w: 8, h: 3 }]))[0].windows[0];
    expect(w).toMatchObject({ type: 'shapes', x: 2, y: 5, w: 8, h: 3 });
  });
  it('turns an old playback Sequence sheet into the cue list only, tap again = Go to', () => {
    const w = readViews(ui([{ id: 'w1', type: 'sequence-sheet', x: 0, y: 0, w: 6, h: 6 }]))[0].windows[0];
    expect(w.settings).toEqual({ panels: 'list', tap: 'goto' });
  });
  it('leaves a new Sequence sheet as it is', () => {
    const w = readViews(ui([{ id: 'w1', type: 'sequence-sheet', x: 0, y: 0, w: 6, h: 6, settings: { panels: 'lines' } }]))[0].windows[0];
    expect(w.settings).toEqual({ panels: 'lines' });
  });
});
