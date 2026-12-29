//! The body of a fixture for the 3D window: the geometry tree of a GDTF file
//! with its models (glTF binary or 3DS), or the shape GDTF names when a model
//! has no file (Base, Yoke, Head …). Three rigid parts come out, each one
//! list of triangles: what hangs still, what pans, what tilts. Everything is
//! given in the fixture's frame at rest.
//!
//! Handed out in the 3D window's axes: x to stage left, y up, z downstage,
//! metres. (GDTF has z up and y upstage; glTF files are y up already.)

use crate::GdtfError;
use roxmltree::Node;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};

type V3 = [f32; 3];
type Tri = [V3; 3];

/// A body with more triangles than this is made coarser: dozens of fixtures
/// must stay light to draw.
const MAX_TRIANGLES: usize = 12_000;
const MAX_FILE: u64 = 32 << 20;

/// Pan or tilt: turns about `axis` through `at`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Joint {
    pub at: V3,
    pub axis: V3,
}

/// One light opening.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Lens {
    /// 0 hangs still, 1 pans, 2 tilts.
    pub part: usize,
    pub at: V3,
    pub dir: V3,
    /// Its own x axis, along the long side of a tube.
    pub side: V3,
    pub radius: f32,
    /// Width, height, depth of its model when that has no file (a pixel, a tube).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<V3>,
    /// The cell whose channels light it, when the file says so (0 = the main unit).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell: Option<u16>,
    /// BeamType Glow: it shines itself but throws no beam (an LED ring).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub glow: bool,
    /// Which part is its own lit shape (a Glow with a model); its corners
    /// come after the three rigid parts and move with `part`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesh: Option<usize>,
    /// Cells whose dimmer and shutter also work on it (GDTF Relations, a
    /// ring's dimmer over its pixels).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub masters: Vec<u16>,
}

/// How the light moves within one flash of a strobe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Flash {
    /// On, then off.
    Strobe,
    /// Fades up and down.
    Pulse,
    /// Opens slowly, shuts at once.
    Open,
    /// Opens at once, shuts slowly.
    Close,
}

/// A part of a shutter channel that strobes; values 0..=1.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Strobe {
    pub from: f32,
    pub to: f32,
    pub flash: Flash,
    pub random: bool,
    /// Flashes a second at `from` and `to`, when the file tells.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hz: Option<[f32; 2]>,
}

/// The strobes of the shutter channel at `offset`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shutter {
    pub offset: u16,
    pub strobes: Vec<Strobe>,
}

#[derive(Debug, Clone)]
pub struct Body {
    pub pan: Option<Joint>,
    pub tilt: Option<Joint>,
    /// In the order of the cells.
    pub lenses: Vec<Lens>,
    pub shutters: Vec<Shutter>,
    /// Hangs still, pans, tilts; then the lit shapes of glowing lenses.
    parts: Vec<Vec<Tri>>,
    /// Some of it comes from a 3D file, not only from named shapes.
    pub from_files: bool,
}

impl Body {
    fn new(from_files: bool) -> Self {
        Body {
            pan: None,
            tilt: None,
            lenses: Vec::new(),
            shutters: Vec::new(),
            parts: vec![Vec::new(); 3],
            from_files,
        }
    }

    pub fn triangles(&self) -> usize {
        self.parts.iter().map(Vec::len).sum()
    }

    /// u32 length of a JSON header, the header (padded to 4 bytes), then per
    /// corner position and normal as f32, part after part. Little endian.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut head = serde_json::to_vec(&serde_json::json!({
            "pan": self.pan, "tilt": self.tilt, "lenses": self.lenses,
            "shutters": self.shutters,
            "corners": self.parts.iter().map(|p| p.len() * 3).collect::<Vec<_>>(),
        }))
        .expect("plain data");
        head.resize(head.len().next_multiple_of(4), b' ');
        let mut out = (head.len() as u32).to_le_bytes().to_vec();
        out.extend(head);
        for t in self.parts.iter().flatten() {
            let n = normal(t);
            for v in t.iter().flat_map(|p| p.iter().chain(&n)) {
                out.extend(v.to_le_bytes());
            }
        }
        out
    }
}

/// Reads the body of a mode (the first one when `mode` is unknown).
pub fn body(gdtf: &[u8], mode: &str) -> Result<Body, GdtfError> {
    let zerr = |e: zip::result::ZipError| GdtfError::Zip(e.to_string());
    let mut zip = zip::ZipArchive::new(Cursor::new(gdtf)).map_err(zerr)?;
    let mut xml = String::new();
    zip.by_name("description.xml")
        .map_err(zerr)?
        .read_to_string(&mut xml)
        .map_err(|e| GdtfError::Zip(e.to_string()))?;
    let doc = roxmltree::Document::parse(&xml).map_err(|e| GdtfError::Xml(e.to_string()))?;
    let tagged = |t: &'static str| doc.descendants().filter(move |n| n.has_tag_name(t));

    let geometries: HashMap<&str, Node> = tagged("Geometries")
        .flat_map(|g| g.children())
        .filter_map(|g| Some((g.attribute("Name")?, g)))
        .collect();
    let modes: Vec<Node> = tagged("DMXMode").collect();
    let mode = modes
        .iter()
        .find(|m| m.attribute("Name") == Some(mode))
        .or(modes.first())
        .copied();
    let root = mode
        .and_then(|m| geometries.get(m.attribute("Geometry")?))
        .copied()
        .or_else(|| {
            tagged("Geometries")
                .flat_map(|g| g.children())
                .find(Node::is_element)
        })
        .ok_or_else(|| GdtfError::Invalid("no geometry".into()))?;
    // The geometry whose channel is Pan / Tilt.
    let mover = |attr: &str| {
        mode?
            .descendants()
            .filter(|n| n.has_tag_name("DMXChannel"))
            .find(|c| {
                c.children().any(|l| {
                    l.has_tag_name("LogicalChannel") && l.attribute("Attribute") == Some(attr)
                })
            })?
            .attribute("Geometry")
    };

    let mut models = HashMap::new();
    let mut files = 0;
    for m in tagged("Model") {
        let Some(name) = m.attribute("Name") else {
            continue;
        };
        let dim = |a| num(m, a).max(0.0);
        let size = [dim("Length"), dim("Width"), dim("Height")];
        let file = m.attribute("File").filter(|f| !f.is_empty());
        let mesh = file.and_then(|f| read_model(&mut zip, f));
        files += usize::from(mesh.is_some());
        let shape = match mesh {
            Some(mesh) => Shape::File(fitted(mesh, size)),
            None => Shape::Named(m.attribute("PrimitiveType").unwrap_or(""), size),
        };
        models.insert(name, shape);
    }

    let mut w = Walk {
        geometries: &geometries,
        models: &models,
        pan: mover("Pan"),
        tilt: mover("Tilt"),
        body: Body::new(files > 0),
        lenses: Vec::new(),
        // With references the lenses are put in cell order instead.
        cells: mode
            .filter(|_| {
                !root
                    .descendants()
                    .any(|n| n.has_tag_name("GeometryReference"))
            })
            .map(|m| crate::geometry_cells(m, tagged("Geometries").next()))
            .unwrap_or_default(),
    };
    w.geometry(root, None, Frame::default(), 0, 0, 0);
    if let Some(m) = mode {
        w.body.shutters = shutters(m);
        let over = masters(m, &w.cells);
        for (_, l) in &mut w.lenses {
            l.masters = l
                .cell
                .and_then(|c| over.get(&c))
                .cloned()
                .unwrap_or_default();
        }
    }
    let Walk {
        mut body,
        mut lenses,
        ..
    } = w;
    lenses.sort_by_key(|(offset, _)| *offset);
    body.lenses = lenses.into_iter().map(|(_, l)| l).collect();
    let all = body.triangles();
    if all > MAX_TRIANGLES {
        for p in &mut body.parts {
            let most = p.len() * MAX_TRIANGLES / all;
            *p = coarser(std::mem::take(p), most);
        }
    }
    Ok(body)
}

/// What the mode's shutter channels do where they strobe: the channel
/// functions Shutter1Strobe, …StrobePulse, …StrobeRandom and so on.
fn shutters(mode: Node) -> Vec<Shutter> {
    let mut out = Vec::new();
    for ch in mode.descendants().filter(|n| n.has_tag_name("DMXChannel")) {
        let logical = ch.children().find(|n| n.has_tag_name("LogicalChannel"));
        let Some(logical) = logical.filter(|l| l.attribute("Attribute") == Some("Shutter1")) else {
            continue;
        };
        let Some(offsets) = crate::parse_offsets(ch.attribute("Offset").unwrap_or("")) else {
            continue;
        };
        let bytes = offsets.len();
        let step = 1.0 / (256f32.powi(bytes.clamp(1, 2) as i32) - 1.0);
        let from = |n: &Node| {
            n.attribute("DMXFrom")
                .and_then(|d| crate::parse_dmx_value(d, bytes))
                .unwrap_or(0.0)
        };
        let sorted = |n: Node<'_, '_>, tag: &str| -> Vec<(f32, roxmltree::NodeId)> {
            let mut v: Vec<_> = n
                .children()
                .filter(|c| c.has_tag_name(tag))
                .map(|c| (from(&c), c.id()))
                .collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v
        };
        let node = |id| logical.document().get_node(id).expect("from this file");
        let funcs = sorted(logical, "ChannelFunction");
        let mut strobes: Vec<Strobe> = Vec::new();
        for (i, (f_from, id)) in funcs.iter().enumerate() {
            let f = node(*id);
            let kind = f.attribute("Attribute").unwrap_or("");
            let Some(kind) = kind.strip_prefix("Shutter1Strobe") else {
                continue;
            };
            let flash = match kind {
                k if k.contains("PulseOpen") => Flash::Open,
                k if k.contains("PulseClose") => Flash::Close,
                k if k.contains("Pulse") => Flash::Pulse,
                _ => Flash::Strobe,
            };
            let f_to = funcs.get(i + 1).map_or(1.0, |(n, _)| n - step);
            let mut add = |from: f32, to: f32, hz| {
                strobes.push(Strobe {
                    from,
                    to: to.max(from),
                    flash,
                    random: kind.contains("Random"),
                    hz,
                })
            };
            add(*f_from, f_to, rate(f));
            // Sets with a speed of their own come later, so they win.
            let sets = sorted(f, "ChannelSet");
            for (k, (s_from, id)) in sets.iter().enumerate() {
                if let Some(hz) = rate(node(*id)) {
                    add(
                        *s_from,
                        sets.get(k + 1).map_or(f_to, |(n, _)| n - step),
                        Some(hz),
                    );
                }
            }
        }
        if !strobes.is_empty() {
            out.push(Shutter {
                offset: offsets[0],
                strobes,
            });
        }
    }
    out
}

/// Flashes a second. Many files leave the 0 to 1 a new function starts
/// with: that says nothing.
fn rate(n: Node) -> Option<[f32; 2]> {
    let v = |a| n.attribute(a)?.trim().parse::<f32>().ok();
    let hz = [v("PhysicalFrom")?, v("PhysicalTo")?];
    (hz[0].max(hz[1]) > 1.0 && hz[0].min(hz[1]) >= 0.0).then_some(hz)
}

/// Which cells work on which: the mode's Relations of type Multiply, whose
/// ends are channel names, "geometry_attribute" and maybe ".function".
fn masters(mode: Node, cells: &HashMap<String, u16>) -> HashMap<u16, Vec<u16>> {
    let cell = |link: Option<&str>| -> Option<u16> {
        let link = link?;
        let named = |g: &str| link.strip_prefix(g).is_some_and(|r| r.starts_with('_'));
        let geometry = cells.iter().filter(|(g, _)| named(g));
        geometry.max_by_key(|(g, _)| g.len()).map(|(_, c)| *c)
    };
    let mut out: HashMap<u16, Vec<u16>> = HashMap::new();
    let relations = mode.descendants().filter(|n| n.has_tag_name("Relation"));
    for r in relations.filter(|r| r.attribute("Type") == Some("Multiply")) {
        let (Some(m), Some(f)) = (cell(r.attribute("Master")), cell(r.attribute("Follower")))
        else {
            continue;
        };
        let over = out.entry(f).or_default();
        if m != f && !over.contains(&m) {
            over.push(m);
        }
    }
    out
}

enum Shape<'a> {
    File(Vec<Tri>),
    /// GDTF PrimitiveType and size (x, y, z).
    Named(&'a str, V3),
}

/// Where a geometry sits: x, y, z axis and origin, GDTF axes.
#[derive(Clone, Copy)]
struct Frame {
    axes: [V3; 3],
    at: V3,
}
impl Default for Frame {
    fn default() -> Self {
        Frame {
            axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            at: [0.0; 3],
        }
    }
}
impl Frame {
    /// GDTF Position: four rows in braces, the last column is the offset.
    fn parse(s: &str) -> Frame {
        let v: Vec<f32> = s
            .split(['{', '}', ','])
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        if v.len() < 12 || v.iter().any(|x| !x.is_finite()) {
            return Frame::default();
        }
        let col = |c: usize| [v[c], v[4 + c], v[8 + c]];
        Frame {
            axes: [col(0), col(1), col(2)],
            at: col(3),
        }
    }
    fn dir(&self, v: V3) -> V3 {
        std::array::from_fn(|i| (0..3).map(|k| self.axes[k][i] * v[k]).sum())
    }
    fn point(&self, v: V3) -> V3 {
        add(self.dir(v), self.at)
    }
    fn then(&self, o: &Frame) -> Frame {
        Frame {
            axes: o.axes.map(|a| self.dir(a)),
            at: self.point(o.at),
        }
    }
}

struct Walk<'a, 'x> {
    geometries: &'a HashMap<&'x str, Node<'x, 'x>>,
    models: &'a HashMap<&'x str, Shape<'x>>,
    pan: Option<&'x str>,
    tilt: Option<&'x str>,
    body: Body,
    /// With the DMX offset of its cell, to put them in cell order.
    lenses: Vec<(i64, Lens)>,
    /// Geometries that are a cell; empty when there are none or the file uses references.
    cells: HashMap<String, u16>,
}
impl<'x> Walk<'_, 'x> {
    /// `refer` = the reference this geometry stands in for: its place and model win.
    fn geometry(
        &mut self,
        g: Node<'x, 'x>,
        refer: Option<Node<'x, 'x>>,
        parent: Frame,
        part: usize,
        cell: i64,
        deep: u8,
    ) {
        if deep > 24 || !g.is_element() {
            return;
        }
        let here = refer.unwrap_or(g);
        let f = parent.then(&Frame::parse(here.attribute("Position").unwrap_or("")));
        if g.has_tag_name("GeometryReference") {
            let offset = g
                .children()
                .find(|b| b.has_tag_name("Break"))
                .map_or(0.0, |b| num(b, "DMXOffset")) as i64;
            if let Some(t) = g.attribute("Geometry").and_then(|n| self.geometries.get(n)) {
                self.geometry(*t, Some(g), parent, part, cell + offset, deep + 1);
            }
            return;
        }
        let mut part = part;
        let name = g.attribute("Name");
        if name.is_some() && name == self.pan && self.body.pan.is_none() {
            part = part.max(1);
            self.body.pan = Some(Joint {
                at: view(f.at),
                axis: view(f.axes[2]),
            });
        }
        if name.is_some() && name == self.tilt && self.body.tilt.is_none() {
            part = 2;
            self.body.tilt = Some(Joint {
                at: view(f.at),
                axis: view(f.axes[0]),
            });
        }
        let model = here
            .attribute("Model")
            .filter(|m| !m.is_empty())
            .or(g.attribute("Model"))
            .and_then(|m| self.models.get(m));
        let lens = g.has_tag_name("Beam") && g.attribute("BeamType") != Some("None");
        let glow = lens && g.attribute("BeamType") == Some("Glow");
        let (mut size, mut own) = (None, None);
        match model {
            // A Glow is seen by its own shape, so that lights up.
            Some(Shape::File(mesh)) if glow => {
                own = Some(self.body.parts.len());
                self.body.parts.push(Vec::new());
                self.put(self.body.parts.len() - 1, &f, mesh);
            }
            Some(Shape::File(mesh)) => self.put(part, &f, mesh),
            // The lit face stands in for a lens without a file.
            Some(Shape::Named(_, s)) if lens => {
                size = Some([s[0], s[2], s[1]]).filter(|s| s.iter().all(|v| *v > 0.0))
            }
            Some(Shape::Named(kind, s)) if s.iter().all(|v| *v > 0.0) => {
                self.put(part, &f, &named(kind, *s))
            }
            _ => {}
        }
        if lens {
            let l = Lens {
                part,
                at: view(f.at),
                dir: view(f.dir([0.0, 0.0, -1.0])),
                side: view(f.axes[0]),
                radius: Some(num(g, "BeamRadius"))
                    .filter(|r| *r > 0.0)
                    .unwrap_or(0.05),
                size,
                cell: (!self.cells.is_empty()).then(|| {
                    // Its own channels, or those of the geometry it sits in.
                    let mut around = g.ancestors().filter_map(|a| a.attribute("Name"));
                    around.find_map(|n| self.cells.get(n)).copied().unwrap_or(0)
                }),
                glow,
                mesh: own,
                masters: Vec::new(),
            };
            self.lenses.push((cell, l));
        }
        for c in g.children() {
            self.geometry(c, None, f, part, cell, deep + 1);
        }
    }
    fn put(&mut self, part: usize, f: &Frame, mesh: &[Tri]) {
        self.body.parts[part].extend(mesh.iter().map(|t| t.map(|p| view(f.point(p)))));
    }
}

fn num(n: Node, a: &str) -> f32 {
    n.attribute(a)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}
fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}
/// GDTF axes to the 3D window's.
fn view(p: V3) -> V3 {
    [p[0], p[2], -p[1]]
}
fn normal(t: &Tri) -> V3 {
    let d = |i: usize| -> V3 { std::array::from_fn(|k| t[i][k] - t[0][k]) };
    let (a, b) = (d(1), d(2));
    let n = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let l = n.iter().map(|v| v * v).sum::<f32>().sqrt();
    if l > 0.0 {
        n.map(|v| v / l)
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn bounds(mesh: &[Tri]) -> (V3, V3) {
    mesh.iter()
        .flatten()
        .fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| {
            (
                std::array::from_fn(|i| lo[i].min(p[i])),
                std::array::from_fn(|i| hi[i].max(p[i])),
            )
        })
}

/// A file's mesh in the size the Model element gives (files use any unit).
fn fitted(mut mesh: Vec<Tri>, size: V3) -> Vec<Tri> {
    let (lo, hi) = bounds(&mesh);
    if size.iter().all(|v| *v > 0.0) {
        let k: V3 = std::array::from_fn(|i| {
            let d = hi[i] - lo[i];
            if d > 1e-6 {
                size[i] / d
            } else {
                1.0
            }
        });
        for p in mesh.iter_mut().flatten() {
            *p = std::array::from_fn(|i| p[i] * k[i]);
        }
    }
    mesh
}

/// The shapes GDTF names, for models without a file. A base and a yoke hang
/// down from their origin, the rest is centred on it.
fn named(kind: &str, s: V3) -> Vec<Tri> {
    let mut out = Vec::new();
    let [x, y, z] = s;
    match kind.trim_end_matches("1_1") {
        "Base" => {
            // A plate on top, the housing a little smaller, with sloped sides.
            block(&mut out, [0.0, 0.0, -z * 0.09], [x, y, z * 0.18], 1.0);
            block(
                &mut out,
                [0.0, 0.0, -z * 0.59],
                [x * 0.86, y * 0.92, z * 0.82],
                1.12,
            );
        }
        "Yoke" => {
            let arm = (x * 0.14).min(0.06);
            block(&mut out, [0.0, 0.0, -arm / 2.0], [x, y, arm], 1.0);
            for side in [-1.0, 1.0] {
                block(
                    &mut out,
                    [side * (x - arm) / 2.0, 0.0, -(z + arm) / 2.0],
                    [arm, y, z - arm],
                    1.25,
                );
            }
        }
        // Rounded at the back, the front end wider with a rim around the lens.
        "Head" => turned(
            &mut out,
            s,
            &[
                (0.0, 0.5),
                (0.6, 0.5),
                (0.86, 0.4),
                (0.92, 0.15),
                (0.92, -0.3),
                (1.0, -0.36),
                (1.0, -0.5),
                (0.86, -0.5),
                (0.86, -0.46),
                (0.0, -0.46),
            ],
        ),
        "Cylinder" | "Conventional" | "Scanner" => turned(
            &mut out,
            s,
            &[(0.0, 0.5), (1.0, 0.5), (1.0, -0.5), (0.0, -0.5)],
        ),
        "Sphere" => {
            let ring: Vec<(f32, f32)> = (0..=10)
                .map(|i| {
                    let a = std::f32::consts::PI * i as f32 / 10.0;
                    (a.sin(), a.cos() / 2.0)
                })
                .collect();
            turned(&mut out, s, &ring);
        }
        _ => block(&mut out, [0.0; 3], s, 1.0),
    }
    out
}

/// A box; `top` = how much wider its upper side is than its lower.
fn block(out: &mut Vec<Tri>, at: V3, s: V3, top: f32) {
    let c = |i: usize| -> V3 {
        let up = i & 4 != 0;
        let k = if up { 0.5 } else { 0.5 / top };
        let sign = |b: usize| if i & b != 0 { k } else { -k };
        add(
            at,
            [
                s[0] * sign(1),
                s[1] * sign(2),
                if up { s[2] / 2.0 } else { -s[2] / 2.0 },
            ],
        )
    };
    for q in [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ] {
        let [a, b, d, e] = q.map(c);
        out.extend([[a, b, d], [a, d, e]]);
    }
}

/// A shape turned about z: (part of the radius, part of the height), top down.
fn turned(out: &mut Vec<Tri>, s: V3, line: &[(f32, f32)]) {
    const N: usize = 20;
    let p = |i: usize, (r, z): (f32, f32)| -> V3 {
        let a = std::f32::consts::TAU * (i % N) as f32 / N as f32;
        [a.cos() * r * s[0] / 2.0, a.sin() * r * s[1] / 2.0, z * s[2]]
    };
    for pair in line.windows(2) {
        for i in 0..N {
            let (a, b) = (p(i, pair[0]), p(i + 1, pair[0]));
            let (c, d) = (p(i, pair[1]), p(i + 1, pair[1]));
            if pair[1].0 > 0.0 {
                out.push([a, c, d]);
            }
            if pair[0].0 > 0.0 {
                out.push([a, d, b]);
            }
        }
    }
}

/// Fewer triangles: corners in the same small cube become one.
fn coarser(mesh: Vec<Tri>, most: usize) -> Vec<Tri> {
    let (lo, hi) = bounds(&mesh);
    let long = (0..3).map(|i| hi[i] - lo[i]).fold(1e-6, f32::max);
    let mut steps = 128.0;
    loop {
        let cube = long / steps;
        let key = |p: &V3| -> [i32; 3] { std::array::from_fn(|i| ((p[i] - lo[i]) / cube) as i32) };
        let mut sums: HashMap<[i32; 3], (V3, f32)> = HashMap::new();
        for p in mesh.iter().flatten() {
            let s = sums.entry(key(p)).or_insert(([0.0; 3], 0.0));
            *s = (add(s.0, *p), s.1 + 1.0);
        }
        let mut seen = HashSet::new();
        let out: Vec<Tri> = mesh
            .iter()
            .filter_map(|t| {
                let k = [key(&t[0]), key(&t[1]), key(&t[2])];
                let mut same = k;
                same.sort();
                if same[0] == same[1] || same[1] == same[2] || !seen.insert(same) {
                    return None;
                }
                Some(k.map(|k| {
                    let (s, n) = sums[&k];
                    s.map(|v| v / n)
                }))
            })
            .collect();
        if out.len() <= most || steps < 8.0 {
            return out;
        }
        steps *= 0.75;
    }
}

/// A model file as triangles in GDTF axes; the normal version first, then
/// the coarse and the fine one, glTF before 3DS.
fn read_model(zip: &mut zip::ZipArchive<Cursor<&[u8]>>, file: &str) -> Option<Vec<Tri>> {
    let stem = file
        .rsplit_once('.')
        .filter(|(_, e)| e.len() <= 4)
        .map_or(file, |(s, _)| s);
    let names: Vec<String> = zip
        .file_names()
        .filter_map(|n| n.ok().map(|n| n.to_string()))
        .collect();
    for (dir, ext) in [
        ("gltf", "glb"),
        ("gltf_low", "glb"),
        ("gltf_high", "glb"),
        ("3ds", "3ds"),
        ("3ds_low", "3ds"),
        ("3ds_high", "3ds"),
    ] {
        let want = format!("models/{dir}/{stem}.{ext}");
        let Some(name) = names.iter().find(|n| n.eq_ignore_ascii_case(&want)) else {
            continue;
        };
        let Ok(mut f) = zip.by_name(name) else {
            continue;
        };
        let mut bytes = Vec::new();
        if f.size() > MAX_FILE || f.by_ref().take(MAX_FILE).read_to_end(&mut bytes).is_err() {
            continue;
        }
        let mesh = if ext == "glb" {
            glb(&bytes)
        } else {
            studio(&bytes)
        };
        if let Some(m) =
            mesh.filter(|m| !m.is_empty() && m.iter().flatten().flatten().all(|v| v.is_finite()))
        {
            return Some(m);
        }
    }
    None
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        b.get(i..i.checked_add(4)?)?.try_into().ok()?,
    ))
}
fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        b.get(i..i.checked_add(2)?)?.try_into().ok()?,
    ))
}
fn f32_at(b: &[u8], i: usize) -> Option<f32> {
    u32_at(b, i).map(f32::from_bits)
}

/// Binary glTF: every triangle of the scene. `None` for what it can't read
/// (compressed meshes).
fn glb(b: &[u8]) -> Option<Vec<Tri>> {
    if b.get(..4)? != b"glTF" {
        return None;
    }
    let n = u32_at(b, 12)? as usize;
    let end = n.checked_add(20)?;
    let doc: Value = serde_json::from_slice(b.get(20..end)?).ok()?;
    let bin = b.get(end.checked_add(8)?..).unwrap_or(&[]);
    let nodes = doc["nodes"].as_array()?;
    let scene = &doc["scenes"][doc["scene"].as_u64().unwrap_or(0) as usize]["nodes"];
    let mut out = Vec::new();
    let mut todo: Vec<(usize, Frame, u8)> = match scene.as_array() {
        Some(s) => s
            .iter()
            .filter_map(|i| Some((i.as_u64()? as usize, Frame::default(), 0)))
            .collect(),
        None => (0..nodes.len()).map(|i| (i, Frame::default(), 0)).collect(),
    };
    while let Some((i, parent, deep)) = todo.pop() {
        let Some(node) = nodes.get(i).filter(|_| deep < 24) else {
            continue;
        };
        let f = parent.then(&node_frame(node));
        for c in node["children"].as_array().into_iter().flatten() {
            todo.push((c.as_u64()? as usize, f, deep + 1));
        }
        let Some(mesh) = node["mesh"].as_u64() else {
            continue;
        };
        for p in doc["meshes"][mesh as usize]["primitives"].as_array()? {
            if p["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let points = Accessor::new(&doc, bin, p["attributes"]["POSITION"].as_u64()?)?;
            // y up to z up.
            let point = |i: usize| -> Option<V3> {
                let v = f.point([
                    points.float(i, 0)?,
                    points.float(i, 1)?,
                    points.float(i, 2)?,
                ]);
                Some([v[0], -v[2], v[1]])
            };
            let index = match p["indices"].as_u64() {
                Some(a) => Some(Accessor::new(&doc, bin, a)?),
                None => None,
            };
            let count = index.as_ref().map_or(points.count, |a| a.count);
            for t in 0..count / 3 {
                let corner = |k: usize| match &index {
                    Some(a) => point(a.index(t * 3 + k)?),
                    None => point(t * 3 + k),
                };
                out.push([corner(0)?, corner(1)?, corner(2)?]);
            }
        }
    }
    Some(out)
}

struct Accessor<'a> {
    data: &'a [u8],
    stride: usize,
    kind: u64,
    count: usize,
}
impl<'a> Accessor<'a> {
    fn new(doc: &Value, bin: &'a [u8], i: u64) -> Option<Self> {
        let a = &doc["accessors"][i as usize];
        let v = &doc["bufferViews"][a["bufferView"].as_u64()? as usize];
        let n = |x: &Value| x.as_u64().unwrap_or(0) as usize;
        let kind = a["componentType"].as_u64()?;
        let wide = match kind {
            5121 => 1,
            5123 => 2,
            _ => 4,
        } * if a["type"] == "VEC3" { 3 } else { 1 };
        Some(Accessor {
            data: bin.get(n(&v["byteOffset"]).checked_add(n(&a["byteOffset"]))?..)?,
            stride: v["byteStride"].as_u64().map_or(wide, |s| s as usize),
            kind,
            count: n(&a["count"]),
        })
    }
    fn float(&self, i: usize, k: usize) -> Option<f32> {
        (self.kind == 5126).then(|| f32_at(self.data, i.checked_mul(self.stride)? + k * 4))?
    }
    fn index(&self, i: usize) -> Option<usize> {
        let at = i.checked_mul(self.stride)?;
        match self.kind {
            5121 => self.data.get(at).map(|v| *v as usize),
            5123 => u16_at(self.data, at).map(usize::from),
            _ => u32_at(self.data, at).map(|v| v as usize),
        }
    }
}

fn node_frame(n: &Value) -> Frame {
    let list = |k: &str| -> Vec<f32> {
        n[k].as_array()
            .map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect())
            .unwrap_or_default()
    };
    if let [a, b, c, _, d, e, f, _, g, h, i, _, x, y, z, _] = list("matrix")[..] {
        return Frame {
            axes: [[a, b, c], [d, e, f], [g, h, i]],
            at: [x, y, z],
        };
    }
    let mut out = Frame::default();
    if let [x, y, z, w] = list("rotation")[..] {
        out.axes = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y + z * w),
                2.0 * (x * z - y * w),
            ],
            [
                2.0 * (x * y - z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z + x * w),
            ],
            [
                2.0 * (x * z + y * w),
                2.0 * (y * z - x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
    }
    if let [x, y, z] = list("scale")[..] {
        for (a, k) in out.axes.iter_mut().zip([x, y, z]) {
            *a = a.map(|v| v * k);
        }
    }
    if let [x, y, z] = list("translation")[..] {
        out.at = [x, y, z];
    }
    out
}

/// 3D Studio (.3ds): the triangles of every object. z is up already.
fn studio(b: &[u8]) -> Option<Vec<Tri>> {
    let mut out = Vec::new();
    chunks(b, 0, &mut Vec::new(), &mut out)?;
    // Millimetres; the size in the Model element corrects the rest.
    Some(
        out.into_iter()
            .map(|t: Tri| t.map(|p| p.map(|v| v / 1000.0)))
            .collect(),
    )
}
fn chunks(b: &[u8], deep: u8, points: &mut Vec<V3>, out: &mut Vec<Tri>) -> Option<()> {
    let mut at = 0;
    while at + 6 <= b.len() && deep < 8 {
        let (id, len) = (u16_at(b, at)?, u32_at(b, at + 2)? as usize);
        let inside = b.get(at + 6..at.checked_add(len.max(6))?.min(b.len()))?;
        match id {
            0x4D4D | 0x3D3D | 0x4100 => chunks(inside, deep + 1, points, out)?,
            // An object: its name, then its mesh.
            0x4000 => {
                let name = inside.iter().position(|c| *c == 0)?;
                chunks(&inside[name + 1..], deep + 1, points, out)?;
            }
            0x4110 => {
                *points = (0..u16_at(inside, 0)? as usize)
                    .map(|i| {
                        let p = 2 + i * 12;
                        Some([
                            f32_at(inside, p)?,
                            f32_at(inside, p + 4)?,
                            f32_at(inside, p + 8)?,
                        ])
                    })
                    .collect::<Option<_>>()?
            }
            0x4120 => {
                for i in 0..u16_at(inside, 0)? as usize {
                    let c = |k: usize| {
                        points
                            .get(u16_at(inside, 2 + i * 8 + k * 2)? as usize)
                            .copied()
                    };
                    out.push([c(0)?, c(1)?, c(2)?]);
                }
            }
            _ => {}
        }
        at += len.max(6);
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn near(a: V3, b: V3) {
        assert!(
            (0..3).all(|i| (a[i] - b[i]).abs() < 1e-3),
            "{a:?} is not {b:?}"
        );
    }

    /// One triangle, y up, twice as large as the Model says.
    fn triangle_glb() -> Vec<u8> {
        let mut bin = Vec::new();
        for v in [0f32, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 4.0, 2.0] {
            bin.extend(v.to_le_bytes());
        }
        for i in [0u16, 1, 2, 0] {
            bin.extend(i.to_le_bytes());
        }
        let mut json = br#"{"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],"accessors":[{"bufferView":0,"componentType":5126,"type":"VEC3","count":3},{"bufferView":1,"componentType":5123,"type":"SCALAR","count":3}],"bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":6}]}"#.to_vec();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut out = b"glTF\x02\0\0\0\0\0\0\0".to_vec();
        out.extend((json.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(json);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(bin);
        out
    }

    fn triangle_3ds() -> Vec<u8> {
        fn chunk(id: u16, body: Vec<u8>) -> Vec<u8> {
            let mut o = id.to_le_bytes().to_vec();
            o.extend((body.len() as u32 + 6).to_le_bytes());
            o.extend(body);
            o
        }
        let mut points = 3u16.to_le_bytes().to_vec();
        for v in [0f32, 0.0, 0.0, 1000.0, 0.0, 0.0, 0.0, 1000.0, 1000.0] {
            points.extend(v.to_le_bytes());
        }
        let faces: Vec<u8> = [1u16, 0, 1, 2, 0]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let mesh = chunk(
            0x4100,
            [chunk(0x4110, points), chunk(0x4120, faces)].concat(),
        );
        let object = chunk(0x4000, [b"part\0".to_vec(), mesh].concat());
        chunk(0x4D4D, chunk(0x3D3D, object))
    }

    fn file(models: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let xml = r#"<GDTF><FixtureType Name="x" Manufacturer="y">
          <Models><Model Name="Base" PrimitiveType="Base" Length="0.4" Width="0.3" Height="0.1"/>
            <Model Name="Head" File="head" Length="1" Width="1" Height="2"/></Models>
          <Geometries><Geometry Name="Base" Model="Base" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}">
            <Axis Name="Yoke" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.1}{0,0,0,1}">
              <Axis Name="Head" Model="Head" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.2}{0,0,0,1}">
                <GeometryReference Name="B" Geometry="Cell" Position="{1,0,0,0.1}{0,1,0,0}{0,0,1,-0.1}{0,0,0,1}"><Break DMXBreak="1" DMXOffset="5"/></GeometryReference>
                <GeometryReference Name="A" Geometry="Cell" Position="{1,0,0,-0.1}{0,1,0,0}{0,0,1,-0.1}{0,0,0,1}"><Break DMXBreak="1" DMXOffset="1"/></GeometryReference>
              </Axis></Axis></Geometry><Beam Name="Cell" BeamRadius="0.03"/></Geometries>
          <DMXModes><DMXMode Name="m" Geometry="Base"><DMXChannels>
            <DMXChannel Geometry="Yoke"><LogicalChannel Attribute="Pan"/></DMXChannel>
            <DMXChannel Geometry="Head"><LogicalChannel Attribute="Tilt"/></DMXChannel></DMXChannels></DMXMode></DMXModes>
          </FixtureType></GDTF>"#;
        zipped(xml, models)
    }

    fn zipped(xml: &str, models: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("description.xml", o).unwrap();
        z.write_all(xml.as_bytes()).unwrap();
        for (n, b) in models {
            z.start_file(*n, o).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn parts_turn_where_the_file_says() {
        let b = body(&file(&[("models/gltf/head.glb", triangle_glb())]), "m").unwrap();
        assert!(b.from_files);
        near(b.pan.unwrap().at, [0.0, -0.1, 0.0]);
        near(b.pan.unwrap().axis, [0.0, 1.0, 0.0]);
        near(b.tilt.unwrap().at, [0.0, -0.3, 0.0]);
        near(b.tilt.unwrap().axis, [1.0, 0.0, 0.0]);
        // The base hangs down from the clamp.
        let (lo, hi) = bounds(&b.parts[0]);
        near([lo[1], hi[1], 0.0], [-0.1, 0.0, 0.0]);
        // Scaled to the Model's size, y up kept, at the tilt axis.
        assert_eq!(b.parts[2].len(), 1);
        near(b.parts[2][0][2], [0.0, -0.3 + 2.0, 1.0]);
        // Cells in DMX order, not in file order.
        assert_eq!(b.lenses.len(), 2);
        near(b.lenses[0].at, [-0.1, -0.4, 0.0]);
        near(b.lenses[0].dir, [0.0, -1.0, 0.0]);
        assert_eq!(b.lenses[0].part, 2);
    }

    /// Two lights in one head, each with its own channels: four LEDs and a ring.
    const RING: &str = r#"<GDTF><FixtureType Name="x" Manufacturer="y">
      <Models><Model Name="Ring" File="ring" Length="0.2" Width="0.2" Height="0.01"/></Models>
      <Geometries><Geometry Name="Base"><Axis Name="Head">
        <Beam Name="Ring" Model="Ring" BeamType="Glow" BeamAngle="120"/>
        <Geometry Name="Main"><Beam Name="1" BeamAngle="30"/><Beam Name="2"/><Beam Name="3"/><Beam Name="4"/></Geometry>
      </Axis></Geometry></Geometries>
      <DMXModes><DMXMode Name="m" Geometry="Base"><DMXChannels>
        <DMXChannel Offset="1" Geometry="Head"><LogicalChannel Attribute="Tilt"/></DMXChannel>
        <DMXChannel Offset="2" Geometry="Main"><LogicalChannel Attribute="Dimmer"/></DMXChannel>
        <DMXChannel Offset="3" Geometry="Ring"><LogicalChannel Attribute="Dimmer"/></DMXChannel>
      </DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>"#;

    #[test]
    fn lenses_know_their_cell_and_a_glow_has_its_own_shape() {
        let models = [("models/gltf/ring.glb", triangle_glb())];
        let b = body(&zipped(RING, &models), "m").unwrap();
        let told: Vec<_> = b.lenses.iter().map(|l| (l.cell, l.glow)).collect();
        assert_eq!(told.iter().filter(|l| **l == (Some(1), false)).count(), 4);
        let ring = b.lenses.iter().find(|l| l.glow).unwrap();
        // It tilts with the head, but is not part of the grey housing.
        assert_eq!((ring.cell, ring.part, ring.mesh), (Some(2), 2, Some(3)));
        assert_eq!((b.parts[2].len(), b.parts[3].len()), (0, 1));
        // The type's look is that of the light with a beam, in cells 1 and 2.
        let ft = crate::parse_description(RING).unwrap();
        assert_eq!(ft.look.unwrap().beam, 30.0);
        let cells: Vec<_> = ft.modes[0].channels.iter().map(|c| c.cell).collect();
        assert_eq!(cells, [0, 1, 2]);
    }

    #[test]
    fn reads_3ds() {
        let b = body(&file(&[("models/3ds/head.3ds", triangle_3ds())]), "m").unwrap();
        near(b.parts[2][0][2], [0.0, -0.3 + 2.0, -1.0]);
    }

    #[test]
    fn a_broken_model_file_is_left_out() {
        let mut bad = triangle_glb();
        bad.truncate(bad.len() - 20);
        for m in [bad, b"glTF".to_vec(), vec![0; 40]] {
            let b = body(&file(&[("models/gltf/head.glb", m)]), "?").unwrap();
            assert!(!b.from_files);
            assert!(b.triangles() > 0);
        }
    }

    #[test]
    fn heavy_models_get_coarser() {
        let mut mesh = Vec::new();
        for i in 0..200 {
            for j in 0..200 {
                let p = |a: usize, b: usize| [a as f32 / 200.0, b as f32 / 200.0, 0.0];
                mesh.push([p(i, j), p(i + 1, j), p(i, j + 1)]);
                mesh.push([p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)]);
            }
        }
        let out = coarser(mesh, 5000);
        assert!(out.len() <= 5000 && out.len() > 1000, "{}", out.len());
        let (lo, hi) = bounds(&out);
        assert!(hi[0] - lo[0] > 0.95);
    }

    #[test]
    fn bytes_hold_every_corner() {
        let b = body(&file(&[]), "m").unwrap();
        let bytes = b.to_bytes();
        let n = u32_at(&bytes, 0).unwrap() as usize;
        assert_eq!(bytes.len(), 4 + n + b.triangles() * 3 * 24);
        let head: Value = serde_json::from_slice(&bytes[4..4 + n]).unwrap();
        assert_eq!(head["corners"][2], b.parts[2].len() * 3);
    }

    #[test]
    fn shutter_functions_tell_the_strobes() {
        let xml = r#"<GDTF><FixtureType><DMXModes><DMXMode Name="a"><DMXChannels>
          <DMXChannel Offset="2"><LogicalChannel Attribute="Shutter1">
            <ChannelFunction Attribute="Shutter1" DMXFrom="0/1" PhysicalFrom="0" PhysicalTo="1"/>
            <ChannelFunction Attribute="Shutter1Strobe" DMXFrom="51/1" PhysicalFrom="1" PhysicalTo="20">
              <ChannelSet Name="Min" DMXFrom="51/1"/></ChannelFunction>
            <ChannelFunction Attribute="Shutter1StrobePulseOpen" DMXFrom="102/1" PhysicalFrom="0" PhysicalTo="1"/>
            <ChannelFunction Attribute="Shutter1StrobeRandom" DMXFrom="153/1" PhysicalFrom="1" PhysicalTo="25">
              <ChannelSet Name="Med" DMXFrom="204/1" PhysicalFrom="12" PhysicalTo="12"/></ChannelFunction>
          </LogicalChannel></DMXChannel>
          <DMXChannel Offset="3"><LogicalChannel Attribute="Dimmer"/></DMXChannel>
        </DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>"#;
        let doc = roxmltree::Document::parse(xml).unwrap();
        let mode = doc
            .descendants()
            .find(|n| n.has_tag_name("DMXMode"))
            .unwrap();
        let all = shutters(mode);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].offset, 1);
        let got: Vec<_> = all[0]
            .strobes
            .iter()
            .map(|s| {
                let at = |v: f32| (v * 255.0).round() as u8;
                (at(s.from), at(s.to), s.flash, s.random, s.hz)
            })
            .collect();
        assert_eq!(
            got,
            [
                (51, 101, Flash::Strobe, false, Some([1.0, 20.0])),
                // 0 to 1 is what a new function starts with, not a speed.
                (102, 152, Flash::Open, false, None),
                (153, 255, Flash::Strobe, true, Some([1.0, 25.0])),
                (204, 255, Flash::Strobe, true, Some([12.0, 12.0])),
            ]
        );
    }
}
