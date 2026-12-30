//! Pult core: the show data model, runtime state, versioned show files and
//! the pure per-frame render. No I/O apart from show files, no clock, no
//! network; the daemon (`pultd`) drives all of it.

pub mod appearance;
pub mod attribute;
pub mod color;
pub mod cook;
pub mod dmx_curve;
pub mod edit;
pub mod fixture_id;
pub mod input;
pub mod into;
pub mod matricks;
pub mod model;
pub mod newshow;
pub mod phaser;
pub mod psr;
pub mod range;
pub mod recipe;
pub mod render;
pub mod sample;
pub mod shape;
pub mod showfile;
pub mod state;
pub mod steps;
pub mod surface;
pub mod tidy;
pub mod tracking;

pub use attribute::{Attribute, PresetKind};
pub use dmx_curve::{CurveShape, DmxCurve, DmxCurveId};
pub use fixture_id::{fid, fids, FixtureId};
pub use matricks::{Align, AlignTransition, Matricks};
pub use model::*;
pub use newshow::ShowPart;
pub use recipe::LineMatricks;
pub use render::{render, render_cached, FixtureValues, Frame, Universe};
pub use state::{EngineState, Playback, Programmer, SelectMode, SelectionSource, StateError};
