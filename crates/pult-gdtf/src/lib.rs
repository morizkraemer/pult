//! GDTF import: turns a `.gdtf` file (a zip with `description.xml`) into a
//! Pult [`FixtureType`].
//!
//! What is read: manufacturer, name, every DMX mode, and per channel its
//! attribute, coarse/fine offsets and default value. Current limits:
//! - only DMX break 1 (multi-break fixtures lose their other breaks),
//! - channels of repeated geometries (pixel bars) all map to the fixture's
//!   one attribute of that name, so they move together,
//! - wheels, physical descriptions and channel sets are not used yet.

use pult_core::{Attribute, ChannelDef, FixtureType, Mode};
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

    let mut modes = Vec::new();
    for mode in ft.descendants().filter(|n| n.has_tag_name("DMXMode")) {
        let mode_name = mode.attribute("Name").unwrap_or("Default").to_string();
        let mut channels = Vec::new();
        for ch in mode.descendants().filter(|n| n.has_tag_name("DMXChannel")) {
            if ch.attribute("DMXBreak").unwrap_or("1") != "1" {
                continue;
            }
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
            channels.push(ChannelDef {
                attribute: map_attribute(attr),
                offset: offsets[0],
                fine: offsets.get(1).copied(),
                default,
            });
        }
        if channels.is_empty() {
            continue;
        }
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
            id: 900,
            name: "GDTF spot".into(),
            fixture_type: id,
            mode: "Standard".into(),
            patch: Some(DmxAddress {
                universe: 1,
                address: 200,
            }),
            position: None,
        });
        assert!(show.validate().is_empty(), "{:?}", show.validate());
        let mut st = EngineState::default();
        st.select(vec![900]);
        st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
        let u = render(&show, &st, 0.0).universes[&1];
        assert_eq!(&u[199..205], &[128, 0, 255, 255, 0, 0]);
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
