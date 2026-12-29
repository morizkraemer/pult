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

/// MA3 Wheel Mix Mode: how the Color picker reaches a colour on units that
/// mix colour and also have colour wheels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WheelMix {
    /// Mix where the unit can; wheels only on units without mixing.
    #[default]
    PreferMix,
    /// Only colour-mixing attributes; wheels stay as they are.
    MixOnly,
    /// Only colour wheels; mixing stays as it is.
    WheelOnly,
}

/// HSB (hue in degrees, saturation and brightness `0..=1`) → RGB.
pub fn hsb_rgb([h, s, b]: [f32; 3]) -> Rgb {
    let h = h.rem_euclid(360.0) / 60.0;
    let (s, b) = (s.clamp(0.0, 1.0), b.clamp(0.0, 1.0));
    let c = b * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, bl) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = b - c;
    [r + m, g + m, bl + m]
}

/// Colour wheels of one unit: the first wheel ([`Attribute::ColorWheel`])
/// and further ones named `Color2`, `Color3` … (GDTF), each with its
/// coloured slots.
pub fn color_wheels(mode: &Mode, cell: u16) -> Vec<(Attribute, Vec<(f32, Rgb)>)> {
    mode.channels
        .iter()
        .filter(|c| c.cell == cell)
        .filter(|c| match &c.attribute {
            Attribute::ColorWheel => true,
            Attribute::Other(n) => n
                .strip_prefix("Color")
                .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit())),
            _ => false,
        })
        .map(|c| {
            let slots = c
                .ranges
                .iter()
                .filter_map(|r| Some((r.center(), hex_rgb(r.color.as_deref()?)?)))
                .collect::<Vec<_>>();
            (c.attribute.clone(), slots)
        })
        .filter(|(_, s)| !s.is_empty())
        .collect()
}

fn is_white(c: Rgb) -> bool {
    c.iter().all(|v| *v >= 0.99)
}

/// Nearest colour the unit's wheels can make: one slot with the other
/// wheels on Open, or two slots of two wheels in the beam together (the
/// colours multiply, like two filters). MA3 combines wheels the same way.
pub fn wheel_values_for(rgb: Rgb, mode: &Mode, cell: u16) -> Vec<(Attribute, f32)> {
    let wheels = color_wheels(mode, cell);
    if wheels.is_empty() {
        return vec![];
    }
    let open: Vec<Option<f32>> = wheels
        .iter()
        .map(|(_, s)| s.iter().find(|(_, c)| is_white(*c)).map(|(v, _)| *v))
        .collect();
    let dist = |c: Rgb| (0..3).map(|i| (c[i] - rgb[i]).powi(2)).sum::<f32>();
    // (distance, [(wheel index, value)])
    let mut best: Option<(f32, Vec<(usize, f32)>)> = None;
    let mut consider = |d: f32, pick: Vec<(usize, f32)>| {
        if best.as_ref().is_none_or(|(bd, _)| d < *bd - 1e-6) {
            best = Some((d, pick));
        }
    };
    for (i, (_, slots)) in wheels.iter().enumerate() {
        for (v, c) in slots {
            consider(dist(*c), vec![(i, *v)]);
        }
    }
    // Pairs of the first two wheels (enough for real fixtures).
    if wheels.len() >= 2 {
        for (v0, c0) in &wheels[0].1 {
            for (v1, c1) in &wheels[1].1 {
                if is_white(*c0) || is_white(*c1) {
                    continue;
                }
                let c = [c0[0] * c1[0], c0[1] * c1[1], c0[2] * c1[2]];
                consider(dist(c), vec![(0, *v0), (1, *v1)]);
            }
        }
    }
    let Some((_, pick)) = best else { return vec![] };
    wheels
        .iter()
        .enumerate()
        .filter_map(|(i, (a, _))| {
            let v = pick
                .iter()
                .find(|(w, _)| *w == i)
                .map(|(_, v)| *v)
                .or(open[i])?;
            Some((a.clone(), v))
        })
        .collect()
}

/// What the Color picker writes on one unit for `rgb`.
///
/// `quality` is MA3's Q fader for units with more than three emitters:
/// 1 = pure R/G/B (narrow band), 0 = as much white as the colour allows
/// (broad band). Amber stays off.
pub fn picker_values_for(
    rgb: Rgb,
    mode: &Mode,
    cell: u16,
    quality: f32,
    wheels: WheelMix,
) -> Vec<(Attribute, f32)> {
    use Attribute::*;
    let has = |a: &Attribute| mode.unit_has(cell, a);
    let mixes =
        [ColorR, ColorG, ColorB].iter().any(has) || ['C', 'M', 'Y'].iter().any(|c| has(&sub(*c)));
    let use_mix = match wheels {
        WheelMix::PreferMix | WheelMix::MixOnly => mixes,
        WheelMix::WheelOnly => false,
    };
    if !use_mix {
        return match wheels {
            WheelMix::MixOnly => vec![],
            _ => wheel_values_for(rgb, mode, cell),
        };
    }
    let mut out = mixed_values_for(rgb, mode, cell);
    if has(&ColorW) && [ColorR, ColorG, ColorB].iter().all(has) {
        let w = rgb.iter().copied().fold(1.0f32, f32::min) * (1.0 - quality.clamp(0.0, 1.0));
        for (a, v) in out.iter_mut() {
            match a {
                ColorR | ColorG | ColorB => *v = (*v - w).max(0.0),
                ColorW => *v = w,
                _ => {}
            }
        }
    }
    // Wheels on Open, or a slot left there would tint the mix.
    for (a, slots) in color_wheels(mode, cell) {
        if let Some((v, _)) = slots.iter().find(|(_, c)| is_white(*c)) {
            out.push((a, *v));
        }
    }
    out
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
            dmx_curves: Default::default(),
            cell_grid: Default::default(),
        }
    }

    fn wheel() -> Mode {
        let mut ch = ChannelDef::new(Attribute::ColorWheel, 0);
        let r = |from: f32, to: f32, name: &str, c: &str| ChannelRange {
            from,
            to,
            name: name.into(),
            color: Some(c.into()),
            image: None,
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

    fn two_wheels() -> Mode {
        let r = |from: f32, to: f32, name: &str, c: &str| ChannelRange {
            from,
            to,
            name: name.into(),
            color: Some(c.into()),
            image: None,
        };
        let mut w1 = ChannelDef::new(Attribute::ColorWheel, 0);
        w1.ranges = vec![
            r(0.0, 0.1, "Open", "#ffffff"),
            r(0.1, 0.2, "Orange", "#ffa000"),
            r(0.2, 0.3, "Red", "#ff0000"),
        ];
        let mut w2 = ChannelDef::new(Attribute::Other("Color2".into()), 1);
        w2.ranges = vec![
            r(0.0, 0.1, "Open", "#ffffff"),
            r(0.1, 0.2, "Blue", "#0000b7"),
            r(0.2, 0.3, "Yellow", "#ffde24"),
        ];
        let mut spin = ChannelDef::new(Attribute::Other("Color1WheelSpin".into()), 2);
        spin.ranges = vec![r(0.5, 1.0, "Spin", "#123456")];
        mode(vec![w1, w2, spin])
    }

    #[test]
    fn hsb_to_rgb() {
        assert_eq!(hsb_rgb([0.0, 1.0, 1.0]), [1.0, 0.0, 0.0]);
        assert_eq!(hsb_rgb([120.0, 1.0, 1.0]), [0.0, 1.0, 0.0]);
        assert_eq!(hsb_rgb([240.0, 1.0, 0.5]), [0.0, 0.0, 0.5]);
        assert_eq!(hsb_rgb([30.0, 0.0, 1.0]), [1.0, 1.0, 1.0]);
        assert_eq!(hsb_rgb([360.0, 1.0, 1.0]), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn picker_uses_both_wheels_and_opens_the_other() {
        let m = two_wheels();
        assert_eq!(color_wheels(&m, 0).len(), 2, "spin channel is not a wheel");
        let v = wheel_values_for([1.0, 0.6, 0.0], &m, 0);
        assert_eq!(
            v,
            vec![
                (Attribute::ColorWheel, 0.15),
                (Attribute::Other("Color2".into()), 0.05)
            ]
        );
        // Red through yellow is still red; blue alone is wheel 2.
        let v = wheel_values_for([0.0, 0.0, 0.7], &m, 0);
        assert_eq!(
            v,
            vec![
                (Attribute::ColorWheel, 0.05),
                (Attribute::Other("Color2".into()), 0.15)
            ]
        );
        // Mix only on a wheel-only unit: nothing.
        assert!(picker_values_for([1.0, 0.0, 0.0], &m, 0, 1.0, WheelMix::MixOnly).is_empty());
    }

    #[test]
    fn quality_moves_white_into_w() {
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
        let pink = [1.0, 0.5, 0.5];
        let v = picker_values_for(pink, &rgbw, 0, 1.0, WheelMix::PreferMix);
        assert_eq!(v[3], (Attribute::ColorW, 0.0));
        let v = picker_values_for(pink, &rgbw, 0, 0.0, WheelMix::PreferMix);
        assert_eq!(
            v,
            vec![
                (Attribute::ColorR, 0.5),
                (Attribute::ColorG, 0.0),
                (Attribute::ColorB, 0.0),
                (Attribute::ColorW, 0.5)
            ]
        );
        // Wheel only leaves a mixing unit alone (it has no wheel).
        assert!(picker_values_for(pink, &rgbw, 0, 1.0, WheelMix::WheelOnly).is_empty());
    }
}
