import { describe, expect, it } from 'vitest';
import { idleTools, moveCells, runTool, type Cell3, type ToolId } from './gridTools';

const all = new Set<number>();
const run = (id: ToolId, cells: Cell3[], picked: ReadonlySet<number> = all) => runTool(id, cells, picked);
// 1 2 3
//   4 5
const L: Cell3[] = [[1, 0, 0, 0], [2, 1, 0, 0], [3, 2, 0, 0], [4, 1, 1, 0], [5, 2, 1, 0]];

describe('selection grid tools', () => {
  it('puts everything in one line', () => {
    const c: Cell3[] = [[10, 0, 0, 0], [2, 1, 0, 0], [3, 0, 1, 0]];
    expect(run('byId', c)).toEqual([[10, 2, 0, 0], [2, 0, 0, 0], [3, 1, 0, 0]]);
    expect(run('rows', c)).toEqual([[10, 0, 0, 0], [2, 1, 0, 0], [3, 2, 0, 0]]);
    expect(run('cols', c)).toEqual([[10, 0, 0, 0], [2, 2, 0, 0], [3, 1, 0, 0]]);
  });
  it('sorts cells of a fixture by number, .2 before .10', () => {
    const c: Cell3[] = [['1.10', 0, 0, 0], ['1.2', 1, 0, 0], ['1.1', 2, 0, 0]];
    expect(run('byId', c).map((x) => x[1])).toEqual([2, 1, 0]);
  });
  it('closes gaps in place, and moves to 0 / 0', () => {
    const c: Cell3[] = [[1, 2, 1, 1], [2, 5, 1, 1], [3, 5, 4, 3]];
    expect(run('gaps', c)).toEqual([[1, 2, 1, 1], [2, 3, 1, 1], [3, 3, 2, 2]]);
    expect(run('offset', c)).toEqual([[1, 0, 0, 0], [2, 3, 0, 0], [3, 3, 3, 2]]);
  });
  it('aligns rows', () => {
    const c: Cell3[] = [[1, 0, 0, 0], [2, 1, 0, 0], [3, 2, 0, 0], [4, 0, 1, 0]];
    expect(run('right', c)[3]).toEqual([4, 2, 1, 0]);
    expect(run('centre', c)[3]).toEqual([4, 1, 1, 0]);
    expect(run('left', L)[3]).toEqual([4, 0, 1, 0]);
  });
  it('turns and flips, and back', () => {
    expect(run('cw', run('ccw', L))).toEqual(L);
    expect(run('mirrorX', run('mirrorX', L))).toEqual(L);
    expect(run('mirrorY', run('mirrorY', L))).toEqual(L);
    expect(run('swap', run('swap', L))).toEqual(L);
    expect(run('cw', L)[0]).toEqual([1, 1, 0, 0]);
    expect(run('mirrorX', L)[0]).toEqual([1, 2, 0, 0]);
  });
  it('doubles and halves the spacing', () => {
    expect(run('spread', L).map((c) => c[1])).toEqual([0, 2, 4, 2, 4]);
    expect(run('squeeze', run('spread', L))).toEqual(L);
  });
  it('makes odd and even rows symmetrical', () => {
    expect(run('symmetrical', L)).toEqual([[1, 0, 0, 0], [2, 2, 0, 0], [3, 4, 0, 0], [4, 1, 1, 0], [5, 3, 1, 0]]);
  });
  it('works on the picked boxes only', () => {
    expect(run('mirrorX', L, new Set([4, 5]))).toEqual([...L.slice(0, 3), [4, 2, 1, 0], [5, 1, 1, 0]]);
  });
  it('swaps a box that a tool lands on', () => {
    expect(run('mirrorX', [[1, 0, 0, 0], [2, 1, 0, 0], [3, 2, 0, 0], [4, 3, 0, 0]], new Set([1, 3]))).toEqual([[1, 2, 0, 0], [2, 1, 0, 0], [3, 0, 0, 0], [4, 3, 0, 0]]);
    expect(run('spread', [[1, 0, 0, 0], [2, 1, 0, 0], [3, 2, 0, 0]], new Set([1, 2]))).toEqual([[1, 0, 0, 0], [2, 2, 0, 0], [3, 1, 0, 0]]);
  });
  it('never puts two boxes on one cell when halving', () => {
    const c: Cell3[] = [[1, 0, 0, 0], [2, 1, 0, 0], [3, 2, 0, 0]];
    expect(new Set(run('squeeze', c).map((x) => x.slice(1).join())).size).toBe(3);
  });
});

describe('tools that would change nothing', () => {
  const block: Cell3[] = [[4, 0, 0, 0], [3, 1, 0, 0], [2, 0, 1, 0], [1, 1, 1, 0]];
  it('are the ones a full block at 0 / 0 has no use for', () => {
    expect([...idleTools(block, all)].sort()).toEqual(['centre', 'gaps', 'left', 'offset', 'right', 'squeeze', 'symmetrical']);
  });
  it('follow the picked boxes and any gap', () => {
    expect(idleTools(run('spread', block), all).has('squeeze')).toBe(false);
    expect(idleTools(block, new Set([1])).has('offset')).toBe(false);
    expect(idleTools([[1, 0, 0, 0]], all).size).toBe(16);
  });
});

describe('moving boxes in Setup', () => {
  it('moves the picked ones together and swaps what is in the way', () => {
    expect(moveCells([[1, 0, 0, 0], [2, 1, 0, 0]], new Set([1]), 1, 0)).toEqual([[1, 1, 0, 0], [2, 0, 0, 0]]);
    expect(moveCells(L, new Set([1, 2]), 1, 0)).toEqual([[1, 1, 0, 0], [2, 2, 0, 0], [3, 0, 0, 0], ...L.slice(3)]);
    expect(moveCells(L, new Set([4]), 0, 0, 1)[3]).toEqual([4, 1, 1, 1]);
    expect(moveCells([[1, 0, 0, 0]], new Set([1]), -2, 3)).toEqual([[1, -2, 3, 0]]);
  });
});
