//! MA3 Appearances: a pool of looks (background colour, image, image colour)
//! that pool objects, cues and pages can take. The engine only stores them;
//! the UI draws them. `Assign Appearance 3 At Group 1` sets one, `Delete
//! Appearance 3` takes it off everything that used it.

use crate::model::Show;
use serde::{Deserialize, Serialize};

pub type AppearanceId = u32;

/// One Appearances pool object (MA3 Appearance editor).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Appearance {
    pub id: AppearanceId,
    #[serde(default)]
    pub name: String,
    /// Background colour "#rrggbbaa" (MA3 BackR/G/B/Alpha). None = transparent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Image: "symbol:<key>" (Pult's built-in symbols). None = no image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Image tint "#rrggbbaa" (MA3 ImageR/G/B/Alpha). None = white.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_color: Option<String>,
    #[serde(default, skip_serializing_if = "ImageMode::is_default")]
    pub image_mode: ImageMode,
    /// Degrees: 0, 90, 180 or 270 (MA3 ImageRotation).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation: u16,
    #[serde(default, skip_serializing_if = "Mirror::is_none")]
    pub mirror: Mirror,
}

fn is_zero(v: &u16) -> bool {
    *v == 0
}

/// MA3 ImageMode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageMode {
    /// Fills the area, ignoring the aspect ratio.
    Stretch,
    /// Fits inside without cropping (MA3 "Bar").
    #[default]
    Bar,
    /// Fills the area and crops what is left over.
    Crop,
    /// Repeats the image.
    Tile,
    /// Original size, centred.
    Center,
}

impl ImageMode {
    fn is_default(&self) -> bool {
        *self == ImageMode::Bar
    }
}

/// MA3 ImageMirror.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mirror {
    #[default]
    None,
    Horizontal,
    Vertical,
    Both,
}

impl Mirror {
    fn is_none(&self) -> bool {
        *self == Mirror::None
    }
}

/// What an appearance can be assigned to in the engine's show model.
/// Macros, views and layouts live in the UI's part of the show and carry
/// their appearance there.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AppearanceTarget {
    Group { id: u32 },
    Preset { id: u32 },
    Sequence { id: u32 },
    Cue { sequence: u32, number: f64 },
    Matricks { id: u32 },
    Page { page: u16 },
}

/// Is `color` "#rrggbb" or "#rrggbbaa"?
pub fn valid_color(c: &str) -> bool {
    let h = c.strip_prefix('#').unwrap_or("");
    (h.len() == 6 || h.len() == 8) && h.chars().all(|c| c.is_ascii_hexdigit())
}

impl Show {
    pub fn appearance(&self, id: AppearanceId) -> Option<&Appearance> {
        self.appearances.iter().find(|a| a.id == id)
    }

    /// The appearance slot of a target, if the target exists. A page that
    /// has no entry yet gets one.
    pub(crate) fn appearance_slot(
        &mut self,
        t: &AppearanceTarget,
    ) -> Option<&mut Option<AppearanceId>> {
        match *t {
            AppearanceTarget::Group { id } => self
                .groups
                .iter_mut()
                .find(|x| x.id == id)
                .map(|x| &mut x.appearance),
            AppearanceTarget::Preset { id } => self
                .presets
                .iter_mut()
                .find(|x| x.id == id)
                .map(|x| &mut x.appearance),
            AppearanceTarget::Sequence { id } => self
                .sequences
                .iter_mut()
                .find(|x| x.id == id)
                .map(|x| &mut x.appearance),
            AppearanceTarget::Cue { sequence, number } => self
                .sequences
                .iter_mut()
                .find(|x| x.id == sequence)?
                .cues
                .iter_mut()
                .find(|c| (c.number - number).abs() < 0.0005)
                .map(|c| &mut c.appearance),
            AppearanceTarget::Matricks { id } => self
                .matricks
                .iter_mut()
                .find(|x| x.id == id)
                .map(|x| &mut x.appearance),
            AppearanceTarget::Page { page } => {
                if !self.pages.iter().any(|p| p.number == page) {
                    let has_execs = self.executors.iter().any(|e| e.page == page);
                    if !has_execs && !(1..=crate::model::MAX_PAGE).contains(&page) {
                        return None;
                    }
                    self.pages.push(crate::model::Page {
                        number: page,
                        name: String::new(),
                        appearance: None,
                    });
                    self.pages.sort_by_key(|p| p.number);
                }
                self.pages
                    .iter_mut()
                    .find(|p| p.number == page)
                    .map(|p| &mut p.appearance)
            }
        }
    }

    /// Every appearance reference in the engine's model.
    pub(crate) fn for_appearance_refs(&mut self, mut f: impl FnMut(&mut Option<AppearanceId>)) {
        self.groups.iter_mut().for_each(|x| f(&mut x.appearance));
        self.presets.iter_mut().for_each(|x| f(&mut x.appearance));
        for s in &mut self.sequences {
            f(&mut s.appearance);
            s.cues.iter_mut().for_each(|c| f(&mut c.appearance));
        }
        self.matricks.iter_mut().for_each(|x| f(&mut x.appearance));
        self.pages.iter_mut().for_each(|x| f(&mut x.appearance));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{apply_all, Edit};
    use crate::sample::sample_show;

    fn look(id: u32) -> Appearance {
        Appearance {
            id,
            name: "Warm".into(),
            color: Some("#a0400080".into()),
            image: Some("symbol:bulb".into()),
            image_color: None,
            image_mode: ImageMode::Bar,
            rotation: 0,
            mirror: Mirror::None,
        }
    }

    #[test]
    fn assign_and_delete() {
        let mut s = sample_show();
        let g = s.groups[0].id;
        apply_all(
            &mut s,
            vec![Edit::PutAppearance {
                appearance: look(3),
            }],
        )
        .unwrap();
        apply_all(
            &mut s,
            vec![Edit::SetAppearance {
                targets: vec![
                    AppearanceTarget::Group { id: g },
                    AppearanceTarget::Page { page: 7 },
                ],
                appearance: Some(3),
            }],
        )
        .unwrap();
        assert_eq!(s.group(g).unwrap().appearance, Some(3));
        assert_eq!(
            s.pages.iter().find(|p| p.number == 7).unwrap().appearance,
            Some(3)
        );
        apply_all(&mut s, vec![Edit::DeleteAppearances { ids: vec![3] }]).unwrap();
        assert!(s.appearance(3).is_none());
        assert_eq!(s.group(g).unwrap().appearance, None);
    }

    #[test]
    fn unknown_appearance_is_refused() {
        let mut s = sample_show();
        let g = s.groups[0].id;
        let r = apply_all(
            &mut s,
            vec![Edit::SetAppearance {
                targets: vec![AppearanceTarget::Group { id: g }],
                appearance: Some(9),
            }],
        );
        assert!(r.is_err());
    }

    #[test]
    fn bad_colour_is_refused() {
        let mut s = sample_show();
        let mut a = look(1);
        a.color = Some("red".into());
        assert!(apply_all(&mut s, vec![Edit::PutAppearance { appearance: a }]).is_err());
    }

    #[test]
    fn old_show_files_load() {
        let s: Appearance = serde_json::from_str(r#"{"id":2}"#).unwrap();
        assert_eq!(s.image_mode, ImageMode::Bar);
    }
}
