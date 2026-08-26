//! The PDF backend.
//!
//! Section 8.2 allows a backend to paint text only with the face that measured it, so this one
//! carries that face inside the file and shows the glyphs the measurement chose, each placed at
//! the offset it was measured at. Nothing here asks a font for a width, which is what keeps a
//! PDF and an SVG of one diagram the same drawing.

use crate::backend::{Backend, Target};
use crate::scene::{walk, Painted, Painter};
use quad_geom::{Grid, PagePoint, PageRect, Points, Units};
use quad_model::{Outline, Path, Step, Turn};
use quad_theme::{Color, Embeddable, Ink};
use std::fmt::Write;

pub struct Pdf;

impl Backend for Pdf {
    fn name(&self) -> &'static str {
        "pdf"
    }

    fn extension(&self) -> &'static str {
        "pdf"
    }

    fn emit(&self, target: &Target<'_>) -> Vec<u8> {
        let layout = target.verified.layout();
        let (width, height) = layout.size();
        let mut page = Page {
            grid: layout.grid,
            height: layout.grid.to_points(height),
            has_face: target.face.is_some(),
            out: String::new(),
        };
        walk(target, &mut page);
        document(
            layout.grid.to_points(width),
            page.height,
            &page.out,
            target.face,
            target.face_identity,
        )
    }
}

/// Draws the page's content stream.
struct Page {
    grid: Grid,
    /// The page height in points. PDF counts y upward and the page counts it downward, so every
    /// coordinate is measured back from here, in the one place that conversion happens.
    height: Points,
    /// False where no font file was available, in which case the drawing carries no text rather
    /// than text in a face that did not measure it.
    has_face: bool,
    out: String,
}

impl Page {
    fn at(&self, point: PagePoint) -> (Points, Points) {
        self.place(self.grid.to_points(point.x), self.grid.to_points(point.y))
    }

    fn place(&self, x: Points, y: Points) -> (Points, Points) {
        (x, Points(self.height.get() - y.get()))
    }

    /// A coordinate pair as PDF writes one.
    fn pair(&self, x: Points, y: Points) -> String {
        format!("{} {}", x.to_pt_string(), y.to_pt_string())
    }

    fn move_to(&mut self, point: PagePoint) {
        let (x, y) = self.at(point);
        let _ = writeln!(self.out, "{} {} m", x.to_pt_string(), y.to_pt_string());
    }

    fn line_to(&mut self, point: PagePoint) {
        let (x, y) = self.at(point);
        let _ = writeln!(self.out, "{} {} l", x.to_pt_string(), y.to_pt_string());
    }

    /// A curve to `to` easing the corner at `at`, written as the cubic that PDF draws.
    fn curve_to(&mut self, from: PagePoint, at: PagePoint, to: PagePoint) {
        let [first, second] = Step::cubic(&self.grid, from, at, to).map(|(x, y)| self.place(x, y));
        let (x, y) = self.at(to);
        let _ = writeln!(
            self.out,
            "{} {} {} c",
            self.pair(first.0, first.1),
            self.pair(second.0, second.1),
            self.pair(x, y)
        );
    }

    fn rectangle(&mut self, rect: PageRect) {
        let (x, y) = self.at(PagePoint { x: rect.x, y: rect.bottom() });
        let _ = writeln!(
            self.out,
            "{} {} {} {} re",
            x.to_pt_string(),
            y.to_pt_string(),
            self.grid.to_points(rect.width).to_pt_string(),
            self.grid.to_points(rect.height).to_pt_string()
        );
    }

    /// A rectangle with a semicircular cap at each end, drawn with the usual four-arc circle
    /// approximation.
    fn stadium(&mut self, rect: PageRect, radius: Units) {
        let r = self.grid.to_points(radius).get();
        let bend = r * 5523 / 10_000;
        let (left, right) = (
            self.grid.to_points(rect.x).get(),
            self.grid.to_points(rect.right()).get(),
        );
        let (top, bottom) = self.place(
            self.grid.to_points(rect.y),
            self.grid.to_points(rect.bottom()),
        );
        let (top, bottom) = (bottom.get(), top.get());
        let pt = |v: i32| Points(v).to_pt_string();
        let _ = writeln!(self.out, "{} {} m", pt(left + r), pt(bottom));
        let _ = writeln!(self.out, "{} {} l", pt(right - r), pt(bottom));
        let _ = writeln!(
            self.out,
            "{} {} {} {} {} {} c",
            pt(right - r + bend),
            pt(bottom),
            pt(right),
            pt(bottom + r - bend),
            pt(right),
            pt(bottom + r)
        );
        let _ = writeln!(
            self.out,
            "{} {} {} {} {} {} c",
            pt(right),
            pt(top - r + bend),
            pt(right - r + bend),
            pt(top),
            pt(right - r),
            pt(top)
        );
        let _ = writeln!(self.out, "{} {} l", pt(left + r), pt(top));
        let _ = writeln!(
            self.out,
            "{} {} {} {} {} {} c",
            pt(left + r - bend),
            pt(top),
            pt(left),
            pt(top - r + bend),
            pt(left),
            pt(top - r)
        );
        let _ = writeln!(
            self.out,
            "{} {} {} {} {} {} c",
            pt(left),
            pt(bottom + r - bend),
            pt(left + r - bend),
            pt(bottom),
            pt(left + r),
            pt(bottom)
        );
        self.out.push_str("h\n");
    }

    fn colors(&mut self, stroke: Color, fill: Color) {
        let _ = writeln!(self.out, "{} RG", channels(stroke));
        let _ = writeln!(self.out, "{} rg", channels(fill));
    }

    fn pen(&mut self, ink: &Ink, dashed: bool) {
        let _ = writeln!(self.out, "{} w", Points(ink.stroke_width).to_pt_string());
        let run = Points(ink.dash).to_pt_string();
        let dash = if dashed { format!("[{run} {run}] 0 d") } else { "[] 0 d".to_string() };
        let _ = writeln!(self.out, "{dash}");
    }

    fn run(&mut self, line: &Painted<'_>, color: Color) {
        if !self.has_face {
            return;
        }
        let _ = writeln!(
            self.out,
            "BT\n{} rg\n/F1 {} Tf",
            channels(color),
            line.size.to_pt_string()
        );
        for (_, glyph, left) in line.characters() {
            let (x, y) = self.place(left, line.baseline);
            let _ = writeln!(
                self.out,
                "1 0 0 1 {} {} Tm <{glyph:04X}> Tj",
                x.to_pt_string(),
                y.to_pt_string()
            );
        }
        self.out.push_str("ET\n");
    }
}

impl Painter for Page {
    fn panel(&mut self, rect: PageRect, fill: Color) {
        self.colors(fill, fill);
        self.rectangle(rect);
        self.out.push_str("f\n");
    }

    fn region(&mut self, rect: PageRect, ink: Color, width: Points, dash: Points) {
        self.colors(ink, ink);
        let run = dash.to_pt_string();
        let _ = writeln!(self.out, "{} w\n[{run} {run}] 0 d", width.to_pt_string());
        self.rectangle(rect);
        self.out.push_str("S\n[] 0 d\n");
    }

    fn shape(&mut self, outline: &Outline, ink: &Ink) {
        self.colors(ink.stroke, ink.fill);
        self.pen(ink, ink.dashed);
        match outline {
            Outline::Rect(rect) => self.rectangle(*rect),
            Outline::Stadium { rect, radius } => self.stadium(*rect, *radius),
            Outline::Polygon(corners) => {
                let Some((first, rest)) = corners.split_first() else { return };
                self.move_to(*first);
                for corner in rest {
                    self.line_to(*corner);
                }
                self.out.push_str("h\n");
            }
        }
        self.out.push_str("B\n");
    }

    fn text(&mut self, line: &Painted<'_>, ink: &Ink) {
        self.run(line, ink.text);
    }

    fn route(&mut self, path: &Path, ink: &Ink, dashed: bool) {
        if path.steps.is_empty() {
            return;
        }
        self.colors(ink.stroke, ink.fill);
        self.pen(ink, dashed);
        self.move_to(path.start);
        let mut from = path.start;
        for step in &path.steps {
            from = match *step {
                Step::Line(to) => {
                    self.line_to(to);
                    to
                }
                Step::Curve { at, to } => {
                    self.curve_to(from, at, to);
                    to
                }
            };
        }
        self.out.push_str("S\n[] 0 d\n");
    }

    fn arc(&mut self, turn: Turn, points: &[PagePoint], ink: &Ink, dashed: bool) {
        let Some((first, rest)) = points.split_first() else { return };
        self.colors(ink.stroke, ink.fill);
        self.pen(ink, dashed);
        self.move_to(*first);
        // PDF has no arc operator, so each quarter is the cubic that matches it: the control
        // points stand a fixed fraction of the radius along the tangent at each end. The fraction
        // is the one that makes a cubic and a quarter circle agree.
        let reach = Points(self.grid.to_points(turn.radius).get() * 55_228 / 100_000);
        let mut from = *first;
        for to in rest {
            let along = |point: PagePoint, sense: i32| {
                let (dx, dy) = turn.tangent_at(point);
                let (x, y) = self.at(point);
                self.pair(
                    Points(x.get() + reach.get() * dx * sense),
                    // `at` has already flipped the page, so the tangent's y flips with it.
                    Points(y.get() - reach.get() * dy * sense),
                )
            };
            let (x, y) = self.at(*to);
            let _ = writeln!(
                self.out,
                "{} {} {} c",
                along(from, 1),
                along(*to, -1),
                self.pair(x, y)
            );
            from = *to;
        }
        self.out.push_str("S\n[] 0 d\n");
    }

    fn head(&mut self, corners: [(Points, Points); 3], ink: &Ink) {
        self.colors(ink.stroke, ink.stroke);
        for (index, (x, y)) in corners.iter().enumerate() {
            let (x, y) = self.place(*x, *y);
            let operator = if index == 0 { "m" } else { "l" };
            let _ = writeln!(self.out, "{} {} {operator}", x.to_pt_string(), y.to_pt_string());
        }
        self.out.push_str("h\nf\n");
    }

    fn text_on_panel(&mut self, line: &Painted<'_>, ink: &Ink, behind: Color) {
        let pad = Points(line.size.get() / 3);
        let left = Points(line.left.get() - pad.get());
        let (x, y) = self.place(left, Points(line.baseline.get() + line.size.get() / 5));
        self.colors(behind, behind);
        let _ = writeln!(
            self.out,
            "{} {} {} {} re\nf",
            x.to_pt_string(),
            y.to_pt_string(),
            Points(line.run.width.get() + pad.get() * 2).to_pt_string(),
            Points(line.size.get() * 6 / 5).to_pt_string()
        );
        self.run(line, ink.text);
    }
}

/// A color as PDF wants it: three numbers from zero to one.
fn channels(color: Color) -> String {
    let parts = color.thousandths().map(|part| Points(part).to_pt_string());
    parts.join(" ")
}

/// Assembles the file round one page of content.
///
/// The cross-reference table needs each object's byte offset, so the objects are written first
/// and their offsets recorded as they go.
fn document(
    width: Points,
    height: Points,
    content: &str,
    face: Option<Embeddable<'_>>,
    identity: &str,
) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    let object = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| {
        offsets.push(out.len());
        let number = offsets.len();
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };

    out.extend_from_slice(b"%PDF-1.7\n");
    // I7 promises the same bytes for one source and one face, so the file says which face.
    out.extend_from_slice(format!("% quad: face {identity}\n").as_bytes());

    let resources = if face.is_some() {
        "/Resources<</Font<</F1 5 0 R>>>>"
    } else {
        "/Resources<<>>"
    };
    object(&mut out, &mut offsets, b"<</Type/Catalog/Pages 2 0 R>>");
    object(&mut out, &mut offsets, b"<</Type/Pages/Kids[3 0 R]/Count 1>>");
    object(
        &mut out,
        &mut offsets,
        format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]{resources}/Contents 4 0 R>>",
            width.to_pt_string(),
            height.to_pt_string()
        )
        .as_bytes(),
    );
    object(
        &mut out,
        &mut offsets,
        format!("<</Length {}>>\nstream\n{content}endstream", content.len()).as_bytes(),
    );

    if let Some(face) = face {
        object(
            &mut out,
            &mut offsets,
            b"<</Type/Font/Subtype/Type0/BaseFont/QuadFace/Encoding/Identity-H\
              /DescendantFonts[6 0 R]>>",
        );
        object(
            &mut out,
            &mut offsets,
            b"<</Type/Font/Subtype/CIDFontType2/BaseFont/QuadFace\
              /CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>\
              /FontDescriptor 7 0 R/DW 1000/CIDToGIDMap/Identity>>",
        );
        let scale = |value: i32| value * 1000 / face.units_per_em.max(1) as i32;
        let (x0, y0, x1, y1) = face.bounding_box;
        object(
            &mut out,
            &mut offsets,
            format!(
                "<</Type/FontDescriptor/FontName/QuadFace/Flags 4\
                 /FontBBox[{} {} {} {}]/ItalicAngle 0/Ascent {}/Descent {}/CapHeight {}\
                 /StemV 80/FontFile2 8 0 R>>",
                scale(x0 as i32),
                scale(y0 as i32),
                scale(x1 as i32),
                scale(y1 as i32),
                scale(face.ascender as i32),
                scale(face.descender as i32),
                scale(face.ascender as i32)
            )
            .as_bytes(),
        );
        offsets.push(out.len());
        let number = offsets.len();
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(
            format!("<</Length {}/Length1 {}>>\nstream\n", face.bytes.len(), face.bytes.len())
                .as_bytes(),
        );
        out.extend_from_slice(face.bytes);
        out.extend_from_slice(b"\nendstream\nendobj\n");
    }

    let start = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", offsets.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pdf(source: &str) -> Vec<u8> {
        crate::tests_support::emit(&Pdf, source)
    }

    /// The cubic named here is the quadratic `svg.rs` writes, raised: controls two thirds of the
    /// way from each end to the corner. Counting curve operators would pass on a swapped or
    /// mis-scaled control, so the operands are pinned.
    #[test]
    fn an_eased_corner_is_drawn_as_the_cubic_that_matches_the_curve() {
        let theme = crate::tests_support::eased();
        let out = as_text(&crate::tests_support::emit_with(&Pdf, "a -> b\na -> c", &theme));
        let drawn: Vec<&str> = out.lines().filter(|line| line.ends_with(" c")).collect();
        assert_eq!(drawn, ["168 112 192 96 192 64 c"], "{out}");
    }

    #[test]
    fn the_house_share_draws_no_curve_at_all() {
        let out = as_text(&pdf("a -> b\na -> c"));
        assert!(!out.lines().any(|line| line.ends_with(" c")), "{out}");
    }

    fn as_text(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }

    #[test]
    fn a_diagram_becomes_a_file_a_reader_can_open() {
        let out = pdf("box a \"A\"\nbox b \"B\"\na -> b");
        assert!(out.starts_with(b"%PDF-1.7"));
        let text = as_text(&out);
        assert!(text.contains("/Type/Catalog"));
        assert!(text.contains("/Type/Page"));
        assert!(text.contains("startxref"));
        assert!(text.trim_end().ends_with("%%EOF"));
    }

    #[test]
    fn the_cross_reference_table_points_at_the_objects() {
        let out = pdf("a -> b");
        let text = as_text(&out);
        let table = text.split("xref\n").nth(1).expect("a table");
        let first: usize = table
            .lines()
            .nth(2)
            .and_then(|line| line.split_whitespace().next())
            .and_then(|offset| offset.parse().ok())
            .expect("an offset");
        assert!(text[first..].starts_with("1 0 obj"), "{}", &text[first..first + 20]);
    }

    #[test]
    fn every_node_is_drawn_and_every_route_stroked() {
        let text = as_text(&pdf("box a \"A\"\nbox b \"B\"\na -> b"));
        assert_eq!(text.matches(" re\n").count(), 2, "one rectangle per node");
        assert!(text.contains("S\n"), "and a stroked route");
    }

    #[test]
    fn the_page_is_flipped_so_nothing_is_drawn_below_the_axis() {
        let text = as_text(&pdf("box a \"A\"\nbox b \"B\"\na -> b"));
        assert!(!text.contains(" -"), "{text}");
    }

    #[test]
    fn a_diagram_with_no_font_file_carries_no_text_rather_than_the_wrong_face() {
        // The fixed face has no file behind it, so there is nothing to embed and section 8.2
        // forbids substituting another.
        let text = as_text(&pdf("box a \"A\""));
        assert!(!text.contains("/FontFile2"));
        assert!(!text.contains("Tj"));
    }

    #[test]
    fn emitting_twice_gives_the_same_bytes() {
        assert_eq!(pdf("a -> b -> c"), pdf("a -> b -> c"));
    }
}
