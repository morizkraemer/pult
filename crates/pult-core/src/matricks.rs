//! MAtricks, as on MA3: how the selection is split up for stepping (Next /
//! Prev), fans (`At 0 Thru 100`) and Align on the encoders. Pure functions
//! over selection indexes, so the UI can mirror them.
//!
//! Every selected fixture has a cell in the selection grid (x, y); by
//! default the selection is one row, x = selection order. Order of
//! operations:
//! 0. Fixtures on the same grid line along `axis` (same x for X) form one
//!    unit, ordered by that coordinate.
//! 1. Shuffle (seed, 0 = off) reorders those lines.
//! 2. Blocks b: b neighbours act as one unit.
//! 3. Interleave k: Next/Prev step through k columns of units (unit % k);
//!    without Interleave they step through the units one by one.
//! 4. For fans and Align, the active fixtures get a position 0..1 from
//!    their unit index, after Groups (the fan restarts every g units) and
//!    Wings (the fan mirrors w times).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Off,
    /// `/` (MA3 fan): the first fixture moves the other way, the middle
    /// stays, the last moves most (fanning Pan out and in).
    Fan,
    /// `<`: first fixture moves least, last fixture most.
    Rise,
    /// `>`: first fixture moves most, last fixture least.
    Fall,
    /// `><`: the edges move most, the centre not at all.
    Edges,
    /// `<>`: the centre moves most, the edges not at all.
    Centre,
}

impl Align {
    /// Share of an encoder turn a fixture at position `t` (0..1) gets.
    pub fn weight(self, t: f32) -> f32 {
        match self {
            Align::Off => 1.0,
            Align::Fan => 2.0 * t - 1.0,
            Align::Rise => t,
            Align::Fall => 1.0 - t,
            Align::Edges => (2.0 * t - 1.0).abs(),
            Align::Centre => 1.0 - (2.0 * t - 1.0).abs(),
        }
    }
}

/// Which selection-grid direction MAtricks count along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    /// Columns: fixtures in the same column act as one.
    #[default]
    X,
    /// Rows.
    Y,
    /// Diagonals (x + y).
    Xy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Matricks {
    /// 0 or 1 = off.
    #[serde(default)]
    pub blocks: u32,
    #[serde(default)]
    pub groups: u32,
    #[serde(default)]
    pub wings: u32,
    #[serde(default)]
    pub interleave: u32,
    /// Shuffle seed; 0 = off.
    #[serde(default)]
    pub shuffle: u64,
    #[serde(default)]
    pub align: Align,
    /// Selection-grid axis the units are counted along.
    #[serde(default)]
    pub axis: Axis,
}

impl Matricks {
    pub fn is_off(&self) -> bool {
        self.blocks <= 1
            && self.groups <= 1
            && self.wings <= 1
            && self.interleave <= 1
            && self.shuffle == 0
    }

    /// Selection indexes in MAtricks order (shuffled when Shuffle is on).
    pub fn order(&self, n: usize) -> Vec<usize> {
        let mut out: Vec<usize> = (0..n).collect();
        if self.shuffle != 0 {
            // Fisher-Yates with a small xorshift: the same seed always
            // gives the same order, on every client.
            let mut s = self.shuffle;
            for i in (1..n).rev() {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                let j = (s % (i as u64 + 1)) as usize;
                out.swap(i, j);
            }
        }
        out
    }

    fn block(&self) -> usize {
        self.blocks.max(1) as usize
    }

    /// Unit of each fixture from its selection-grid cell: fixtures on the
    /// same grid line (by `axis`) share a unit; then Shuffle reorders the
    /// lines and Blocks joins neighbours.
    pub fn units(&self, cells: &[(i32, i32)]) -> Vec<usize> {
        let coord = |&(x, y): &(i32, i32)| match self.axis {
            Axis::X => x,
            Axis::Y => y,
            Axis::Xy => x + y,
        };
        let mut lines: Vec<i32> = cells.iter().map(coord).collect();
        lines.sort_unstable();
        lines.dedup();
        // order[pos] = line rank at shuffled position pos.
        let order = self.order(lines.len());
        let mut pos_of = vec![0; lines.len()];
        for (pos, r) in order.into_iter().enumerate() {
            pos_of[r] = pos;
        }
        cells
            .iter()
            .map(|c| pos_of[lines.binary_search(&coord(c)).unwrap()] / self.block())
            .collect()
    }

    /// Number of Next/Prev steps for these units.
    pub fn steps_of(&self, units: &[usize]) -> usize {
        let n = units.iter().max().map_or(0, |m| m + 1);
        if self.interleave > 1 {
            n.min(self.interleave as usize)
        } else {
            n
        }
    }

    /// The Next/Prev step a unit belongs to.
    pub fn step_of_unit(&self, u: usize) -> usize {
        if self.interleave > 1 {
            u % self.interleave as usize
        } else {
            u
        }
    }

    /// Indexes of the active fixtures (all, or those in `step`), sorted by
    /// unit (stable, so selection order within a unit).
    pub fn active_of(&self, units: &[usize], step: Option<usize>) -> Vec<usize> {
        let mut out: Vec<usize> = (0..units.len())
            .filter(|&i| step.is_none_or(|s| self.step_of_unit(units[i]) == s))
            .collect();
        out.sort_by_key(|&i| units[i]);
        out
    }

    /// Fan slot of each of these units (of the active fixtures) as
    /// (slot, slots): units are counted among themselves, then Groups and
    /// Wings apply. Fixtures with the same slot act alike.
    pub fn slots_of(&self, units: &[usize]) -> Vec<(usize, usize)> {
        let mut distinct = units.to_vec();
        distinct.sort_unstable();
        distinct.dedup();
        let total = distinct.len();
        units
            .iter()
            .map(|u| {
                let mut i = distinct.binary_search(u).unwrap();
                let mut cnt = total;
                if self.groups > 1 {
                    let g = self.groups as usize;
                    i %= g;
                    cnt = cnt.min(g);
                }
                if self.wings > 1 && cnt > 0 {
                    let part = cnt.div_ceil(self.wings as usize);
                    let wing = i / part;
                    let start = wing * part;
                    let end = (start + part).min(cnt) - 1;
                    // Odd wings run back to where the fan started, also
                    // when the last wing is short.
                    i = if wing % 2 == 1 { end - i } else { i - start };
                    cnt = part;
                }
                (i, cnt)
            })
            .collect()
    }

    /// Fan position 0..1 for each of these units (see [`Self::slots_of`]).
    pub fn positions_of(&self, units: &[usize]) -> Vec<f32> {
        self.slots_of(units)
            .into_iter()
            .map(|(i, cnt)| {
                if cnt <= 1 {
                    0.0
                } else {
                    i as f32 / (cnt - 1) as f32
                }
            })
            .collect()
    }

    /// Default grid: n fixtures in one row.
    fn row(n: usize) -> Vec<(i32, i32)> {
        (0..n).map(|k| (k as i32, 0)).collect()
    }

    /// Next/Prev steps for n fixtures in one row.
    pub fn step_count(&self, n: usize) -> usize {
        self.steps_of(&self.units(&Self::row(n)))
    }

    /// Active indexes for n fixtures in one row.
    pub fn active(&self, n: usize, step: Option<usize>) -> Vec<usize> {
        self.active_of(&self.units(&Self::row(n)), step)
    }

    /// Fan positions of n fixtures in a row, in that order (no Shuffle).
    pub fn positions(&self, n: usize) -> Vec<f32> {
        let b = self.block();
        self.positions_of(&(0..n).map(|k| k / b).collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_is_a_plain_ramp() {
        let m = Matricks::default();
        assert_eq!(m.positions(5), vec![0.0, 0.25, 0.5, 0.75, 1.0]);
        assert_eq!(m.step_count(5), 5);
        assert_eq!(m.active(5, Some(2)), vec![2]);
        assert_eq!(m.positions(1), vec![0.0]);
    }

    #[test]
    fn blocks_and_wings() {
        let m = Matricks {
            blocks: 2,
            wings: 2,
            ..Default::default()
        };
        // 10 fixtures, 5 units, wings of 3: 0 1 2 | 1 0 (second wing mirrored)
        let p = m.positions(10);
        assert_eq!(p, vec![0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 0.5, 0.5, 0.0, 0.0]);
        assert_eq!(m.step_count(10), 5);
        assert_eq!(m.active(10, Some(1)), vec![2, 3]);
    }

    #[test]
    fn interleave_steps_columns() {
        let m = Matricks {
            interleave: 2,
            ..Default::default()
        };
        assert_eq!(m.step_count(10), 2);
        assert_eq!(m.active(10, Some(0)), vec![0, 2, 4, 6, 8]);
        assert_eq!(m.active(10, Some(1)), vec![1, 3, 5, 7, 9]);
    }

    #[test]
    fn groups_restart_the_fan() {
        let m = Matricks {
            groups: 3,
            ..Default::default()
        };
        assert_eq!(m.positions(6), vec![0.0, 0.5, 1.0, 0.0, 0.5, 1.0]);
    }

    #[test]
    fn shuffle_is_a_stable_permutation() {
        let m = Matricks {
            shuffle: 42,
            ..Default::default()
        };
        let a = m.order(12);
        assert_eq!(a, m.order(12));
        let mut s = a.clone();
        s.sort();
        assert_eq!(s, (0..12).collect::<Vec<_>>());
        assert_ne!(a, (0..12).collect::<Vec<_>>());
        // The UI's TS port (ui/src/lib/matricks.ts) gives the same order.
        assert_eq!(a, vec![3, 6, 5, 0, 8, 1, 7, 2, 9, 11, 4, 10]);
    }

    #[test]
    fn grid_columns_act_as_one() {
        // Two rows of three: X counts columns, Y counts rows.
        let cells = [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)];
        let m = Matricks::default();
        let u = m.units(&cells);
        assert_eq!(u, vec![0, 1, 2, 0, 1, 2]);
        assert_eq!(m.positions_of(&u), vec![0.0, 0.5, 1.0, 0.0, 0.5, 1.0]);
        assert_eq!(m.steps_of(&u), 3);
        assert_eq!(m.active_of(&u, Some(1)), vec![1, 4]);
        let y = Matricks {
            axis: Axis::Y,
            ..Default::default()
        };
        assert_eq!(y.units(&cells), vec![0, 0, 0, 1, 1, 1]);
    }

    #[test]
    fn align_weights() {
        assert_eq!(Align::Rise.weight(0.0), 0.0);
        assert_eq!(Align::Fall.weight(0.0), 1.0);
        assert_eq!(Align::Edges.weight(0.5), 0.0);
        assert_eq!(Align::Centre.weight(0.5), 1.0);
        assert_eq!(Align::Fan.weight(0.0), -1.0);
        assert_eq!(Align::Fan.weight(0.5), 0.0);
        assert_eq!(Align::Fan.weight(1.0), 1.0);
    }
}
