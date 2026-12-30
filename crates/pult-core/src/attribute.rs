//! Fixture attributes: what a channel *means* (Dimmer, Pan, ColorR …).
//!
//! Values are always normalised to `0.0..=1.0` inside the engine; channel
//! resolution (8/16 bit) is only applied when encoding to DMX.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// A fixture attribute. Known attributes get a variant so the engine can give
/// them meaning (HTP intensity, virtual dimmer, colour mixing). Anything else
/// lives in [`Attribute::Other`] and is treated as a plain LTP attribute.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Attribute {
    Dimmer,
    Pan,
    Tilt,
    ColorR,
    ColorG,
    ColorB,
    ColorW,
    ColorA,
    ColorUV,
    ColorWheel,
    Shutter,
    Zoom,
    Focus,
    Gobo,
    GoboRotation,
    Prism,
    Iris,
    Frost,
    Speed,
    Control,
    Other(String),
}

impl Attribute {
    const KNOWN: &'static [(&'static str, Attribute)] = &[
        ("Dimmer", Attribute::Dimmer),
        ("Pan", Attribute::Pan),
        ("Tilt", Attribute::Tilt),
        ("ColorR", Attribute::ColorR),
        ("ColorG", Attribute::ColorG),
        ("ColorB", Attribute::ColorB),
        ("ColorW", Attribute::ColorW),
        ("ColorA", Attribute::ColorA),
        ("ColorUV", Attribute::ColorUV),
        ("ColorWheel", Attribute::ColorWheel),
        ("Shutter", Attribute::Shutter),
        ("Zoom", Attribute::Zoom),
        ("Focus", Attribute::Focus),
        ("Gobo", Attribute::Gobo),
        ("GoboRotation", Attribute::GoboRotation),
        ("Prism", Attribute::Prism),
        ("Iris", Attribute::Iris),
        ("Frost", Attribute::Frost),
        ("Speed", Attribute::Speed),
        ("Control", Attribute::Control),
    ];

    pub fn name(&self) -> &str {
        match self {
            Attribute::Other(s) => s,
            known => Self::KNOWN
                .iter()
                .find(|(_, a)| a == known)
                .map(|(n, _)| *n)
                .expect("every known attribute has a name"),
        }
    }

    pub fn parse(s: &str) -> Attribute {
        Self::KNOWN
            .iter()
            .find(|(n, _)| *n == s)
            .map(|(_, a)| a.clone())
            .unwrap_or_else(|| Attribute::Other(s.to_string()))
    }

    /// Intensity attributes merge HTP; everything else merges LTP.
    pub fn is_intensity(&self) -> bool {
        matches!(self, Attribute::Dimmer)
    }

    /// Additive colour channels, scaled by the virtual dimmer on fixtures
    /// without a real dimmer channel.
    pub fn is_color_mix(&self) -> bool {
        matches!(
            self,
            Attribute::ColorR
                | Attribute::ColorG
                | Attribute::ColorB
                | Attribute::ColorW
                | Attribute::ColorA
                | Attribute::ColorUV
        )
    }

    /// Rough preset family, used to file presets and for UI filtering.
    pub fn family(&self) -> PresetKind {
        match self {
            Attribute::Dimmer => PresetKind::Dimmer,
            Attribute::Pan | Attribute::Tilt => PresetKind::Position,
            Attribute::ColorR
            | Attribute::ColorG
            | Attribute::ColorB
            | Attribute::ColorW
            | Attribute::ColorA
            | Attribute::ColorUV
            | Attribute::ColorWheel => PresetKind::Color,
            Attribute::Gobo | Attribute::GoboRotation => PresetKind::Gobo,
            Attribute::Focus | Attribute::Zoom => PresetKind::Focus,
            Attribute::Control => PresetKind::Control,
            // Names imported fixture types use (MA3 / OFL conventions).
            Attribute::Other(name) => {
                if name.starts_with("ColorSub_")
                    || name.starts_with("ColorAdd_")
                    || name.starts_with("ColorMix")
                    || name.starts_with("CTC")
                    || name.starts_with("CTO")
                    || name.starts_with("CTB")
                    || name.starts_with("ColorMacro")
                    || is_numbered_color_wheel(name)
                {
                    PresetKind::Color
                } else if name.starts_with("Gobo") {
                    PresetKind::Gobo
                } else {
                    PresetKind::Beam
                }
            }
            _ => PresetKind::Beam,
        }
    }
}

/// GDTF wheel names past the first wheel and their functions: `Color2`,
/// `Color2WheelSpin`, `Color1WheelIndex` … (the first wheel's select
/// channel `Color1` is [`Attribute::ColorWheel`]). These belong to Color,
/// like MA3 files them, not to Beam.
fn is_numbered_color_wheel(name: &str) -> bool {
    name.strip_prefix("Color")
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

impl fmt::Display for Attribute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Serialize for Attribute {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for Attribute {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Ok(Attribute::parse(&s))
    }
}

/// Preset families (MA's preset pools).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum PresetKind {
    Dimmer,
    Color,
    Position,
    Beam,
    Gobo,
    Focus,
    Control,
    #[default]
    All,
}

impl PresetKind {
    /// MA3 preset pool number: `Preset 4.11` is pool 4 (Color), preset 11.
    pub fn pool(self) -> u16 {
        match self {
            PresetKind::Dimmer => 1,
            PresetKind::Position => 2,
            PresetKind::Gobo => 3,
            PresetKind::Color => 4,
            PresetKind::Beam => 5,
            PresetKind::Focus => 6,
            PresetKind::Control => 7,
            PresetKind::All => 21,
        }
    }

    /// MA3 feature group name, as the pool title shows it.
    pub fn label(self) -> &'static str {
        match self {
            PresetKind::Dimmer => "Dimmer",
            PresetKind::Position => "Position",
            PresetKind::Gobo => "Gobo",
            PresetKind::Color => "Color",
            PresetKind::Beam => "Beam",
            PresetKind::Focus => "Focus",
            PresetKind::Control => "Control",
            PresetKind::All => "All",
        }
    }

    /// "Focus", "Focus and Beam", "Dimmer, Focus and Beam".
    pub fn list(kinds: &[PresetKind]) -> String {
        let names: Vec<&str> = kinds.iter().map(|k| k.label()).collect();
        match names.split_last() {
            None => "nothing".into(),
            Some((last, [])) => (*last).into(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        }
    }

    pub fn from_pool(pool: u16) -> Option<PresetKind> {
        [
            PresetKind::Dimmer,
            PresetKind::Position,
            PresetKind::Gobo,
            PresetKind::Color,
            PresetKind::Beam,
            PresetKind::Focus,
            PresetKind::Control,
            PresetKind::All,
        ]
        .into_iter()
        .find(|k| k.pool() == pool)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbered_color_wheels_are_color() {
        for n in ["Color2", "Color2WheelSpin", "Color1WheelIndex", "Color3"] {
            assert_eq!(Attribute::parse(n).family(), PresetKind::Color, "{n}");
        }
        assert_eq!(Attribute::parse("ColorWheel").family(), PresetKind::Color);
        assert_eq!(Attribute::parse("Colorful").family(), PresetKind::Beam);
    }

    use super::*;

    #[test]
    fn roundtrips_known_and_custom_names() {
        for a in [
            Attribute::Pan,
            Attribute::ColorUV,
            Attribute::Other("Haze".into()),
        ] {
            let json = serde_json::to_string(&a).unwrap();
            assert_eq!(serde_json::from_str::<Attribute>(&json).unwrap(), a);
        }
        assert_eq!(
            serde_json::to_string(&Attribute::Dimmer).unwrap(),
            "\"Dimmer\""
        );
    }
}
