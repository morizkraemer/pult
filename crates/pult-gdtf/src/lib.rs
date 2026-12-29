//! GDTF import: turns a `.gdtf` file (a zip with `description.xml`) into a
//! Pult [`FixtureType`].
//!
//! What is read: manufacturer, name, every DMX mode, and per channel its
//! attribute, coarse/fine offsets and default value. Current limits:
//! - only DMX break 1 (multi-break fixtures lose their other breaks),
//! - geometry references (pixel bars) and repeated geometries (ten lamps,
//!   each with its own Dimmer) become cells (`301.1` …),
//! - channel functions/sets become named ranges (wheel slots with their
//!   colour and picture), Pan/Tilt PhysicalFrom/To become degrees.

pub mod model;

use pult_core::{Attribute, ChannelDef, ChannelRange, FixtureLook, FixtureType, Mode};
use std::collections::HashMap;
use std::io::{Cursor, Read};

#[derive(Debug, thiserror::Error)]
pub enum GdtfError {
    #[error("not a GDTF file (zip): {0}")]
    Zip(String),
    #[error("description.xml: {0}")]
    Xml(String),
    #[error("{0}")]
    Invalid(String),
}

/// Reads a `.gdtf` file, with the wheel slot pictures in `wheels/`.
pub fn import(gdtf: &[u8]) -> Result<FixtureType, GdtfError> {
    let mut zip =
        zip::ZipArchive::new(Cursor::new(gdtf)).map_err(|e| GdtfError::Zip(e.to_string()))?;
    let mut xml = String::new();
    zip.by_name("description.xml")
        .map_err(|e| GdtfError::Zip(e.to_string()))?
        .read_to_string(&mut xml)
        .map_err(|e| GdtfError::Zip(e.to_string()))?;
    let mut media = HashMap::new();
    for i in 0..zip.len() {
        let Ok(mut f) = zip.by_index(i) else { continue };
        let Ok(name) = f.name().map(|n| n.to_string()) else {
            continue;
        };
        let Some(file) = name.strip_prefix("wheels/").filter(|n| !n.contains('/')) else {
            continue;
        };
        if f.size() > MAX_MEDIA_BYTES {
            continue;
        }
        let mut bytes = Vec::new();
        if f.read_to_end(&mut bytes).is_err() {
            continue;
        }
        if let Some(url) = slot_image(file, &bytes) {
            let file = file.to_ascii_lowercase();
            if let Some((stem, _)) = file.rsplit_once('.') {
                media.insert(stem.to_string(), url.clone());
            }
            media.insert(file, url);
        }
    }
    parse(&xml, &media)
}

/// Parses `description.xml` on its own (no slot pictures).
pub fn parse_description(xml: &str) -> Result<FixtureType, GdtfError> {
    parse(xml, &HashMap::new())
}

/// Wheel slot pictures bigger than this are skipped.
const MAX_MEDIA_BYTES: u64 = 4 << 20;
/// Edge length of slot pictures kept in the fixture type (the show
/// carries them, so they stay small; tiles draw them at ~50 px).
const THUMB: u32 = 96;

/// A wheel slot picture as a small data URL: SVG kept as is (up to 64
/// KB), PNG/JPEG shrunk to 96 px PNG (grey when the picture is grey). `None` for anything else.
pub fn slot_image(file_name: &str, bytes: &[u8]) -> Option<String> {
    use base64::Engine;
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".svg") {
        let text = std::str::from_utf8(bytes).ok()?;
        return (bytes.len() <= 64 << 10 && text.contains("<svg"))
            .then(|| format!("data:image/svg+xml;base64,{}", b64(bytes)));
    }
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > THUMB || img.height() > THUMB {
        img.resize(THUMB, THUMB, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let img = if rgba.pixels().all(|p| p[0] == p[1] && p[1] == p[2]) {
        image::DynamicImage::ImageLumaA8(img.to_luma_alpha8())
    } else {
        image::DynamicImage::ImageRgba8(rgba)
    };
    let mut png = Vec::new();
    img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(format!("data:image/png;base64,{}", b64(&png)))
}

/// `media`: slot picture data URLs by lower-case file name, with and
/// without extension (GDTF `MediaFileName` usually leaves it out).
fn parse(xml: &str, media: &HashMap<String, String>) -> Result<FixtureType, GdtfError> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| GdtfError::Xml(e.to_string()))?;
    let ft = doc
        .descendants()
        .find(|n| n.has_tag_name("FixtureType"))
        .ok_or_else(|| GdtfError::Invalid("no FixtureType element".into()))?;
    let name = ft
        .attribute("LongName")
        .filter(|s| !s.is_empty())
        .or(ft.attribute("Name"))
        .unwrap_or("Unnamed")
        .to_string();
    let manufacturer = ft
        .attribute("Manufacturer")
        .unwrap_or("Unknown")
        .to_string();

    let geometries = ft.children().find(|n| n.has_tag_name("Geometries"));
    let parent_of = parents(geometries);

    let wheels = ft.children().find(|n| n.has_tag_name("Wheels"));
    let mut modes = Vec::new();
    for mode in ft.descendants().filter(|n| n.has_tag_name("DMXMode")) {
        let mode_name = mode.attribute("Name").unwrap_or("Default").to_string();
        let refs = geometry_references(geometries, mode.attribute("Geometry"));
        let mut raw: Vec<RawChannel> = Vec::new();
        for ch in mode.descendants().filter(|n| n.has_tag_name("DMXChannel")) {
            let Some(offsets) = parse_offsets(ch.attribute("Offset").unwrap_or("")) else {
                continue; // virtual channel
            };
            let logical = ch.children().find(|n| n.has_tag_name("LogicalChannel"));
            let Some(attr) = logical.and_then(|l| l.attribute("Attribute")) else {
                continue;
            };
            let bytes = offsets.len();
            let default = ch
                .attribute("Default")
                .or_else(|| {
                    // GDTF 1.2: default lives on the initial (or first) channel function.
                    let initial = ch.attribute("InitialFunction");
                    let funcs = logical?
                        .children()
                        .filter(|n| n.has_tag_name("ChannelFunction"));
                    let mut first = None;
                    for f in funcs {
                        first = first.or(Some(f));
                        if let (Some(init), Some(n)) = (initial, f.attribute("Name")) {
                            if init.ends_with(&format!(".{n}")) || init == n {
                                return f.attribute("Default");
                            }
                        }
                    }
                    first?.attribute("Default")
                })
                .and_then(|d| parse_dmx_value(d, bytes))
                .unwrap_or(0.0);
            let brk = ch.attribute("DMXBreak").unwrap_or("1");
            let geometry = ch.attribute("Geometry").unwrap_or("").to_string();
            let attribute = map_attribute(attr);
            let (ranges, physical) = logical
                .map(|l| ranges_of(wheels, media, l, bytes, &attribute))
                .unwrap_or_default();
            match refs.get(&geometry) {
                // A template channel: one copy per geometry reference,
                // shifted by the reference's DMX offset.
                Some(instances) => {
                    for (k, breaks) in instances {
                        let b = if brk == "Overwrite" {
                            breaks.last()
                        } else {
                            breaks.iter().find(|(n, _)| n == brk)
                        };
                        let Some((n, shift)) = b else { continue };
                        if n != "1" {
                            continue;
                        }
                        raw.push(RawChannel {
                            attribute: attribute.clone(),
                            offsets: offsets.iter().map(|o| o + shift).collect(),
                            default,
                            unit: Some(format!("ref:{k}")),
                            geometry: geometry.clone(),
                            ranges: ranges.clone(),
                            physical,
                        });
                    }
                }
                None if brk == "1" => raw.push(RawChannel {
                    attribute,
                    offsets,
                    default,
                    unit: None,
                    geometry,
                    ranges,
                    physical,
                }),
                None => {}
            }
        }
        if raw.is_empty() {
            continue;
        }
        let channels = assign_cells(raw, &parent_of);
        let footprint = channels
            .iter()
            .map(|c| c.offset.max(c.fine.unwrap_or(0)) + 1)
            .max()
            .unwrap_or(0);
        let has_dimmer = channels.iter().any(|c| c.attribute == Attribute::Dimmer);
        let has_color = channels.iter().any(|c| c.attribute.is_color_mix());
        modes.push(Mode {
            name: mode_name,
            footprint,
            channels,
            virtual_dimmer: !has_dimmer && has_color,
            dmx_curves: Default::default(),
            cell_grid: Default::default(),
        });
    }
    if modes.is_empty() {
        return Err(GdtfError::Invalid("no DMX modes with channels".into()));
    }
    Ok(FixtureType {
        id: type_id(&manufacturer, &name),
        manufacturer,
        name,
        modes,
        look: look_of(ft, geometries),
    })
}

/// Size and light for the 3D window: the first beam, the model of the
/// geometry it sits in (the head of a moving light) and the zoom range.
/// `None` without a beam.
fn look_of(ft: roxmltree::Node, geometries: Option<roxmltree::Node>) -> Option<FixtureLook> {
    let num =
        |n: roxmltree::Node, a: &str| n.attribute(a).and_then(|v| v.trim().parse::<f32>().ok());
    let mut beams: Vec<_> = geometries?
        .descendants()
        .filter(|n| n.has_tag_name("Beam") && n.attribute("BeamType") != Some("None"))
        .collect();
    // A Glow throws no beam: it only counts when there is nothing else.
    beams.sort_by_key(|n| n.attribute("BeamType") == Some("Glow"));
    let beam = *beams.first()?;
    let model = |name: &str| {
        ft.descendants()
            .find(|n| n.has_tag_name("Model") && n.attribute("Name") == Some(name))
    };
    // GDTF: Length = x, Width = y, Height = z. A lens or a pixel is flat, so
    // the first real body around the beam counts.
    let body = beam
        .ancestors()
        .skip(1)
        .filter_map(|g| model(g.attribute("Model")?))
        .map(|m| [num(m, "Length"), num(m, "Width"), num(m, "Height")].map(|v| v.unwrap_or(0.0)))
        .find(|s| s.iter().all(|v| *v >= 0.02))
        .unwrap_or([0.25, 0.25, 0.25]);
    let zoom = ft
        .descendants()
        .filter(|n| n.has_tag_name("ChannelFunction") && n.attribute("Attribute") == Some("Zoom"))
        .filter_map(|n| Some([num(n, "PhysicalFrom")?, num(n, "PhysicalTo")?]))
        .find(|z| z.iter().all(|v| (0.5..=179.0).contains(v)) && z[0] != z[1]);
    let angle = num(beam, "BeamAngle").filter(|a| *a > 0.0);
    Some(FixtureLook {
        body,
        lens: num(beam, "BeamRadius").filter(|r| *r > 0.0).unwrap_or(0.05),
        beam: angle.unwrap_or(25.0).clamp(0.5, 179.0),
        zoom,
        lumens: num(beam, "LuminousFlux")
            .filter(|l| *l > 0.0)
            .unwrap_or(5000.0),
    })
}

/// Geometry tree: parent of every geometry, by name.
fn parents(geometries: Option<roxmltree::Node>) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for g in geometries.iter().flat_map(|g| g.descendants()) {
        if let (Some(name), Some(parent)) = (g.attribute("Name"), g.parent_element()) {
            if let Some(pn) = parent.attribute("Name") {
                out.insert(name.to_string(), pn.to_string());
            }
        }
    }
    out
}

/// Per template geometry: each reference to it (document order) with its
/// breaks as (DMXBreak, 0-based DMX offset shift).
type References = HashMap<String, Vec<(usize, Vec<(String, u16)>)>>;

struct RawChannel {
    attribute: Attribute,
    offsets: Vec<u16>,
    default: f32,
    /// Set for channels of a geometry reference (one per instance).
    unit: Option<String>,
    geometry: String,
    ranges: Vec<ChannelRange>,
    physical: Option<[f32; 2]>,
}

/// Geometry references under a mode's root geometry: per referenced
/// (template) geometry, each reference in document order with its breaks
/// as (DMXBreak, 0-based DMX offset shift).
fn geometry_references(geometries: Option<roxmltree::Node>, root: Option<&str>) -> References {
    let mut out = References::new();
    let Some(root) = geometries
        .into_iter()
        .flat_map(|g| g.children())
        .find(|g| g.is_element() && root.is_none_or(|r| g.attribute("Name") == Some(r)))
    else {
        return out;
    };
    let mut k = 0;
    for r in root
        .descendants()
        .filter(|n| n.has_tag_name("GeometryReference"))
    {
        let Some(target) = r.attribute("Geometry") else {
            continue;
        };
        let breaks = r
            .children()
            .filter(|n| n.has_tag_name("Break"))
            .filter_map(|b| {
                let off = b.attribute("DMXOffset")?.trim().parse::<u16>().ok()?;
                let n = b.attribute("DMXBreak").unwrap_or("1").to_string();
                Some((n, off.checked_sub(1)?))
            })
            .collect();
        out.entry(target.to_string()).or_default().push((k, breaks));
        k += 1;
    }
    out
}

/// Gives every channel its unit. Geometry references are cells. Without
/// references, a geometry is a cell when an attribute of it also lives on
/// another geometry (ten "Dimmer" channels on Lamp1 … Lamp10) and it is
/// not a parent of another such geometry (a master dimmer on the body
/// stays on the main unit). Cells are numbered by their first channel.
fn cells_of(raw: &[RawChannel], parent_of: &HashMap<String, String>) -> HashMap<String, u16> {
    let mut attrs_by_geo: HashMap<&str, Vec<&Attribute>> = HashMap::new();
    for c in raw.iter().filter(|c| c.unit.is_none()) {
        attrs_by_geo
            .entry(&c.geometry)
            .or_default()
            .push(&c.attribute);
    }
    let repeated: Vec<&str> = attrs_by_geo
        .iter()
        .filter(|(g, attrs)| {
            attrs.iter().any(|a| {
                attrs_by_geo
                    .iter()
                    .any(|(o, other)| o != *g && other.contains(a))
            })
        })
        .map(|(g, _)| *g)
        .collect();
    let is_ancestor = |a: &str, of: &str| {
        let mut cur = parent_of.get(of);
        let mut hops = 0;
        while let Some(p) = cur {
            if p == a {
                return true;
            }
            hops += 1;
            if hops > 64 {
                break;
            }
            cur = parent_of.get(p);
        }
        false
    };
    let cell_geos: Vec<&str> = repeated
        .iter()
        .copied()
        .filter(|g| !repeated.iter().any(|o| o != g && is_ancestor(g, o)))
        .collect();
    let mut order: Vec<&RawChannel> = raw.iter().collect();
    order.sort_by_key(|c| c.offsets[0]);
    let mut cell_of: HashMap<String, u16> = HashMap::new();
    for c in order {
        if c.unit.is_some() || cell_geos.contains(&c.geometry.as_str()) {
            let next = cell_of.len() as u16 + 1;
            cell_of.entry(unit_key(c)).or_insert(next);
        }
    }
    cell_of
}

/// Names the unit a channel would be: its geometry reference or its geometry.
fn unit_key(c: &RawChannel) -> String {
    let geo = || format!("geo:{}", c.geometry);
    c.unit.clone().unwrap_or_else(geo)
}

/// The cell of every geometry that is one, in a mode without geometry
/// references (for the lenses of the 3D window).
fn geometry_cells(
    mode: roxmltree::Node,
    geometries: Option<roxmltree::Node>,
) -> HashMap<String, u16> {
    let raw: Vec<RawChannel> = mode
        .descendants()
        .filter(|n| n.has_tag_name("DMXChannel") && n.attribute("DMXBreak").unwrap_or("1") == "1")
        .filter_map(|ch| {
            let logical = ch.children().find(|n| n.has_tag_name("LogicalChannel"))?;
            Some(RawChannel {
                attribute: map_attribute(logical.attribute("Attribute")?),
                offsets: parse_offsets(ch.attribute("Offset").unwrap_or(""))?,
                default: 0.0,
                unit: None,
                geometry: ch.attribute("Geometry").unwrap_or("").to_string(),
                ranges: Vec::new(),
                physical: None,
            })
        })
        .collect();
    cells_of(&raw, &parents(geometries))
        .into_iter()
        .filter_map(|(k, c)| Some((k.strip_prefix("geo:")?.to_string(), c)))
        .collect()
}

/// Gives every channel its cell (see [`cells_of`]), in DMX order.
fn assign_cells(mut raw: Vec<RawChannel>, parent_of: &HashMap<String, String>) -> Vec<ChannelDef> {
    let cell_of = cells_of(&raw, parent_of);
    raw.sort_by_key(|c| c.offsets[0]);
    raw.iter()
        .map(|c| ChannelDef {
            attribute: c.attribute.clone(),
            offset: c.offsets[0],
            fine: c.offsets.get(1).copied(),
            default: c.default,
            cell: cell_of.get(&unit_key(c)).copied().unwrap_or(0),
            ranges: c.ranges.clone(),
            physical: c.physical,
        })
        .collect()
}

/// Named ranges of a logical channel and, for Pan/Tilt, its span in
/// degrees. Channel sets with a name (or a wheel slot) are ranges; a
/// function without named sets is one range. Fewer than two ranges = none.
fn ranges_of(
    wheels: Option<roxmltree::Node>,
    media: &HashMap<String, String>,
    logical: roxmltree::Node,
    bytes: usize,
    attribute: &Attribute,
) -> (Vec<ChannelRange>, Option<[f32; 2]>) {
    let step = 1.0 / (256f32.powi(bytes.clamp(1, 2) as i32) - 1.0);
    let from_of = |n: roxmltree::Node| {
        n.attribute("DMXFrom")
            .and_then(|d| parse_dmx_value(d, bytes))
            .unwrap_or(0.0)
    };
    let mut funcs: Vec<_> = logical
        .children()
        .filter(|n| n.has_tag_name("ChannelFunction"))
        .collect();
    funcs.sort_by(|a, b| from_of(*a).total_cmp(&from_of(*b)));
    let physical = if matches!(attribute, Attribute::Pan | Attribute::Tilt) {
        funcs.iter().find_map(|f| {
            let p = |k| f.attribute(k)?.trim().parse::<f32>().ok();
            let (a, b) = (p("PhysicalFrom")?, p("PhysicalTo")?);
            ((b - a).abs() > 1.0).then_some([a, b])
        })
    } else {
        None
    };
    let mut out = Vec::new();
    for (i, f) in funcs.iter().enumerate() {
        let f_from = from_of(*f);
        let f_to = funcs
            .get(i + 1)
            .map(|n| (from_of(*n) - step).max(f_from))
            .unwrap_or(1.0);
        let slots: Vec<roxmltree::Node> = f
            .attribute("Wheel")
            .and_then(|w| {
                wheels?
                    .children()
                    .find(|n| n.has_tag_name("Wheel") && n.attribute("Name") == Some(w))
            })
            .map(|w| w.children().filter(|n| n.has_tag_name("Slot")).collect())
            .unwrap_or_default();
        let mut sets: Vec<_> = f
            .children()
            .filter(|n| n.has_tag_name("ChannelSet"))
            .collect();
        sets.sort_by(|a, b| from_of(*a).total_cmp(&from_of(*b)));
        let before = out.len();
        for (k, set) in sets.iter().enumerate() {
            let slot = set
                .attribute("WheelSlotIndex")
                .and_then(|n| n.parse::<usize>().ok())
                .and_then(|n| slots.get(n.checked_sub(1)?));
            let name = set
                .attribute("Name")
                .filter(|s| !s.is_empty())
                .or_else(|| slot?.attribute("Name"));
            let Some(name) = name else { continue };
            let from = from_of(*set);
            let to = sets
                .get(k + 1)
                .map(|n| (from_of(*n) - step).max(from))
                .unwrap_or(f_to);
            out.push(ChannelRange {
                from,
                to,
                name: name.to_string(),
                color: slot.and_then(|s| s.attribute("Color")).and_then(cie_to_hex),
                image: slot
                    .and_then(|s| s.attribute("MediaFileName"))
                    .filter(|m| !m.is_empty())
                    .and_then(|m| media.get(&m.to_ascii_lowercase()))
                    .cloned(),
            });
        }
        if out.len() == before {
            let name = f
                .attribute("Name")
                .or(f.attribute("Attribute"))
                .unwrap_or("")
                .to_string();
            out.push(ChannelRange {
                from: f_from,
                to: f_to,
                name,
                color: None,
                image: None,
            });
        }
    }
    if out.len() < 2 {
        out.clear();
    }
    (out, physical)
}

/// GDTF colour "x,y,Y" (CIE 1931) → "#rrggbb", brightest component 255.
fn cie_to_hex(s: &str) -> Option<String> {
    let v: Vec<f32> = s
        .split(',')
        .map(|p| p.trim().parse().ok())
        .collect::<Option<_>>()?;
    let (x, y) = (*v.first()?, *v.get(1)?);
    if y <= 0.0 {
        return None;
    }
    let (cx, cz) = (x / y, (1.0 - x - y) / y);
    let lin = [
        3.2406 * cx - 1.5372 - 0.4986 * cz,
        -0.9689 * cx + 1.8758 + 0.0415 * cz,
        0.0557 * cx - 0.2040 + 1.0570 * cz,
    ];
    let max = lin.iter().cloned().fold(0.0f32, f32::max);
    if max <= 0.0 {
        return None;
    }
    let srgb = |c: f32| {
        let c = (c / max).clamp(0.0, 1.0);
        let g = if c <= 0.0031308 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (g * 255.0).round() as u8
    };
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        srgb(lin[0]),
        srgb(lin[1]),
        srgb(lin[2])
    ))
}

/// "1,2" → [0, 1] (0-based coarse, fine). `None` for virtual channels.
fn parse_offsets(s: &str) -> Option<Vec<u16>> {
    if s.is_empty() || s.eq_ignore_ascii_case("none") {
        return None;
    }
    let v: Vec<u16> = s
        .split(',')
        .map(|p| p.trim().parse::<u16>().ok().and_then(|n| n.checked_sub(1)))
        .collect::<Option<_>>()?;
    // Pult stores coarse + fine; 24/32-bit channels keep their top two bytes.
    (!v.is_empty()).then(|| v.into_iter().take(2).collect())
}

/// GDTF DMX values: "value/bytes" (e.g. "32767/2"), or a plain number.
fn parse_dmx_value(s: &str, channel_bytes: usize) -> Option<f32> {
    let (v, n) = match s.split_once('/') {
        Some((v, n)) => (v.trim().parse::<f64>().ok()?, n.trim().parse::<u32>().ok()?),
        None => (s.trim().parse::<f64>().ok()?, channel_bytes.max(1) as u32),
    };
    let max = 2f64.powi(8 * n.clamp(1, 4) as i32) - 1.0;
    Some((v / max).clamp(0.0, 1.0) as f32)
}

/// GDTF attribute names → Pult attributes.
pub fn map_attribute(name: &str) -> Attribute {
    match name {
        "Dimmer" => Attribute::Dimmer,
        "Pan" => Attribute::Pan,
        "Tilt" => Attribute::Tilt,
        "ColorAdd_R" => Attribute::ColorR,
        "ColorAdd_G" => Attribute::ColorG,
        "ColorAdd_B" => Attribute::ColorB,
        "ColorAdd_W" => Attribute::ColorW,
        "ColorAdd_RY" | "ColorAdd_A" => Attribute::ColorA,
        "ColorAdd_UV" => Attribute::ColorUV,
        "Color1" => Attribute::ColorWheel,
        "Shutter1" => Attribute::Shutter,
        "Zoom" => Attribute::Zoom,
        "Focus1" => Attribute::Focus,
        "Gobo1" => Attribute::Gobo,
        "Gobo1Pos" | "Gobo1PosRotate" => Attribute::GoboRotation,
        "Prism1" => Attribute::Prism,
        "Iris" => Attribute::Iris,
        "Frost1" => Attribute::Frost,
        "Control1" => Attribute::Control,
        other => Attribute::parse(other),
    }
}

/// "Martin Professional" + "Rush MH 1 Profile" → "martin-professional/rush-mh-1-profile".
pub fn type_id(manufacturer: &str, name: &str) -> String {
    format!(
        "{}/{}",
        pult_core::showfile::slug(manufacturer),
        pult_core::showfile::slug(name)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<GDTF DataVersion="1.2">
  <FixtureType Name="Spot 1" LongName="Test Spot One" Manufacturer="Acme Lights" FixtureTypeID="00000000-0000-0000-0000-000000000000">
    <DMXModes>
      <DMXMode Name="Standard" Geometry="Base">
        <DMXChannels>
          <DMXChannel DMXBreak="1" Offset="1,2" Geometry="Yoke" InitialFunction="Yoke_Pan.Pan.Pan 1">
            <LogicalChannel Attribute="Pan">
              <ChannelFunction Name="Pan 1" Attribute="Pan" DMXFrom="0/2" Default="32768/2"/>
            </LogicalChannel>
          </DMXChannel>
          <DMXChannel DMXBreak="1" Offset="3" Geometry="Head">
            <LogicalChannel Attribute="Dimmer">
              <ChannelFunction Name="Dimmer 1" Attribute="Dimmer" DMXFrom="0/1" Default="0/1"/>
            </LogicalChannel>
          </DMXChannel>
          <DMXChannel DMXBreak="1" Offset="4" Geometry="Head" Default="255/1">
            <LogicalChannel Attribute="Shutter1"/>
          </DMXChannel>
          <DMXChannel DMXBreak="1" Offset="None" Geometry="Head">
            <LogicalChannel Attribute="Dimmer"/>
          </DMXChannel>
          <DMXChannel DMXBreak="2" Offset="1" Geometry="Head">
            <LogicalChannel Attribute="Zoom"/>
          </DMXChannel>
          <DMXChannel DMXBreak="1" Offset="6" Geometry="Head">
            <LogicalChannel Attribute="Gobo2"/>
          </DMXChannel>
        </DMXChannels>
      </DMXMode>
      <DMXMode Name="RGB" Geometry="Base">
        <DMXChannels>
          <DMXChannel DMXBreak="1" Offset="1" Geometry="Head"><LogicalChannel Attribute="ColorAdd_R"/></DMXChannel>
          <DMXChannel DMXBreak="1" Offset="2" Geometry="Head"><LogicalChannel Attribute="ColorAdd_G"/></DMXChannel>
          <DMXChannel DMXBreak="1" Offset="3" Geometry="Head"><LogicalChannel Attribute="ColorAdd_B"/></DMXChannel>
        </DMXChannels>
      </DMXMode>
    </DMXModes>
  </FixtureType>
</GDTF>"#;

    #[test]
    fn wheel_slots_and_physical_degrees() {
        let xml = r#"<GDTF DataVersion="1.2"><FixtureType Name="W" Manufacturer="M">
  <Wheels><Wheel Name="Color1">
    <Slot Name="Open" Color="0.3127,0.3290,100"/>
    <Slot Name="Deep Red" Color="0.7,0.29,20"/>
  </Wheel></Wheels>
  <DMXModes><DMXMode Name="M"><DMXChannels>
    <DMXChannel Offset="1" Geometry="Head"><LogicalChannel Attribute="Color1">
      <ChannelFunction Name="Color" Attribute="Color1" DMXFrom="0/1" Wheel="Color1">
        <ChannelSet Name="" DMXFrom="0/1" WheelSlotIndex="1"/>
        <ChannelSet Name="" DMXFrom="10/1" WheelSlotIndex="2"/>
      </ChannelFunction>
      <ChannelFunction Name="Spin" Attribute="Color1WheelSpin" DMXFrom="128/1"/>
    </LogicalChannel></DMXChannel>
    <DMXChannel Offset="2,3" Geometry="Head"><LogicalChannel Attribute="Pan">
      <ChannelFunction Name="Pan" Attribute="Pan" DMXFrom="0/2" PhysicalFrom="-270" PhysicalTo="270"/>
    </LogicalChannel></DMXChannel>
  </DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>"#;
        let ft = parse_description(xml).unwrap();
        let m = &ft.modes[0];
        let wheel = &m.channels[0];
        let names: Vec<_> = wheel.ranges.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Open", "Deep Red", "Spin"]);
        assert_eq!(wheel.ranges[0].color.as_deref(), Some("#ffffff"));
        let red = wheel.ranges[1].color.clone().unwrap();
        assert!(red.starts_with("#ff"), "{red}");
        assert!((wheel.ranges[0].to - 9.0 / 255.0).abs() < 1e-4);
        assert!((wheel.ranges[1].to - 127.0 / 255.0).abs() < 1e-4);
        assert_eq!(wheel.range_at(0.3).unwrap().name, "Deep Red");
        assert_eq!(m.channels[1].physical, Some([-270.0, 270.0]));
        assert!(m.channels[1].ranges.is_empty());
    }

    fn gdtf_zip(xml: &str) -> Vec<u8> {
        gdtf_zip_with(xml, &[])
    }

    fn gdtf_zip_with(xml: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        let mut w = zip::ZipWriter::new(&mut buf);
        w.start_file("description.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(xml.as_bytes()).unwrap();
        for (name, bytes) in files {
            w.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(bytes).unwrap();
        }
        w.finish().unwrap();
        buf.into_inner()
    }

    fn png(size: u32) -> Vec<u8> {
        let img = image::GrayImage::from_fn(size, size, |x, _| image::Luma([(x % 256) as u8]));
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn gobo_slots_keep_their_pictures() {
        let xml = r#"<GDTF DataVersion="1.2"><FixtureType Name="G" Manufacturer="M">
  <Wheels><Wheel Name="Gobo1">
    <Slot Name="Open"/>
    <Slot Name="Stars" MediaFileName="stars"/>
    <Slot Name="Ring" MediaFileName="Ring.svg"/>
    <Slot Name="Lost" MediaFileName="missing"/>
  </Wheel></Wheels>
  <DMXModes><DMXMode Name="M"><DMXChannels>
    <DMXChannel Offset="1" Geometry="Head"><LogicalChannel Attribute="Gobo1">
      <ChannelFunction Name="Gobo" Attribute="Gobo1" DMXFrom="0/1" Wheel="Gobo1">
        <ChannelSet Name="" DMXFrom="0/1" WheelSlotIndex="1"/>
        <ChannelSet Name="" DMXFrom="10/1" WheelSlotIndex="2"/>
        <ChannelSet Name="" DMXFrom="20/1" WheelSlotIndex="3"/>
        <ChannelSet Name="" DMXFrom="30/1" WheelSlotIndex="4"/>
      </ChannelFunction>
    </LogicalChannel></DMXChannel>
  </DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>"#;
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4"/></svg>"#;
        let big = png(600);
        let ft = import(&gdtf_zip_with(
            xml,
            &[("wheels/stars.png", &big), ("wheels/Ring.svg", svg)],
        ))
        .unwrap();
        let r = &ft.modes[0].channels[0].ranges;
        assert_eq!(r[0].image, None);
        let stars = r[1].image.as_deref().unwrap();
        assert!(stars.starts_with("data:image/png;base64,"));
        // Shrunk to a thumbnail.
        assert!(stars.len() < big.len(), "{} vs {}", stars.len(), big.len());
        assert!(r[2]
            .image
            .as_deref()
            .unwrap()
            .starts_with("data:image/svg+xml;base64,"));
        assert_eq!(r[3].image, None);
        // Without the zip there are no pictures.
        let plain = parse_description(xml).unwrap();
        assert!(plain.modes[0].channels[0]
            .ranges
            .iter()
            .all(|r| r.image.is_none()));
    }

    #[test]
    fn slot_image_rejects_garbage() {
        assert_eq!(slot_image("a.png", b"nope"), None);
        assert_eq!(slot_image("a.svg", b"not svg"), None);
        let small = slot_image("a.png", &png(16)).unwrap();
        assert!(small.starts_with("data:image/png;base64,"));
    }

    #[test]
    fn imports_modes_channels_and_defaults() {
        let ft = import(&gdtf_zip(XML)).unwrap();
        assert_eq!(ft.id, "acme-lights/test-spot-one");
        assert_eq!(ft.manufacturer, "Acme Lights");
        assert_eq!(ft.modes.len(), 2);

        let m = &ft.modes[0];
        assert_eq!(m.name, "Standard");
        assert_eq!(m.footprint, 6);
        assert!(!m.virtual_dimmer);
        let attrs: Vec<_> = m.channels.iter().map(|c| c.attribute.clone()).collect();
        assert_eq!(
            attrs,
            vec![
                Attribute::Pan,
                Attribute::Dimmer,
                Attribute::Shutter,
                Attribute::Other("Gobo2".into())
            ],
            "virtual and second-break channels are skipped"
        );
        let pan = &m.channels[0];
        assert_eq!((pan.offset, pan.fine), (0, Some(1)));
        assert!((pan.default - 0.5).abs() < 0.001);
        assert_eq!(m.channels[2].default, 1.0);

        let rgb = &ft.modes[1];
        assert!(rgb.virtual_dimmer);
        assert_eq!(rgb.footprint, 3);
    }

    #[test]
    fn imported_type_works_in_a_show() {
        use pult_core::sample::sample_show;
        use pult_core::*;
        let ft = import(&gdtf_zip(XML)).unwrap();
        let mut show = sample_show();
        let id = ft.id.clone();
        show.fixture_types.push(ft);
        show.fixtures.push(Fixture {
            id: 900.into(),
            name: "GDTF spot".into(),
            fixture_type: id,
            mode: "Standard".into(),
            patch: Some(DmxAddress {
                universe: 1,
                address: 200,
            }),
            position: None,
            invert_pan: false,
            invert_tilt: false,
            reverse_cells: false,
            rotation: None,
            dmx_curves: Default::default(),
            defaults: Default::default(),
            default_presets: Default::default(),
        });
        assert!(show.validate().is_empty(), "{:?}", show.validate());
        let mut st = EngineState::default();
        st.select(fids([900]));
        st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
        let u = render(&show, &st, 0.0).universes[&1];
        assert_eq!(&u[199..205], &[128, 0, 255, 255, 0, 0]);
    }

    #[test]
    fn geometry_references_become_cells() {
        let xml = r#"<GDTF><FixtureType Name="Bar" Manufacturer="Acme">
  <Geometries>
    <Geometry Name="Body">
      <Geometry Name="Master"/>
      <GeometryReference Name="Px1" Geometry="Pixel"><Break DMXBreak="1" DMXOffset="2"/></GeometryReference>
      <GeometryReference Name="Px2" Geometry="Pixel"><Break DMXBreak="1" DMXOffset="5"/></GeometryReference>
      <GeometryReference Name="Px3" Geometry="Pixel"><Break DMXBreak="1" DMXOffset="8"/></GeometryReference>
    </Geometry>
    <Geometry Name="Pixel"/>
  </Geometries>
  <DMXModes><DMXMode Name="10ch" Geometry="Body"><DMXChannels>
    <DMXChannel DMXBreak="1" Offset="1" Geometry="Master"><LogicalChannel Attribute="Dimmer"/></DMXChannel>
    <DMXChannel DMXBreak="Overwrite" Offset="1" Geometry="Pixel"><LogicalChannel Attribute="ColorAdd_R"/></DMXChannel>
    <DMXChannel DMXBreak="Overwrite" Offset="2" Geometry="Pixel"><LogicalChannel Attribute="ColorAdd_G"/></DMXChannel>
    <DMXChannel DMXBreak="Overwrite" Offset="3" Geometry="Pixel"><LogicalChannel Attribute="ColorAdd_B"/></DMXChannel>
  </DMXChannels></DMXMode></DMXModes>
</FixtureType></GDTF>"#;
        let ft = parse_description(xml).unwrap();
        let m = &ft.modes[0];
        assert_eq!(m.footprint, 10);
        let got: Vec<_> = m
            .channels
            .iter()
            .map(|c| (c.attribute.name().to_string(), c.offset, c.cell))
            .collect();
        assert_eq!(got[0], ("Dimmer".into(), 0, 0));
        assert_eq!(got[1], ("ColorR".into(), 1, 1));
        assert_eq!(got[4], ("ColorR".into(), 4, 2));
        assert_eq!(got[9], ("ColorB".into(), 9, 3));
        assert_eq!(m.cells(), 3);
        assert!(!m.virtual_dimmer, "the master dimmer is real");
    }

    #[test]
    fn repeated_geometries_become_cells() {
        // Ten lamps, each its own geometry with a Dimmer; a strobe on the body.
        let lamps: String = (1..=10)
            .map(|i| format!(r#"<Geometry Name="Lamp{i}"/>"#))
            .collect();
        let chans: String = (1..=10)
            .map(|i| {
                format!(
                    r#"<DMXChannel DMXBreak="1" Offset="{i}" Geometry="Lamp{i}"><LogicalChannel Attribute="Dimmer"/></DMXChannel>"#
                )
            })
            .collect();
        let xml = format!(
            r#"<GDTF><FixtureType Name="Strip" Manufacturer="Acme"><Geometries><Geometry Name="Body">{lamps}</Geometry></Geometries>
<DMXModes><DMXMode Name="11ch" Geometry="Body"><DMXChannels>{chans}
<DMXChannel DMXBreak="1" Offset="11" Geometry="Body"><LogicalChannel Attribute="Shutter1"/></DMXChannel>
</DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>"#
        );
        let ft = parse_description(&xml).unwrap();
        let m = &ft.modes[0];
        assert_eq!(m.cells(), 10);
        for c in 1..=10u16 {
            let ch = m.channels.iter().find(|x| x.cell == c).unwrap();
            assert_eq!((ch.offset, &ch.attribute), (c - 1, &Attribute::Dimmer));
        }
        assert_eq!(m.channels[10].cell, 0);
        assert!(m.unit_has(0, &Attribute::Shutter) && !m.unit_has(0, &Attribute::Dimmer));
    }

    #[test]
    fn rejects_garbage() {
        assert!(matches!(import(b"not a zip"), Err(GdtfError::Zip(_))));
        assert!(matches!(
            parse_description("<x/>"),
            Err(GdtfError::Invalid(_))
        ));
    }
}
