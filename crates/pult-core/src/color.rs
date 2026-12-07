//! Colour conversion between fixture types: a preset stored as RGB still
//! works on a CMY fixture or a colour-wheel fixture, and the other way
//! round. Everything goes through plain RGB (0..=1 per component).
//!
//! Only used when a preset gives a unit no colour value of its own (the
//! unit has none of the preset's colour attributes). Values the preset
//! holds for the unit always win.

use crate::{Attribute, Mode};

pub type Rgb = [f32; 3];

fn sub(c: char) -> Attribute {
    Attribute::Other(format!("ColorSub_{c}"))
}

/// The colour a set of attribute values shows: additive R/G/B (+W/A),
/// else subtractive C/M/Y, else the slot of a colour wheel that has
/// colours (`wheel` = the mode and cell the values belong to).
pub fn rgb_of(get: &dyn Fn(&Attribute) -> Option<f32>, wheel: Option<(&Mode, u16)>) -> Option<Rgb> {
    use Attribute::*;
    let add = [ColorR, ColorG, ColorB, ColorW, ColorA].map(|a| get(&a));
    if add.iter().any(Option::is_some) {
        let [r, g, b, w, a] = add.map(|v| v.unwrap_or(0.0));
        return Some([
            (r + w + a).min(1.0),
            (g + w + 0.5 * a).min(1.0),
            (b + w).min(1.0),
        ]);
    }
    let cmy = ['C', 'M', 'Y'].map(|c| get(&sub(c)));
    if cmy.iter().any(Option::is_some) {
        return Some(cmy.map(|v| 1.0 - v.unwrap_or(0.0)));
    }
    let v = get(&ColorWheel)?;
    let (mode, cell) = wheel?;
    let ch = mode
        .channels
        .iter()
        .find(|c| c.cell == cell && c.attribute == ColorWheel)?;
    hex_rgb(ch.range_at(v)?.color.as_deref()?)
}

/// The values that show `rgb` on one unit: its R/G/B (W/A off), else its
/// C/M/Y, else the nearest coloured slot of its colour wheel. A unit that
/// mixes and also has a wheel (CMY + wheel spots) gets the wheel on Open,
/// or a slot left there by an earlier cue would tint the mix.
pub fn values_for(rgb: Rgb, mode: &Mode, cell: u16) -> Vec<(Attribute, f32)> {
    let mut out = mixed_values_for(rgb, mode, cell);
    if out.iter().any(|(a, _)| *a != Attribute::ColorWheel) {
        if let Some(open) = open_slot(mode, cell) {
            out.push((Attribute::ColorWheel, open));
        }
    }
    out
}

/// The white (or "Open") slot of a unit's colour wheel, if it has one.
fn open_slot(mode: &Mode, cell: u16) -> Option<f32> {
    let ch = mode
        .channels
        .iter()
        .find(|c| c.cell == cell && c.attribute == Attribute::ColorWheel)?;
    ch.ranges
        .iter()
        .find(|r| r.color.as_deref().and_then(hex_rgb) == Some([1.0, 1.0, 1.0]))
        .or_else(|| {
            ch.ranges
                .iter()
                .find(|r| r.name.trim().eq_ignore_ascii_case("open"))
        })
        .map(|r| r.center())
}

fn mixed_values_for(rgb: Rgb, mode: &Mode, cell: u16) -> Vec<(Attribute, f32)> {
    use Attribute::*;
    let has = |a: &Attribute| mode.unit_has(cell, a);
    if [ColorR, ColorG, ColorB].iter().any(has) {
        let mut out: Vec<(Attribute, f32)> = [ColorR, ColorG, ColorB]
            .into_iter()
            .zip(rgb)
            .filter(|(a, _)| has(a))
            .collect();
        out.extend([ColorW, ColorA].into_iter().filter(has).map(|a| (a, 0.0)));
        return out;
    }
    let cmy: Vec<(Attribute, f32)> = ['C', 'M', 'Y']
        .into_iter()
        .zip(rgb)
        .map(|(c, v)| (sub(c), 1.0 - v))
        .filter(|(a, _)| has(a))
        .collect();
    if !cmy.is_empty() {
        return cmy;
    }
    let Some(ch) = mode
        .channels
        .iter()
        .find(|c| c.cell == cell && c.attribute == ColorWheel)
    else {
        return vec![];
    };
    let dist = |c: Rgb| (0..3).map(|i| (c[i] - rgb[i]).powi(2)).sum::<f32>();
    ch.ranges
        .iter()
        .filter_map(|r| Some((r, hex_rgb(r.color.as_deref()?)?)))
        .min_by(|(_, a), (_, b)| dist(*a).total_cmp(&dist(*b)))
        .map(|(r, _)| vec![(ColorWheel, r.center())])
        .unwrap_or_default()
}

/// Whether an attribute is one a colour can be read from or written to.
pub fn is_color_source(a: &Attribute) -> bool {
    use Attribute::*;
    matches!(a, ColorR | ColorG | ColorB | ColorW | ColorA | ColorWheel)
        || matches!(a, Other(n) if n.starts_with("ColorSub_"))
}

/// "#rrggbb" → RGB.
pub fn hex_rgb(s: &str) -> Option<Rgb> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let c = |i: usize| {
        u8::from_str_radix(&h[i..i + 2], 16)
            .ok()
            .map(|v| v as f32 / 255.0)
    };
    Some([c(0)?, c(2)?, c(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChannelDef, ChannelRange};

    fn mode(channels: Vec<ChannelDef>) -> Mode {
        Mode {
            name: "m".into(),
            footprint: channels.len() as u16,
            channels,
            virtual_dimmer: false,
        }
    }

    fn wheel() -> Mode {
        let mut ch = ChannelDef::new(Attribute::ColorWheel, 0);
        let r = |from: f32, to: f32, name: &str, c: &str| ChannelRange {
            from,
            to,
            name: name.into(),
            color: Some(c.into()),
        };
        ch.ranges = vec![
            r(0.0, 0.1, "Open", "#ffffff"),
            r(0.1, 0.2, "Red", "#ff0000"),
            r(0.2, 0.3, "Blue", "#0000ff"),
        ];
        mode(vec![ch])
    }

    #[test]
    fn rgb_to_cmy_and_wheel_and_back() {
        let cmy = mode(
            ['C', 'M', 'Y']
                .iter()
                .enumerate()
                .map(|(i, c)| ChannelDef::new(sub(*c), i as u16))
                .collect(),
        );
        let red = [1.0, 0.0, 0.0];
        let v = values_for(red, &cmy, 0);
        assert_eq!(v, vec![(sub('C'), 0.0), (sub('M'), 1.0), (sub('Y'), 1.0)]);
        let get = |a: &Attribute| v.iter().find(|(x, _)| x == a).map(|(_, v)| *v);
        assert_eq!(rgb_of(&get, None), Some(red));

        let w = wheel();
        let v = values_for([0.9, 0.1, 0.0], &w, 0);
        assert_eq!(v, vec![(Attribute::ColorWheel, 0.15)]);
        let get = |a: &Attribute| (*a == Attribute::ColorWheel).then_some(0.25);
        assert_eq!(rgb_of(&get, Some((&w, 0))), Some([0.0, 0.0, 1.0]));

        let rgbw = mode(
            [
                Attribute::ColorR,
                Attribute::ColorG,
                Attribute::ColorB,
                Attribute::ColorW,
            ]
            .into_iter()
            .enumerate()
            .map(|(i, a)| ChannelDef::new(a, i as u16))
            .collect(),
        );
        let v = values_for([0.0, 0.0, 1.0], &rgbw, 0);
        assert_eq!(v.len(), 4);
        assert_eq!(v[3], (Attribute::ColorW, 0.0));
    }

    #[test]
    fn cmy_with_a_wheel_puts_the_wheel_on_open() {
        let mut m = wheel();
        for (i, c) in ['C', 'M', 'Y'].iter().enumerate() {
            m.channels.push(ChannelDef::new(sub(*c), 1 + i as u16));
        }
        let v = values_for([1.0, 0.0, 0.0], &m, 0);
        assert_eq!(
            v,
            vec![
                (sub('C'), 0.0),
                (sub('M'), 1.0),
                (sub('Y'), 1.0),
                (Attribute::ColorWheel, 0.05)
            ]
        );
    }
}
