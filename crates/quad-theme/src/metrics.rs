//! Text measurement, and the one rounding rule in the compiler.

use quad_geom::{Grid, Points, Units};

/// A run of text, measured once and carried unchanged to the backends.
///
/// Section 8.2 requires that whatever paints the text be what measured it, so a backend is
/// handed the offsets rather than a string to measure again. They are cumulative from the run's
/// origin, one per character of `text`.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ShapedRun {
    pub text: String,
    pub offsets: Vec<Points>,
    /// The glyph the face draws each character with, one per character of `text`.
    ///
    /// A backend that carries its own copy of the face paints these rather than the characters,
    /// which is section 8.2's second footing: handed positioned glyphs, it paints those.
    pub glyphs: Vec<u16>,
    pub width: Points,
}

/// A face a backend can carry with the drawing, and what a font descriptor states about it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Embeddable<'a> {
    pub bytes: &'a [u8],
    pub units_per_em: u16,
    pub ascender: i16,
    pub descender: i16,
    /// `(x_min, y_min, x_max, y_max)`, in font units.
    pub bounding_box: (i16, i16, i16, i16),
}

/// A face, asked only what text measures.
///
/// Behind a trait so layout is testable without a font file, and so the production face can be
/// replaced without any stage above noticing.
pub trait Metrics {
    /// The way the face identifies itself, written into the output so I7 can attribute a byte
    /// difference to the source or to the font.
    fn identity(&self) -> String;

    fn shape(&self, text: &str, size: Points) -> ShapedRun;

    /// The distance between the baselines of consecutive lines.
    fn line_height(&self, size: Points) -> Points;

    /// The distance from a baseline up to the top of the line's box.
    fn ascender(&self, size: Points) -> Points;

    /// The face's own bytes, for a backend that has to carry what measured. A face with no file
    /// behind it has none, and a backend that needs one says so rather than substituting.
    fn embeddable(&self) -> Option<Embeddable<'_>> {
        None
    }
}

/// Rounds a measured length up to whole grid units.
///
/// This is the only rounding rule in the compiler (section 4.2). Rounding up rather than to
/// nearest is what makes the fit test honest: a label needing 24.2 units of a 24-unit cell does
/// not fit, and rounding to nearest would say it did.
pub fn to_units(grid: &Grid, length: Points) -> Units {
    let unit = grid.unit.get();
    debug_assert!(unit > 0, "the grid unit must be positive");
    Units((length.get() + unit - 1).div_euclid(unit))
}

/// A face giving every character the same advance, so a layout test needs no font file.
#[derive(Clone, Copy, Debug)]
pub struct FixedMetrics {
    /// One character's advance, in thousandths of the size.
    pub advance_per_em: i32,
    pub line_height_per_em: i32,
}

impl FixedMetrics {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Default for FixedMetrics {
    fn default() -> Self {
        // Half an em per character and 1.25 em of leading: close enough to a real face for a
        // layout test, and exact, so a golden file built on it never drifts.
        Self { advance_per_em: 500, line_height_per_em: 1250 }
    }
}

impl Metrics for FixedMetrics {
    fn identity(&self) -> String {
        format!("fixed/{}/{}", self.advance_per_em, self.line_height_per_em)
    }

    fn shape(&self, text: &str, size: Points) -> ShapedRun {
        let advance = size.get() * self.advance_per_em / 1000;
        let count = text.chars().count();
        ShapedRun {
            text: text.to_string(),
            offsets: (0..count).map(|i| Points(advance * i as i32)).collect(),
            glyphs: vec![0; count],
            width: Points(advance * count as i32),
        }
    }

    fn line_height(&self, size: Points) -> Points {
        Points(size.get() * self.line_height_per_em / 1000)
    }

    fn ascender(&self, size: Points) -> Points {
        Points(self.line_height(size).get() * 800 / 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_measurement_rounds_up_to_whole_units() {
        let grid = Grid::default(); // u = 4pt
        assert_eq!(to_units(&grid, Points::from_pt(12)), Units(3));
        assert_eq!(to_units(&grid, Points::from_pt(13)), Units(4), "a part unit takes a whole one");
        assert_eq!(to_units(&grid, Points(1)), Units(1));
        assert_eq!(to_units(&grid, Points(0)), Units(0));
    }

    #[test]
    fn every_character_gets_an_offset_and_they_sum_to_the_width() {
        let run = FixedMetrics::new().shape("abcd", Points::from_pt(10));
        assert_eq!(run.offsets.len(), 4);
        assert_eq!(run.offsets[0], Points(0));
        assert_eq!(run.width, Points(20_000));
        assert_eq!(run.offsets[3] + Points(5000), run.width);
    }

    #[test]
    fn an_empty_run_measures_zero() {
        let run = FixedMetrics::new().shape("", Points::from_pt(10));
        assert!(run.offsets.is_empty());
        assert_eq!(run.width, Points(0));
    }

    #[test]
    fn the_face_names_itself_so_output_can_be_attributed() {
        assert!(!FixedMetrics::new().identity().is_empty());
    }
}
