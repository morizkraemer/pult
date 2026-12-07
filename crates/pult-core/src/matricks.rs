//! MAtricks, as on MA3: how the selection is split up for stepping (Next /
//! Prev), fans (`At 0 Thru 100`) and Align on the encoders. Pure functions
//! over selection indexes, so the UI can mirror them.
//!
//! Order of operations, for a selection of n fixtures:
//! 1. Shuffle (seed, 0 = off) reorders the selection.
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
            Align::Rise => t,
            Align::Fall => 1.0 - t,
            Align::Edges => (2.0 * t - 1.0).abs(),
            Align::Centre => 1.0 - (2.0 * t - 1.0).abs(),
        }
    }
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

    /// Number of Next/Prev steps for n fixtures.
    pub fn step_count(&self, n: usize) -> usize {
        let units = n.div_ceil(self.block());
        if self.interleave > 1 {
            units.min(self.interleave as usize)
        } else {
            units
        }
    }

    /// The Next/Prev step of the fixture at MAtricks position `k`.
    pub fn step_of(&self, k: usize) -> usize {
        let unit = k / self.block();
        if self.interleave > 1 {
            unit % self.interleave as usize
        } else {
            unit
        }
    }

    /// Indexes (into a list of `n`) that are active: all when `step` is
    /// None, else those in that step. In MAtricks order.
    pub fn active(&self, n: usize, step: Option<usize>) -> Vec<usize> {
        let order = self.order(n);
        match step {
            None => order,
            Some(s) => order
                .into_iter()
                .enumerate()
                .filter(|(k, _)| self.step_of(*k) == s)
                .map(|(_, i)| i)
                .collect(),
        }
    }

    /// Fan position 0..1 of each of `n` active fixtures, in the order given.
    pub fn positions(&self, n: usize) -> Vec<f32> {
        let b = self.block();
        let units = n.div_ceil(b);
        (0..n)
            .map(|k| {
                let mut i = k / b;
                let mut cnt = units;
                if self.groups > 1 {
                    let g = self.groups as usize;
                    i %= g;
                    cnt = cnt.min(g);
                }
                if self.wings > 1 && cnt > 0 {
                    let part = cnt.div_ceil(self.wings as usize);
                    let wing = i / part;
                    let kk = i % part;
                    i = if wing % 2 == 1 { part - 1 - kk } else { kk };
                    cnt = part;
                }
                if cnt <= 1 {
                    0.0
                } else {
                    i as f32 / (cnt - 1) as f32
                }
            })
            .collect()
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
        // 10 fixtures, 5 units, wings of 3: 0 1 2 | 2 1 (second wing mirrored)
        let p = m.positions(10);
        assert_eq!(p, vec![0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0, 1.0, 0.5, 0.5]);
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
    fn align_weights() {
        assert_eq!(Align::Rise.weight(0.0), 0.0);
        assert_eq!(Align::Fall.weight(0.0), 1.0);
        assert_eq!(Align::Edges.weight(0.5), 0.0);
        assert_eq!(Align::Centre.weight(0.5), 1.0);
    }
}
