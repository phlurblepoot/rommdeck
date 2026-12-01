//! The font families bundled with the app (`themes/fonts.json`): which
//! weights exist, and how wide display families shrink in tight spots. A
//! theme naming a family that is not bundled gets the platform's font, so
//! a look can be added as data before its fonts are bundled.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// A bundled family.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontInfo {
    pub files: Vec<FontFile>,
    /// The weight axis of a variable font, as [min, max].
    pub axis: Option<[u16; 2]>,
    /// Display text in tight spots is scaled by this.
    pub tight_scale: f64,
}

/// One font file, an asset path in the app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontFile {
    pub asset: String,
    /// A static file's weight; none for a variable font.
    pub weight: Option<u16>,
}

impl FontInfo {
    /// The weights this family can draw, out of `wanted` (a theme's list):
    /// those within a variable font's axis, or the static files' own.
    pub fn available(&self, wanted: &[u16]) -> Vec<u16> {
        match self.axis {
            Some([lo, hi]) => wanted.iter().map(|w| (*w).clamp(lo, hi)).collect(),
            None => self.files.iter().filter_map(|f| f.weight).collect(),
        }
    }

    pub fn variable(&self) -> bool {
        self.axis.is_some()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FontsFile {
    #[allow(dead_code)]
    notes: String,
    families: BTreeMap<String, FontInfo>,
}

const FONTS_JSON: &str = include_str!("../themes/fonts.json");

fn families() -> &'static BTreeMap<String, FontInfo> {
    static FAMILIES: OnceLock<BTreeMap<String, FontInfo>> = OnceLock::new();
    FAMILIES.get_or_init(|| {
        serde_json::from_str::<FontsFile>(FONTS_JSON)
            .expect("themes/fonts.json is valid")
            .families
    })
}

/// The bundled family called `family`, if any.
pub fn bundled(family: &str) -> Option<&'static FontInfo> {
    families().get(family)
}

/// Every bundled family's name.
pub fn bundled_families() -> Vec<&'static str> {
    families().keys().map(String::as_str).collect()
}

/// The weight in `available` closest to `want`; ties go to the heavier.
/// `want` when nothing is available.
pub fn nearest_weight(available: &[u16], want: u16) -> u16 {
    available
        .iter()
        .copied()
        .min_by_key(|&w| ((i32::from(w) - i32::from(want)).abs(), std::cmp::Reverse(w)))
        .unwrap_or(want)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_weights() {
        // (available, wanted, used)
        let table: [(&[u16], u16, u16); 7] = [
            (&[400, 700], 400, 400),
            (&[400, 700], 600, 700),
            (&[400, 700], 500, 400),
            (&[400, 600, 700], 550, 600),
            (&[500, 600], 400, 500),
            (&[400, 600], 500, 600),
            (&[], 600, 600),
        ];
        for (available, want, used) in table {
            assert_eq!(
                nearest_weight(available, want),
                used,
                "{available:?} {want}"
            );
        }
    }

    #[test]
    fn the_built_in_themes_fonts_are_bundled() {
        let mut used = std::collections::BTreeSet::new();
        for info in crate::builtin::themes() {
            let ty = &crate::builtin::theme(&info.id).unwrap().look.typography;
            for spec in [&ty.display, &ty.body, &ty.mono].into_iter().flatten() {
                let family = spec.family.as_str();
                let font = bundled(family);
                assert!(font.is_some(), "{}: {family} is not bundled", info.id);
                // Every weight the look asks for is one the files draw.
                let font = font.unwrap();
                for w in &spec.weights {
                    assert!(
                        font.available(&[*w]).contains(w),
                        "{}: {family} has no weight {w}",
                        info.id
                    );
                }
                used.insert(family);
            }
        }
        // Nothing is bundled that no look uses.
        assert_eq!(used.into_iter().collect::<Vec<_>>(), bundled_families());
        // (family, tight_scale): the very wide display families shrink.
        for (family, tight) in [("Unbounded", 0.84), ("Bungee", 0.88), ("Orbitron", 0.94)] {
            assert_eq!(bundled(family).unwrap().tight_scale, tight, "{family}");
        }
        assert!(bundled("Comic Sans").is_none());
        let atkinson = bundled("Atkinson Hyperlegible").unwrap();
        assert!(!atkinson.variable());
        assert_eq!(atkinson.available(&[400, 600, 700]), [400, 700]);
        let sora = bundled("Sora").unwrap();
        assert!(sora.variable());
        assert_eq!(sora.available(&[400, 900]), [400, 800]);
    }

    #[test]
    fn every_bundled_file_is_in_the_app_with_its_licence() {
        let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app");
        let pubspec = std::fs::read_to_string(app.join("pubspec.yaml")).unwrap();
        for family in bundled_families() {
            let info = bundled(family).unwrap();
            for file in &info.files {
                assert!(
                    app.join(&file.asset).is_file(),
                    "{family}: {} is missing",
                    file.asset
                );
                let folder = std::path::Path::new(&file.asset).parent().unwrap();
                assert!(
                    pubspec.contains(&format!("- {}/", folder.display())),
                    "{family}: {} is not an asset folder in pubspec.yaml",
                    folder.display()
                );
                let licence = std::path::Path::new(&file.asset).with_file_name("OFL.txt");
                assert!(
                    app.join(&licence).is_file(),
                    "{family}: no OFL.txt next to {}",
                    file.asset
                );
            }
        }
    }
}
