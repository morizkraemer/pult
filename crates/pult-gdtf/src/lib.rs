//! GDTF import: turns a `.gdtf` file (a zip with `description.xml`) into a
//! Pult [`FixtureType`].
//!
//! What is read: manufacturer, name, every DMX mode, and per channel its
//! attribute, coarse/fine offsets and default value. Current limits:
//! - only DMX break 1 (multi-break fixtures lose their other breaks),
//! - geometry references (pixel bars) and repeated geometries (ten lamps,
//!   each with its own Dimmer) become cells (`301.1` …),
//! - wheels, physical descriptions and channel sets are not used yet.

use pult_core::{Attribute, ChannelDef, FixtureType, Mode};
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

/// Reads a `.gdtf` file.
pub fn import(gdtf: &[u8]) -> Result<FixtureType, GdtfError> {
    let mut zip =
        zip::ZipArchive::new(Cursor::new(gdtf)).map_err(|e| GdtfError::Zip(e.to_string()))?;
    let mut xml = String::new();
    zip.by_name("description.xml")
        .map_err(|e| GdtfError::Zip(e.to_string()))?
        .read_to_string(&mut xml)
        .map_err(|e| GdtfError::Zip(e.to_string()))?;
    parse_description(&xml)
}

/// Parses `description.xml` on its own.
pub fn parse_description(xml: &str) -> Result<FixtureType, GdtfError> {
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

    // Geometry tree: parent of every geometry, by name.
    let geometries = ft.children().find(|n| n.has_tag_name("Geometries"));
    let mut parent_of: HashMap<String, String> = HashMap::new();
    for g in geometries.iter().flat_map(|g| g.descendants()) {
        if let (Some(name), Some(parent)) = (g.attribute("Name"), g.parent_element()) {
            if let Some(pn) = parent.attribute("Name") {
                parent_of.insert(name.to_string(), pn.to_string());
            }
        }
    }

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
                        });
                    }
                }
                None if brk == "1" => raw.push(RawChannel {
                    attribute,
                    offsets,
                    default,
                    unit: None,
                    geometry,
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
    })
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
fn assign_cells(raw: Vec<RawChannel>, parent_of: &HashMap<String, String>) -> Vec<ChannelDef> {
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
    let unit_key = |c: &RawChannel| -> Option<String> {
        c.unit.clone().or_else(|| {
            cell_geos
                .contains(&c.geometry.as_str())
                .then(|| format!("geo:{}", c.geometry))
        })
    };
    let mut order: Vec<&RawChannel> = raw.iter().collect();
    order.sort_by_key(|c| c.offsets[0]);
    let mut cell_of: HashMap<String, u16> = HashMap::new();
    for c in &order {
        if let Some(k) = unit_key(c) {
            let next = cell_of.len() as u16 + 1;
            cell_of.entry(k).or_insert(next);
        }
    }
    order
        .into_iter()
        .map(|c| ChannelDef {
            attribute: c.attribute.clone(),
            offset: c.offsets[0],
            fine: c.offsets.get(1).copied(),
            default: c.default,
            cell: unit_key(c).map(|k| cell_of[&k]).unwrap_or(0),
        })
        .collect()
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

    fn gdtf_zip(xml: &str) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        let mut w = zip::ZipWriter::new(&mut buf);
        w.start_file("description.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(xml.as_bytes()).unwrap();
        w.finish().unwrap();
        buf.into_inner()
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
