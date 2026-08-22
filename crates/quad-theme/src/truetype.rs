//! A face read from a TrueType file.

use crate::metrics::{Embeddable, Metrics, ShapedRun};
use quad_geom::Points;
use std::sync::Arc;

/// A face backed by a font file, measured with its real advances.
#[derive(Clone)]
pub struct TrueTypeFace {
    data: Arc<Vec<u8>>,
    identity: String,
    units_per_em: u16,
    ascender: i16,
    descender: i16,
    line_gap: i16,
}

/// Why a face could not be loaded.
#[derive(Debug)]
pub enum FaceError {
    Unreadable { path: String, cause: String },
    NotATrueTypeFace { path: String },
}

impl std::fmt::Display for FaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FaceError::Unreadable { path, cause } => {
                write!(f, "the font file {path} could not be read: {cause}")
            }
            FaceError::NotATrueTypeFace { path } => write!(f, "{path} is not a TrueType font file"),
        }
    }
}

impl std::fmt::Debug for TrueTypeFace {
    /// Prints the identity rather than the font's bytes.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TrueTypeFace({})", self.identity)
    }
}

impl TrueTypeFace {
    pub fn from_path(path: &str) -> Result<Self, FaceError> {
        let data = std::fs::read(path)
            .map_err(|e| FaceError::Unreadable { path: path.to_string(), cause: e.to_string() })?;
        Self::from_bytes(data, path)
    }

    pub fn from_bytes(data: Vec<u8>, name: &str) -> Result<Self, FaceError> {
        let checksum = fnv1a(&data);
        let face = ttf_parser::Face::parse(&data, 0)
            .map_err(|_| FaceError::NotATrueTypeFace { path: name.to_string() })?;
        let (units_per_em, ascender, descender, line_gap) =
            (face.units_per_em(), face.ascender(), face.descender(), face.line_gap());
        Ok(Self {
            identity: format!("{name}#{checksum:016x}"),
            data: Arc::new(data),
            units_per_em,
            ascender,
            descender,
            line_gap,
        })
    }

    fn scale(&self, font_units: i32, size: Points) -> Points {
        Points(font_units * size.get() / self.units_per_em as i32)
    }
}

impl Metrics for TrueTypeFace {
    fn identity(&self) -> String {
        self.identity.clone()
    }

    fn shape(&self, text: &str, size: Points) -> ShapedRun {
        let face = ttf_parser::Face::parse(&self.data, 0).expect("checked when the face loaded");
        let mut offsets = Vec::with_capacity(text.len());
        let mut glyphs = Vec::with_capacity(text.len());
        let mut running = 0i32;
        for c in text.chars() {
            offsets.push(self.scale(running, size));
            let glyph = face.glyph_index(c);
            glyphs.push(glyph.map_or(0, |g| g.0));
            running += glyph
                .and_then(|g| face.glyph_hor_advance(g))
                .unwrap_or(self.units_per_em / 2) as i32;
        }
        ShapedRun { text: text.to_string(), offsets, glyphs, width: self.scale(running, size) }
    }

    fn embeddable(&self) -> Option<Embeddable<'_>> {
        let face = ttf_parser::Face::parse(&self.data, 0).expect("checked when the face loaded");
        let box2 = face.global_bounding_box();
        Some(Embeddable {
            bytes: &self.data,
            units_per_em: self.units_per_em,
            ascender: self.ascender,
            descender: self.descender,
            bounding_box: (box2.x_min, box2.y_min, box2.x_max, box2.y_max),
        })
    }

    fn line_height(&self, size: Points) -> Points {
        let height = self.ascender as i32 - self.descender as i32 + self.line_gap as i32;
        self.scale(height, size)
    }

    fn ascender(&self, size: Points) -> Points {
        self.scale(self.ascender as i32, size)
    }
}

/// A 64-bit FNV-1a hash, identifying a face by its bytes rather than by its filename.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEJAVU: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";

    fn face() -> Option<TrueTypeFace> {
        TrueTypeFace::from_path(DEJAVU).ok()
    }

    #[test]
    fn a_missing_font_says_which_file_and_why() {
        let error = TrueTypeFace::from_path("/no/such/face.ttf").expect_err("fails");
        let message = error.to_string();
        assert!(message.contains("/no/such/face.ttf"), "{message}");
        assert!(message.contains("could not be read"), "{message}");
    }

    #[test]
    fn a_file_that_is_not_a_face_is_refused_rather_than_misread() {
        let error = TrueTypeFace::from_bytes(b"not a font".to_vec(), "junk").expect_err("fails");
        assert!(matches!(error, FaceError::NotATrueTypeFace { .. }));
    }

    #[test]
    fn wider_text_measures_wider() {
        let Some(face) = face() else { return };
        let size = Points::from_pt(9);
        assert!(face.shape("mmmm", size).width > face.shape("iiii", size).width);
    }

    #[test]
    fn offsets_are_cumulative_and_end_before_the_width() {
        let Some(face) = face() else { return };
        let run = face.shape("Charge card", Points::from_pt(9));
        assert_eq!(run.offsets.len(), run.text.chars().count());
        assert!(run.offsets.windows(2).all(|w| w[1] > w[0]));
        assert!(*run.offsets.last().expect("a glyph") < run.width);
    }

    #[test]
    fn the_identity_follows_the_bytes_rather_than_the_filename() {
        let Some(face) = face() else { return };
        let other = TrueTypeFace::from_bytes(std::fs::read(DEJAVU).unwrap(), "renamed").unwrap();
        let checksum = |id: String| id.split('#').nth(1).expect("a checksum").to_string();
        assert_eq!(checksum(face.identity()), checksum(other.identity()));
    }

    #[test]
    fn measuring_twice_gives_the_same_answer() {
        let Some(face) = face() else { return };
        let size = Points::from_pt(9);
        assert_eq!(face.shape("Receive order", size), face.shape("Receive order", size));
    }
}
