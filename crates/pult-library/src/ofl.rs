//! Open Fixture Library JSON → Pult [`FixtureType`].
//!
//! OFL (open-fixture-library.org, MIT licensed) does not export GDTF, so
//! Pult reads its own JSON format. What is read: every mode with its channel
//! list (including `null` gaps, fine channels, switching channels and matrix
//! inserts), each channel's attribute from its capabilities, and its default.
//! Matrix pixels (and pixel groups) become cells, `301.1` … in the order
//! the mode first uses them. 24-bit channels keep their top two bytes. OFL says its format may change, so everything unknown degrades to
//! a plain named attribute instead of failing.

use pult_core::{Attribute, ChannelDef, ChannelRange, FixtureLook, FixtureType, Mode};
use serde_json::{Map, Value};
use std::collections::HashMap;

#[derive(Debug, thiserror::Error)]
pub enum OflError {
    #[error("not OFL fixture JSON: {0}")]
    Json(String),
    #[error("{0}")]
    Invalid(String),
}

/// A channel as found by key: its definition, the key it was defined under
/// (the template key for matrix channels), and the `$pixelKey` it resolved with.
struct Found<'a> {
    def: &'a Map<String, Value>,
    origin: String,
    /// `Some(coarse key)` when the key is a fine alias.
    fine_of: Option<String>,
    /// The `$pixelKey` of a matrix (template) channel: its cell.
    pixel: Option<String>,
}

pub struct Converter<'a> {
    fixture: &'a Map<String, Value>,
    channels: &'a Map<String, Value>,
    templates: Option<&'a Map<String, Value>>,
    /// Gobo pictures (data URLs) by OFL resource name ("gobos/rays").
    images: &'a HashMap<String, String>,
}

/// Parses an OFL fixture file. `manufacturer` is the display name from
/// `manufacturers.json` (fixture files only carry the manufacturer key).
pub fn convert(json: &[u8], manufacturer: &str) -> Result<FixtureType, OflError> {
    convert_with_images(json, manufacturer, &HashMap::new())
}

/// Gobo resources the fixture's wheel slots name ("gobos/rays"), to fetch
/// before [`convert_with_images`].
pub fn gobo_resources(json: &[u8]) -> Vec<String> {
    let Ok(v) = serde_json::from_slice::<Value>(json) else {
        return vec![];
    };
    let mut out: Vec<String> = v
        .get("wheels")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|w| w.values())
        .filter_map(|w| w.get("slots")?.as_array())
        .flatten()
        .filter_map(|s| s.get("resource")?.as_str())
        .filter(|r| valid_resource(r))
        .map(String::from)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// "gobos/name" or "gobos/aliases/…": safe to put into a URL.
fn valid_resource(r: &str) -> bool {
    r.starts_with("gobos/")
        && !r.contains("..")
        && r.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '/' | '.'))
}

/// [`convert`], with gobo slot pictures by resource name.
pub fn convert_with_images(
    json: &[u8],
    manufacturer: &str,
    images: &HashMap<String, String>,
) -> Result<FixtureType, OflError> {
    let v: Value = serde_json::from_slice(json).map_err(|e| OflError::Json(e.to_string()))?;
    let fixture = v
        .as_object()
        .ok_or_else(|| OflError::Json("top level is not an object".into()))?;
    if let Some(to) = fixture.get("redirectTo").and_then(Value::as_str) {
        return Err(OflError::Invalid(format!("redirects to {to}")));
    }
    let name = fixture
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| OflError::Invalid("fixture has no name".into()))?
        .to_string();
    let empty = Map::new();
    let c = Converter {
        fixture,
        channels: fixture
            .get("availableChannels")
            .and_then(Value::as_object)
            .unwrap_or(&empty),
        templates: fixture.get("templateChannels").and_then(Value::as_object),
        images,
    };
    let mut modes = Vec::new();
    for m in fixture
        .get("modes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let mode_name = m
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Default")
            .to_string();
        let keys = c.mode_slots(m);
        let mode = c.mode(mode_name, &keys);
        if !mode.channels.is_empty() {
            modes.push(mode);
        }
    }
    if modes.is_empty() {
        return Err(OflError::Invalid("no modes with channels".into()));
    }
    Ok(FixtureType {
        id: pult_gdtf::type_id(manufacturer, &name),
        manufacturer: manufacturer.to_string(),
        name,
        modes,
        look: look_of(fixture),
    })
}

/// Size and light for the 3D window from OFL's `physical` block (mm, lm);
/// `None` when it says nothing about them.
fn look_of(fixture: &Map<String, Value>) -> Option<FixtureLook> {
    let p = fixture.get("physical")?;
    let num = |path: &str| p.pointer(path).and_then(Value::as_f64).map(|v| v as f32);
    // OFL: width, height, depth.
    let size = |i: usize| num(&format!("/dimensions/{i}")).filter(|v| *v > 0.0);
    let body = match (size(0), size(2), size(1)) {
        (Some(w), Some(d), Some(h)) => Some([w / 1000.0, d / 1000.0, h / 1000.0]),
        _ => None,
    };
    let angle = |i: usize| num(&format!("/lens/degreesMinMax/{i}")).filter(|v| *v > 0.0);
    let (lo, hi) = (angle(0), angle(1));
    if body.is_none() && lo.is_none() {
        return None;
    }
    // Zoom 0 is wide when the zoom channel says so, else narrow.
    let wide_first = fixture
        .get("availableChannels")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|c| c.values())
        .filter_map(Value::as_object)
        .flat_map(capabilities_of)
        .find(|c| c.get("type").and_then(Value::as_str) == Some("Zoom"))
        .and_then(|c| {
            c.get("angleStart")
                .and_then(Value::as_str)
                .map(|a| a == "wide" || a == "100%")
        })
        .unwrap_or(false);
    let zoom = match (lo, hi) {
        (Some(a), Some(b)) if a != b => Some(if wide_first { [b, a] } else { [a, b] }),
        _ => None,
    };
    let body = body.unwrap_or([0.25, 0.25, 0.25]);
    Some(FixtureLook {
        body,
        lens: (body[0].min(body[1]) * 0.35).clamp(0.02, 0.15),
        beam: lo.unwrap_or(25.0).clamp(0.5, 179.0),
        zoom,
        lumens: num("/bulb/lumens").filter(|l| *l > 0.0).unwrap_or(5000.0),
    })
}

/// Redirect target of an OFL fixture file ("manufacturer/key"), if it is one.
pub fn redirect(json: &[u8]) -> Option<String> {
    let v: Value = serde_json::from_slice(json).ok()?;
    v.get("redirectTo")?.as_str().map(str::to_string)
}

impl<'a> Converter<'a> {
    /// The mode's DMX slots in order: `None` is an unused channel.
    fn mode_slots(&self, mode: &Value) -> Vec<Option<String>> {
        let mut out = Vec::new();
        for ch in mode
            .get("channels")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            match ch {
                Value::String(k) => out.push(Some(k.clone())),
                Value::Object(insert) => {
                    let pixels = self.repeat_for(insert.get("repeatFor"));
                    let tpl: Vec<&str> = insert
                        .get("templateChannels")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect();
                    let per_channel =
                        insert.get("channelOrder").and_then(Value::as_str) == Some("perChannel");
                    let fill = |t: &str, p: &str| Some(t.replace("$pixelKey", p));
                    if per_channel {
                        for t in &tpl {
                            for p in &pixels {
                                out.push(fill(t, p));
                            }
                        }
                    } else {
                        for p in &pixels {
                            for t in &tpl {
                                out.push(fill(t, p));
                            }
                        }
                    }
                }
                _ => out.push(None),
            }
        }
        out
    }

    /// Pixel (group) keys of a matrix insert's `repeatFor`.
    fn repeat_for(&self, r: Option<&Value>) -> Vec<String> {
        let matrix = self.fixture.get("matrix");
        match r {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect(),
            Some(Value::String(s)) if s == "eachPixelGroup" => matrix
                .and_then(|m| m.get("pixelGroups"))
                .and_then(Value::as_object)
                .map(|g| g.keys().cloned().collect())
                .unwrap_or_default(),
            Some(Value::String(_)) => pixel_keys(matrix),
            _ => vec![],
        }
    }

    fn lookup(&self, key: &str) -> Option<Found<'a>> {
        if let Some(def) = self.channels.get(key).and_then(Value::as_object) {
            return Some(Found {
                def,
                origin: key.to_string(),
                fine_of: None,
                pixel: None,
            });
        }
        // Fine alias of a plain channel.
        for (k, v) in self.channels {
            if aliases(v).iter().any(|a| a == key) {
                return Some(Found {
                    def: v.as_object()?,
                    origin: k.clone(),
                    fine_of: Some(k.clone()),
                    pixel: None,
                });
            }
        }
        // Template channel resolved with a pixel key ("Red 3", "Red 3 fine").
        for (t, v) in self.templates.into_iter().flatten() {
            if let Some(px) = match_template(t, key) {
                return Some(Found {
                    def: v.as_object()?,
                    origin: t.clone(),
                    fine_of: None,
                    pixel: Some(px),
                });
            }
            for a in aliases(v) {
                if let Some(px) = match_template(&a, key) {
                    return Some(Found {
                        def: v.as_object()?,
                        origin: t.clone(),
                        fine_of: Some(t.replace("$pixelKey", &px)),
                        pixel: Some(px),
                    });
                }
            }
        }
        None
    }

    /// Switching channel alias → the channel it is at the controlling
    /// channel's default value (`None` = switched to nothing).
    fn switch_target(&self, alias: &str) -> Option<Option<String>> {
        for v in self.channels.values() {
            let caps = capabilities(v);
            if !caps
                .iter()
                .any(|c| c.get("switchChannels").and_then(|s| s.get(alias)).is_some())
            {
                continue;
            }
            let default = v.get("defaultValue").and_then(Value::as_f64).unwrap_or(0.0);
            let active = caps
                .iter()
                .find(|c| in_range(c, default))
                .or(caps.first())?;
            let target = active.get("switchChannels")?.get(alias)?;
            return Some(target.as_str().map(String::from));
        }
        None
    }

    fn mode(&self, name: String, slots: &[Option<String>]) -> Mode {
        let mut channels: Vec<ChannelDef> = Vec::new();
        let mut by_key: HashMap<String, usize> = HashMap::new();
        let mut origin_of_attr: HashMap<(u16, Attribute), String> = HashMap::new();
        // Matrix pixels become cells, numbered in order of first use.
        let mut cell_of: HashMap<String, u16> = HashMap::new();
        let mut fines: Vec<(String, u16)> = Vec::new();
        let footprint = slots.len() as u16;

        for (i, slot) in slots.iter().enumerate() {
            let Some(key) = slot else { continue };
            // Switching channels first: their alias ("Red 1 / Running
            // Speed") can look like a matrix channel ("Red $pixelKey").
            let key = match self.switch_target(key) {
                Some(Some(t)) => t,
                Some(None) => continue,
                None => key.clone(),
            };
            let found = self.lookup(&key);
            let Some(found) = found else {
                // Unknown key: keep the slot as a named attribute.
                channels.push(ChannelDef {
                    attribute: Attribute::Other(key.clone()),
                    offset: i as u16,
                    fine: None,
                    default: 0.0,
                    cell: 0,
                    ranges: vec![],
                    physical: None,
                });
                continue;
            };
            if let Some(coarse) = found.fine_of {
                fines.push((coarse, i as u16));
                continue;
            }
            // "Reserved for future use" and the like: a channel that does
            // nothing gets no attribute (no encoder, no sheet column); the
            // slot stays in the footprint and outputs 0.
            let caps = capabilities_of(found.def);
            if !caps.is_empty()
                && caps
                    .iter()
                    .all(|c| c.get("type").and_then(Value::as_str) == Some("NoFunction"))
            {
                continue;
            }
            let cell = match &found.pixel {
                None => 0,
                Some(px) => {
                    let next = cell_of.len() as u16 + 1;
                    *cell_of.entry(px.clone()).or_insert(next)
                }
            };
            let mut attribute = attribute_of(self.fixture, &key, found.def);
            // Two different channels of one unit must not share an
            // attribute; each pixel is its own cell.
            match origin_of_attr.get(&(cell, attribute.clone())) {
                Some(o) if *o != found.origin => attribute = Attribute::Other(key.clone()),
                _ => {
                    origin_of_attr.insert((cell, attribute.clone()), found.origin.clone());
                }
            }
            by_key.insert(key.clone(), channels.len());
            channels.push(ChannelDef {
                default: default_of(found.def, &attribute),
                ranges: ranges_of(self.fixture, self.images, &found.origin, found.def),
                physical: physical_of(found.def, &attribute),
                attribute,
                offset: i as u16,
                fine: None,
                cell,
            });
        }
        for (coarse, off) in fines {
            if let Some(&ix) = by_key.get(&coarse) {
                if channels[ix].fine.is_none() {
                    channels[ix].fine = Some(off);
                }
            }
        }
        let has_dimmer = channels.iter().any(|c| c.attribute == Attribute::Dimmer);
        let has_color = channels.iter().any(|c| c.attribute.is_color_mix());
        Mode {
            name,
            footprint,
            channels,
            virtual_dimmer: !has_dimmer && has_color,
            dmx_curves: Default::default(),
            cell_grid: Default::default(),
        }
    }
}

fn aliases(v: &Value) -> Vec<String> {
    v.get("fineChannelAliases")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect()
}

fn capabilities_of(def: &Map<String, Value>) -> Vec<Map<String, Value>> {
    capabilities(&Value::Object(def.clone()))
        .into_iter()
        .cloned()
        .collect()
}

fn capabilities(v: &Value) -> Vec<&Map<String, Value>> {
    if let Some(c) = v.get("capability").and_then(Value::as_object) {
        return vec![c];
    }
    v.get("capabilities")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .collect()
}

fn in_range(cap: &Map<String, Value>, v: f64) -> bool {
    match cap.get("dmxRange").and_then(Value::as_array) {
        Some(r) if r.len() == 2 => {
            let lo = r[0].as_f64().unwrap_or(0.0);
            let hi = r[1].as_f64().unwrap_or(0.0);
            (lo..=hi).contains(&v)
        }
        _ => true,
    }
}

/// "Red $pixelKey" matched against "Red 12" → Some("12").
fn match_template(template: &str, key: &str) -> Option<String> {
    let (pre, post) = template.split_once("$pixelKey")?;
    let mid = key.strip_prefix(pre)?.strip_suffix(post)?;
    (!mid.is_empty()).then(|| mid.to_string())
}

fn pixel_keys(matrix: Option<&Value>) -> Vec<String> {
    let Some(m) = matrix else { return vec![] };
    if let Some(keys) = m.get("pixelKeys") {
        let mut out = Vec::new();
        collect_strings(keys, &mut out);
        return out;
    }
    let count: Vec<usize> = m
        .get("pixelCount")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|n| n.as_u64().unwrap_or(1) as usize)
        .collect();
    let (x, y, z) = (
        *count.first().unwrap_or(&1),
        *count.get(1).unwrap_or(&1),
        *count.get(2).unwrap_or(&1),
    );
    let dims = [x, y, z].iter().filter(|&&d| d > 1).count();
    let mut out = Vec::new();
    for zi in 1..=z {
        for yi in 1..=y {
            for xi in 1..=x {
                out.push(if dims <= 1 {
                    (xi.max(yi).max(zi)).to_string()
                } else {
                    format!("({xi}, {yi}, {zi})")
                });
            }
        }
    }
    out
}

fn collect_strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| collect_strings(x, out)),
        _ => {}
    }
}

/// What a channel means, from its first capability that does something.
fn attribute_of(fixture: &Map<String, Value>, key: &str, def: &Map<String, Value>) -> Attribute {
    let v = Value::Object(def.clone());
    let caps = capabilities(&v);
    let cap = caps
        .iter()
        .find(|c| c.get("type").and_then(Value::as_str) != Some("NoFunction"))
        .or(caps.first());
    let Some(cap) = cap else {
        return Attribute::Other(key.to_string());
    };
    let ty = cap.get("type").and_then(Value::as_str).unwrap_or("");
    match ty {
        "Intensity" => Attribute::Dimmer,
        "ColorIntensity" => match cap.get("color").and_then(Value::as_str).unwrap_or("") {
            "Red" => Attribute::ColorR,
            "Green" => Attribute::ColorG,
            "Blue" => Attribute::ColorB,
            "White" | "Warm White" | "Cold White" => Attribute::ColorW,
            "Amber" => Attribute::ColorA,
            "UV" => Attribute::ColorUV,
            "Cyan" => Attribute::Other("ColorSub_C".into()),
            "Magenta" => Attribute::Other("ColorSub_M".into()),
            "Yellow" => Attribute::Other("ColorSub_Y".into()),
            other if !other.is_empty() => Attribute::Other(other.into()),
            _ => Attribute::Other(key.into()),
        },
        "ColorPreset" => Attribute::Other("ColorMacro".into()),
        "ColorTemperature" => Attribute::Other("CTC".into()),
        "Pan" | "PanContinuous" => Attribute::Pan,
        "Tilt" | "TiltContinuous" => Attribute::Tilt,
        "PanTiltSpeed" => Attribute::Other("PanTiltSpeed".into()),
        "ShutterStrobe" => Attribute::Shutter,
        "Zoom" | "BeamAngle" => Attribute::Zoom,
        "Focus" => Attribute::Focus,
        "Iris" => Attribute::Iris,
        "Frost" => Attribute::Frost,
        "Prism" => Attribute::Prism,
        "PrismRotation" => Attribute::Other("PrismRotation".into()),
        "Speed" | "EffectSpeed" => Attribute::Speed,
        "Maintenance" => Attribute::Control,
        "WheelSlot" | "WheelShake" | "WheelSlotRotation" | "WheelRotation" => {
            let wheel = cap
                .get("wheel")
                .and_then(|w| match w {
                    Value::String(s) => Some(s.as_str()),
                    Value::Array(a) => a.first().and_then(Value::as_str),
                    _ => None,
                })
                .unwrap_or(key);
            let rotation = ty != "WheelSlot";
            match (wheel_kind(fixture, wheel), rotation) {
                (WheelKind::Color, false) => Attribute::ColorWheel,
                (WheelKind::Color, true) => Attribute::Other("ColorWheelRotation".into()),
                (WheelKind::Gobo, false) => Attribute::Gobo,
                (WheelKind::Gobo, true) => Attribute::GoboRotation,
                (WheelKind::Prism, false) => Attribute::Prism,
                (WheelKind::Prism, true) => Attribute::Other("PrismRotation".into()),
                (WheelKind::Other, _) => Attribute::Other(key.into()),
            }
        }
        _ => Attribute::Other(key.into()),
    }
}

enum WheelKind {
    Color,
    Gobo,
    Prism,
    Other,
}

fn wheel_kind(fixture: &Map<String, Value>, wheel: &str) -> WheelKind {
    let slots = fixture
        .get("wheels")
        .and_then(|w| w.get(wheel))
        .and_then(|w| w.get("slots"))
        .and_then(Value::as_array);
    let mut counts = [0usize; 3];
    for s in slots.into_iter().flatten() {
        match s.get("type").and_then(Value::as_str).unwrap_or("") {
            "Color" => counts[0] += 1,
            "Gobo" | "AnimationGoboStart" | "AnimationGoboEnd" => counts[1] += 1,
            "Prism" => counts[2] += 1,
            _ => {}
        }
    }
    let lower = wheel.to_ascii_lowercase();
    match counts.iter().enumerate().max_by_key(|(_, c)| **c) {
        Some((0, c)) if *c > 0 => WheelKind::Color,
        Some((1, c)) if *c > 0 => WheelKind::Gobo,
        Some((2, c)) if *c > 0 => WheelKind::Prism,
        _ if lower.contains("colo") => WheelKind::Color,
        _ if lower.contains("gobo") => WheelKind::Gobo,
        _ if lower.contains("prism") => WheelKind::Prism,
        _ => WheelKind::Other,
    }
}

/// Largest DMX value in the channel's own resolution: OFL values are given
/// in `dmxValueResolution`, else the finest the channel defines.
fn resolution_max(def: &Map<String, Value>) -> f64 {
    let v = Value::Object(def.clone());
    let bytes = match def.get("dmxValueResolution").and_then(Value::as_str) {
        Some("8bit") => 1,
        Some("16bit") => 2,
        Some("24bit") => 3,
        _ => 1 + aliases(&v).len().min(3),
    };
    256f64.powi(bytes as i32) - 1.0
}

/// Named ranges of a channel with more than one capability: wheel slot
/// names (with their colour), shutter effects, else the capability's
/// comment or type.
fn ranges_of(
    fixture: &Map<String, Value>,
    images: &HashMap<String, String>,
    key: &str,
    def: &Map<String, Value>,
) -> Vec<ChannelRange> {
    let v = Value::Object(def.clone());
    let caps = capabilities(&v);
    if caps.len() < 2 {
        return vec![];
    }
    let max = resolution_max(def);
    let mut out = Vec::new();
    for c in caps {
        let Some([lo, hi]) = c
            .get("dmxRange")
            .and_then(Value::as_array)
            .and_then(|r| Some([r.first()?.as_f64()?, r.get(1)?.as_f64()?]))
        else {
            continue;
        };
        let (name, color) = capability_name(fixture, key, c);
        out.push(ChannelRange {
            from: (lo / max).clamp(0.0, 1.0) as f32,
            to: (hi / max).clamp(0.0, 1.0) as f32,
            name,
            color,
            image: slot_resource(fixture, key, c)
                .and_then(|r| images.get(r))
                .cloned(),
        });
    }
    out.sort_by(|a, b| a.from.total_cmp(&b.from));
    out
}

fn capability_name(
    fixture: &Map<String, Value>,
    key: &str,
    c: &Map<String, Value>,
) -> (String, Option<String>) {
    let s = |k: &str| c.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
    let ty = s("type").unwrap_or("");
    let first_color = |v: Option<&Value>| {
        v.and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .map(String::from)
    };
    if ty == "WheelSlot" {
        let slots = wheel_slots(fixture, key, c);
        let slot_name = |n: f64| -> Option<(String, Option<String>)> {
            let slot = slots?.get((n as usize).checked_sub(1)?)?.as_object()?;
            let ty = slot.get("type").and_then(Value::as_str).unwrap_or("");
            let name = slot
                .get("name")
                .and_then(Value::as_str)
                .map(String::from)
                .unwrap_or_else(|| match ty {
                    "Open" => "Open".into(),
                    "Closed" => "Closed".into(),
                    _ => format!("{ty} {}", n as usize),
                });
            let color = match ty {
                "Open" => Some("#ffffff".to_string()),
                _ => first_color(slot.get("colors")),
            };
            Some((name, color))
        };
        let num = |k: &str| c.get(k).and_then(Value::as_f64);
        if let (Some(a), Some(b)) = (num("slotNumberStart"), num("slotNumberEnd")) {
            if a != b {
                if let (Some((a, _)), Some((b, _))) = (slot_name(a.floor()), slot_name(b.floor())) {
                    return (format!("{a} → {b}"), None);
                }
            }
        }
        if let Some(n) = num("slotNumber").or(num("slotNumberStart")) {
            if n.fract() == 0.0 {
                if let Some(found) = slot_name(n) {
                    return found;
                }
            } else if let (Some((a, _)), Some((b, _))) = (slot_name(n.floor()), slot_name(n.ceil()))
            {
                return (format!("{a} / {b}"), None);
            }
        }
    }
    if ty == "ShutterStrobe" {
        let effect = s("shutterEffect").unwrap_or("Strobe");
        let name = match s("comment") {
            Some(cm) if !cm.eq_ignore_ascii_case(effect) => format!("{effect} ({cm})"),
            _ => effect.to_string(),
        };
        return (name, None);
    }
    let color = first_color(c.get("colors")).or_else(|| s("color").and_then(color_hex));
    let name = s("comment")
        .or(s("effectName"))
        .map(String::from)
        .unwrap_or_else(|| split_camel(ty));
    (name, color)
}

/// Slots of the wheel a WheelSlot capability points at.
fn wheel_slots<'a>(
    fixture: &'a Map<String, Value>,
    key: &'a str,
    c: &'a Map<String, Value>,
) -> Option<&'a Vec<Value>> {
    let wheel = match c.get("wheel") {
        Some(Value::String(w)) => Some(w.as_str()),
        Some(Value::Array(a)) => a.first().and_then(Value::as_str),
        _ => None,
    }
    .unwrap_or(key);
    fixture
        .get("wheels")
        .and_then(|w| w.get(wheel)?.get("slots")?.as_array())
        .or_else(|| {
            // Without `wheel`, the wheel is named like the channel; the
            // only wheel is a good guess too.
            let wheels = fixture.get("wheels")?.as_object()?;
            (wheels.len() == 1)
                .then(|| wheels.values().next()?.get("slots")?.as_array())
                .flatten()
        })
}

/// Gobo resource of a capability that selects one whole wheel slot.
fn slot_resource<'a>(
    fixture: &'a Map<String, Value>,
    key: &'a str,
    c: &'a Map<String, Value>,
) -> Option<&'a str> {
    if c.get("type").and_then(Value::as_str) != Some("WheelSlot") {
        return None;
    }
    let n = c
        .get("slotNumber")
        .or(c.get("slotNumberStart"))
        .and_then(Value::as_f64)
        .filter(|n| n.fract() == 0.0)?;
    if let Some(end) = c.get("slotNumberEnd").and_then(Value::as_f64) {
        if end != n {
            return None;
        }
    }
    let slot = wheel_slots(fixture, key, c)?.get((n as usize).checked_sub(1)?)?;
    slot.get("resource")?.as_str()
}

/// OFL colour names on ColorIntensity capabilities → hex (only the few
/// that matter for naming ranges).
fn color_hex(name: &str) -> Option<String> {
    Some(
        match name {
            "Red" => "#ff0000",
            "Green" => "#00ff00",
            "Blue" => "#0000ff",
            "White" => "#ffffff",
            _ => return None,
        }
        .into(),
    )
}

/// "WheelSlotRotation" → "Wheel slot rotation".
fn split_camel(s: &str) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && ch.is_uppercase() {
            out.push(' ');
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Pan/Tilt span in degrees, centred on 0, from `angleStart`/`angleEnd`
/// (or `angle`) of the channel's capability.
fn physical_of(def: &Map<String, Value>, attribute: &Attribute) -> Option<[f32; 2]> {
    if !matches!(attribute, Attribute::Pan | Attribute::Tilt) {
        return None;
    }
    let v = Value::Object(def.clone());
    let caps = capabilities(&v);
    let cap = caps.iter().find(|c| {
        matches!(
            c.get("type").and_then(Value::as_str),
            Some("Pan") | Some("Tilt")
        )
    })?;
    let deg = |k: &str| -> Option<f64> {
        cap.get(k)?
            .as_str()?
            .trim()
            .strip_suffix("deg")?
            .trim()
            .parse()
            .ok()
    };
    let (a, b) = (deg("angleStart")?, deg("angleEnd")?);
    let half = ((b - a) / 2.0) as f32;
    (half != 0.0).then_some([-half, half])
}

/// Default value 0..=1.
fn default_of(def: &Map<String, Value>, attribute: &Attribute) -> f32 {
    let v = Value::Object(def.clone());
    let max = resolution_max(def);
    let raw = match def.get("defaultValue") {
        Some(Value::Number(n)) => n.as_f64().map(|n| n / max),
        Some(Value::String(s)) => s
            .trim()
            .strip_suffix('%')
            .and_then(|p| p.trim().parse::<f64>().ok())
            .map(|p| p / 100.0),
        _ => None,
    };
    if let Some(r) = raw {
        return r.clamp(0.0, 1.0) as f32;
    }
    match attribute {
        Attribute::Pan | Attribute::Tilt => 0.5,
        // A shutter channel rests open, so the fixture lights up with just
        // the dimmer.
        Attribute::Shutter => capabilities(&v)
            .iter()
            .find(|c| c.get("shutterEffect").and_then(Value::as_str) == Some("Open"))
            .and_then(|c| c.get("dmxRange")?.as_array()?.first()?.as_f64())
            .map(|lo| (lo / max).clamp(0.0, 1.0) as f32)
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(name: &str, man: &str) -> FixtureType {
        let path = format!("{}/tests/ofl/{name}.json", env!("CARGO_MANIFEST_DIR"));
        convert(&std::fs::read(path).unwrap(), man).unwrap()
    }

    #[test]
    fn gobo_slots_get_their_resource_pictures() {
        let json = std::fs::read(format!(
            "{}/tests/ofl/stairville_mh-x50.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let res = gobo_resources(&json);
        assert_eq!(res.len(), 7);
        assert!(res.contains(&"gobos/biohazard".to_string()));
        let images: HashMap<String, String> = res
            .iter()
            .map(|r| (r.clone(), format!("data:{r}")))
            .collect();
        let ft = convert_with_images(&json, "Stairville", &images).unwrap();
        let gobo = ft.modes[0]
            .channels
            .iter()
            .find(|c| c.attribute == Attribute::Gobo)
            .unwrap();
        let with: Vec<_> = gobo
            .ranges
            .iter()
            .filter_map(|r| Some((r.name.as_str(), r.image.as_deref()?)))
            .collect();
        assert!(with.len() >= 7, "{with:?}");
        assert!(with.iter().any(|(_, i)| *i == "data:gobos/biohazard"));
        // Open, shake and scroll ranges have none.
        assert!(gobo.ranges[0].image.is_none());
        // Without pictures the type is the same, minus images.
        let plain = convert(&json, "Stairville").unwrap();
        assert!(plain.modes[0]
            .channels
            .iter()
            .all(|c| c.ranges.iter().all(|r| r.image.is_none())));
        assert!(
            !valid_resource("gobos/../x") && !valid_resource("x/y") && !valid_resource("gobos/a b")
        );
    }

    fn attrs(m: &Mode) -> Vec<(String, u16, Option<u16>)> {
        m.channels
            .iter()
            .map(|c| (c.attribute.name().to_string(), c.offset, c.fine))
            .collect()
    }

    #[test]
    fn moving_head_with_wheels_and_fine_pan_tilt() {
        let ft = load("clay-paky_sharpy", "Clay Paky");
        assert_eq!(ft.id, "clay-paky/sharpy");
        let m = &ft.modes[0];
        assert_eq!(m.name, "Standard");
        assert_eq!(m.footprint, 16);
        let a = attrs(m);
        assert_eq!(a[0], ("ColorWheel".into(), 0, None));
        assert_eq!(a[1], ("Shutter".into(), 1, None));
        assert_eq!(a[2], ("Dimmer".into(), 2, None));
        assert_eq!(a[3], ("Gobo".into(), 3, None));
        let pan = m
            .channels
            .iter()
            .find(|c| c.attribute == Attribute::Pan)
            .unwrap();
        assert_eq!((pan.offset, pan.fine), (9, Some(10)));
        // defaultValue 128 with dmxValueResolution 8bit is the centre.
        assert!((pan.default - 0.502).abs() < 0.01);
        let tilt = m
            .channels
            .iter()
            .find(|c| c.attribute == Attribute::Tilt)
            .unwrap();
        assert_eq!((tilt.offset, tilt.fine), (11, Some(12)));
        assert!(!m.virtual_dimmer);
    }

    #[test]
    fn wheel_slots_strobe_ranges_and_degrees() {
        let ft = load("clay-paky_sharpy", "Clay Paky");
        let m = &ft.modes[0];
        let ch = |a: Attribute| m.channels.iter().find(|c| c.attribute == a).unwrap();
        let wheel = ch(Attribute::ColorWheel);
        assert_eq!(wheel.ranges.len(), 31);
        assert_eq!(wheel.ranges[0].name, "Open");
        assert_eq!(wheel.ranges[1].name, "Open → Red");
        assert_eq!(wheel.ranges[1].color, None);
        let red = &wheel.ranges[2];
        assert_eq!(red.name, "Red");
        assert_eq!(red.color.as_deref(), Some("#c41c1a"));
        assert_eq!(wheel.range_at(red.center()).unwrap().name, "Red");
        let shutter = ch(Attribute::Shutter);
        assert_eq!(shutter.range_at(0.0).unwrap().name, "Closed");
        assert!(shutter.ranges.iter().any(|r| r.name.starts_with("Strobe")));
        assert!(!ch(Attribute::Gobo).ranges.is_empty());
        let pan = ch(Attribute::Pan);
        assert_eq!(pan.physical, Some([-270.0, 270.0]));
        assert_eq!(pan.degrees(0.5), Some(0.0));
        assert_eq!(ch(Attribute::Tilt).physical, Some([-125.0, 125.0]));
        assert!(ch(Attribute::Dimmer).ranges.is_empty());
    }

    #[test]
    fn matrix_inserts_and_switching_channels() {
        let ft = load("eurolite_led-kls-801", "Eurolite");
        let m = &ft.modes[0];
        assert_eq!(m.footprint, 15);
        let names: Vec<_> = attrs(m).into_iter().map(|a| a.0).collect();
        assert_eq!(
            &names[..9],
            &[
                "Preset programs",
                "Dimmer",
                "Shutter",
                "ColorR",
                "ColorG",
                "ColorB",
                "ColorR",
                "ColorG",
                "ColorB"
            ],
            "{names:?}"
        );
        assert_eq!(m.channels.len(), 15);
        // The matrix pixels are cells; the main unit keeps the rest.
        let cells: Vec<u16> = m.channels.iter().map(|c| c.cell).collect();
        assert_eq!(&cells[..9], &[0, 0, 0, 1, 1, 1, 2, 2, 2], "{cells:?}");
        assert_eq!(m.cells(), 4);
        for c in 1..=4 {
            assert!(m.unit_has(c, &Attribute::ColorR), "cell {c}");
        }
        assert!(!m.unit_has(0, &Attribute::ColorR));
    }

    #[test]
    fn every_sample_converts_and_fits_its_footprint() {
        for (f, man) in [
            ("cameo_flat-pro-18", "Cameo"),
            ("cameo_hydrabeam-300-rgbw", "Cameo"),
            ("futurelight_pro-slim-par-7-hcl", "Futurelight"),
            ("martin_mac-aura", "Martin"),
            ("generic_desk-channel", "Generic"),
        ] {
            let ft = load(f, man);
            assert!(!ft.modes.is_empty(), "{f}");
            for m in &ft.modes {
                assert!(!m.channels.is_empty(), "{f} {}", m.name);
                for c in &m.channels {
                    assert!(c.offset < m.footprint, "{f} {} {:?}", m.name, c);
                    assert!(c.fine.is_none_or(|x| x < m.footprint));
                    assert!((0.0..=1.0).contains(&c.default));
                }
                let mut seen = std::collections::HashSet::new();
                for c in &m.channels {
                    assert!(
                        seen.insert(c.offset),
                        "{f} {}: offset {} twice",
                        m.name,
                        c.offset
                    );
                }
            }
        }
    }

    #[test]
    fn converted_type_works_in_a_show() {
        use pult_core::sample::sample_show;
        use pult_core::*;
        let ft = load("cameo_flat-pro-18", "Cameo");
        let mode = ft.modes[0].clone();
        let mut show = sample_show();
        show.fixture_types.push(ft.clone());
        show.fixtures.push(Fixture {
            id: 900.into(),
            name: "Flat".into(),
            fixture_type: ft.id.clone(),
            mode: mode.name.clone(),
            patch: Some(DmxAddress {
                universe: 1,
                address: 300,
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
        st.select(pult_core::fids([900]));
        st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
        let u = render(&show, &st, 0.0).universes[&1];
        let dim = mode
            .channels
            .iter()
            .find(|c| c.attribute == Attribute::Dimmer)
            .unwrap();
        assert_eq!(u[299 + dim.offset as usize], 255);
    }

    #[test]
    fn redirects_and_garbage() {
        assert_eq!(
            redirect(br#"{"name":"x","redirectTo":"a/b","reason":"SameAsDifferentBrand"}"#),
            Some("a/b".into())
        );
        assert!(convert(b"nope", "x").is_err());
        assert!(convert(br#"{"name":"x","modes":[]}"#, "x").is_err());
    }

    #[test]
    fn template_matching() {
        assert_eq!(match_template("Red $pixelKey", "Red 12"), Some("12".into()));
        assert_eq!(
            match_template("Red $pixelKey fine", "Red 3 fine"),
            Some("3".into())
        );
        assert_eq!(match_template("Red $pixelKey", "Green 1"), None);
    }
}
