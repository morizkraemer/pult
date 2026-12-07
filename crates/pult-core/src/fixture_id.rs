//! Fixture ids, MA3 style: `301` is a fixture, `301.3` is cell (sub-fixture,
//! instance) 3 of fixture 301.
//!
//! A multi-instance fixture (an LED bar, a strip of lamps, a pixel batten)
//! has one main unit (`301`, its own channels such as a master dimmer or
//! a pan/tilt) plus numbered cells (`301.1` … `301.10`). Every cell behaves
//! like a fixture of its own: it can be selected, grouped, stored, merged
//! HTP, scaled by masters and spread by phasers.
//!
//! JSON: the main unit is a plain number (`301`, so show files from before
//! cells still load); a cell is a string (`"301.3"`). Map keys are the same
//! text (`"301"`, `"301.3"`).

use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct FixtureId {
    /// The fixture number (`301`).
    pub fixture: u32,
    /// Cell number, 1-based; 0 = the fixture itself (main unit).
    pub cell: u16,
}

impl FixtureId {
    pub const fn new(fixture: u32) -> Self {
        FixtureId { fixture, cell: 0 }
    }
    pub const fn cell(fixture: u32, cell: u16) -> Self {
        FixtureId { fixture, cell }
    }
    /// The fixture this id belongs to (itself for a main unit).
    pub const fn main(self) -> Self {
        FixtureId {
            fixture: self.fixture,
            cell: 0,
        }
    }
    pub const fn is_cell(self) -> bool {
        self.cell != 0
    }
    /// Same fixture number, other cell.
    pub const fn with_cell(self, cell: u16) -> Self {
        FixtureId {
            fixture: self.fixture,
            cell,
        }
    }
}

impl From<u32> for FixtureId {
    fn from(f: u32) -> Self {
        FixtureId::new(f)
    }
}

impl PartialEq<u32> for FixtureId {
    fn eq(&self, other: &u32) -> bool {
        self.cell == 0 && self.fixture == *other
    }
}

impl fmt::Display for FixtureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.cell == 0 {
            write!(f, "{}", self.fixture)
        } else {
            write!(f, "{}.{}", self.fixture, self.cell)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadFixtureId(pub String);

impl fmt::Display for BadFixtureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is not a fixture id (301 or 301.3)", self.0)
    }
}

impl std::error::Error for BadFixtureId {}

impl FromStr for FixtureId {
    type Err = BadFixtureId;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || BadFixtureId(s.to_string());
        let t = s.trim();
        let (f, c) = match t.split_once('.') {
            Some((f, c)) => (f, Some(c)),
            None => (t, None),
        };
        let all_digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
        if !all_digits(f) || c.is_some_and(|c| !all_digits(c)) {
            return Err(bad());
        }
        let fixture = f.parse().map_err(|_| bad())?;
        let cell = match c {
            Some(c) => c.parse::<u16>().map_err(|_| bad())?,
            None => 0,
        };
        Ok(FixtureId { fixture, cell })
    }
}

impl Serialize for FixtureId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.cell == 0 {
            s.serialize_u32(self.fixture)
        } else {
            s.collect_str(self)
        }
    }
}

impl<'de> Deserialize<'de> for FixtureId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl de::Visitor<'_> for V {
            type Value = FixtureId;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a fixture id: a number (301) or a string (\"301.3\")")
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<FixtureId, E> {
                u32::try_from(v)
                    .map(FixtureId::new)
                    .map_err(|_| E::custom(format!("fixture id {v} is too large")))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<FixtureId, E> {
                u64::try_from(v)
                    .map_err(|_| E::custom(format!("fixture id {v} is negative")))
                    .and_then(|v| self.visit_u64(v))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<FixtureId, E> {
                v.parse().map_err(E::custom)
            }
        }
        d.deserialize_any(V)
    }
}

/// Shorthand for tests and sample shows: `fid(301)`.
pub const fn fid(fixture: u32) -> FixtureId {
    FixtureId::new(fixture)
}

/// Turns plain numbers into fixture ids: `fids([1, 2, 3])`.
pub fn fids(ids: impl IntoIterator<Item = u32>) -> Vec<FixtureId> {
    ids.into_iter().map(FixtureId::new).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn json_round_trip() {
        let ids = vec![FixtureId::new(301), FixtureId::cell(301, 10)];
        let j = serde_json::to_string(&ids).unwrap();
        assert_eq!(j, r#"[301,"301.10"]"#);
        assert_eq!(serde_json::from_str::<Vec<FixtureId>>(&j).unwrap(), ids);
        let m: BTreeMap<FixtureId, u8> = ids.iter().map(|i| (*i, 1)).collect();
        let j = serde_json::to_string(&m).unwrap();
        assert_eq!(j, r#"{"301":1,"301.10":1}"#);
        assert_eq!(
            serde_json::from_str::<BTreeMap<FixtureId, u8>>(&j).unwrap(),
            m
        );
        assert_eq!(serde_json::from_str::<FixtureId>(r#""7""#).unwrap(), 7);
    }

    #[test]
    fn order_and_parse() {
        let mut v = [
            FixtureId::cell(301, 10),
            FixtureId::new(302),
            FixtureId::cell(301, 2),
            FixtureId::new(301),
        ];
        v.sort();
        assert_eq!(
            v.iter().map(|i| i.to_string()).collect::<Vec<_>>(),
            ["301", "301.2", "301.10", "302"]
        );
        for bad in ["", "a", "1.", ".1", "1.2.3", "-1", "1.99999"] {
            assert!(bad.parse::<FixtureId>().is_err(), "{bad}");
        }
        assert!(serde_json::from_str::<FixtureId>("1.5").is_err());
    }
}
