import { describe, expect, it } from 'vitest';
import { featureLayout } from './features';

describe('featureLayout', () => {
  it('starts the first category beside the title when everything fits', () => {
    // Gobo 18, rotation 4, Gobo2 20 tiles in 9 columns: 3 + 1 + 3 rows.
    expect(featureLayout([18, 4, 20], 9, 7)).toEqual({ tabs: false, side: true, rows: 7, at: [{ row: 0, rows: 3 }, { row: 3, rows: 1 }, { row: 4, rows: 3 }] });
  });
  it('keeps a row under the title for the name of a one-row category', () => {
    expect(featureLayout([3, 3], 9, 4).at).toEqual([{ row: 0, rows: 2 }, { row: 2, rows: 1 }]);
  });
  it('gives the first row to tabs when it does not fit', () => {
    expect(featureLayout([18, 4, 20], 9, 6)).toEqual({ tabs: true, side: true, rows: 8, at: [{ row: 1, rows: 3 }, { row: 4, rows: 1 }, { row: 5, rows: 3 }] });
  });
  it('has no tabs for a single category and names in the flow when narrow', () => {
    expect(featureLayout([18], 9, 2).tabs).toBe(false);
    expect(featureLayout([4, 4], 3, 5)).toMatchObject({ side: false, tabs: false, at: [{ row: 1, rows: 2 }, { row: 3, rows: 2 }] });
  });
});
