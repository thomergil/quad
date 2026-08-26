//! The TikZ backend, for a diagram that belongs in a LaTeX document.
//!
//! The output is a `tikzpicture` in absolute point coordinates rather than a graph of `\node`s,
//! because the placement is already decided: TikZ is asked to draw what quad laid out, never to
//! lay anything out itself. Colors are written in pgf's inline `rgb,255:` form, so the picture
//! drops into a document without a preamble to go with it.

use crate::backend::{Backend, Target};
use crate::scene::{walk, Anchor, Painted, Painter};
use quad_geom::{Grid, PagePoint, PageRect, Points};
use quad_model::{Outline, Path, Step, Turn};
use quad_theme::{Color, Ink};
use std::fmt::Write;

pub struct Tikz;

impl Backend for Tikz {
    fn name(&self) -> &'static str {
        "tikz"
    }

    fn extension(&self) -> &'static str {
        "tex"
    }

    fn emit(&self, target: &Target<'_>) -> Vec<u8> {
        let layout = target.verified.layout();
        let (_, height) = layout.size();
        let mut writer =
            Writer { grid: layout.grid, height: layout.grid.to_points(height), out: String::new() };
        let _ = writeln!(writer.out, "% quad: face {}", target.face_identity);
        let _ = writeln!(writer.out, "\\begin{{tikzpicture}}[x=1pt,y=1pt]");
        walk(target, &mut writer);
        writer.out.push_str("\\end{tikzpicture}\n");
        writer.out.into_bytes()
    }
}

struct Writer {
    grid: Grid,
    /// The page height in points. TikZ counts y upward and the page counts it downward, so every
    /// coordinate is measured back from here, in the one place that conversion happens.
    height: Points,
    out: String,
}

impl Writer {
    fn at(&self, point: PagePoint) -> String {
        self.point(self.grid.to_points(point.x), self.grid.to_points(point.y))
    }

    /// A point already in page points, flipped onto TikZ's axis.
    fn point(&self, x: Points, y: Points) -> String {
        format!("({},{})", x.to_pt_string(), Points(self.height.get() - y.get()).to_pt_string())
    }

    fn path(&self, points: &[PagePoint]) -> String {
        points.iter().map(|p| self.at(*p)).collect::<Vec<_>>().join(" -- ")
    }

    fn corners(&self, rect: PageRect) -> (String, String) {
        (
            self.at(PagePoint { x: rect.x, y: rect.bottom() }),
            self.at(PagePoint { x: rect.right(), y: rect.y }),
        )
    }

    /// The place a point on a circle stands, in whole degrees on TikZ's own axis.
    ///
    /// Only the quarter points of a turn are ever asked for, so the answer is one of four.
    fn angle(&self, turn: Turn, at: PagePoint) -> i32 {
        match (
            (at.x - turn.center.x).get().signum(),
            (at.y - turn.center.y).get().signum(),
        ) {
            (1, _) => 0,
            (_, -1) => 90,
            (-1, _) => 180,
            _ => 270,
        }
    }

    fn pen(&self, ink: &Ink, dashed: bool) -> String {
        let run = Points(ink.dash).to_pt_string();
        let dash =
            if dashed { format!(",dash pattern=on {run}pt off {run}pt") } else { String::new() };
        format!(
            "draw={},line width={}pt{dash}",
            pgf(ink.stroke),
            Points(ink.stroke_width).to_pt_string()
        )
    }

    fn run(&mut self, line: &Painted<'_>, ink: &Ink) {
        // Anchored on the baseline at the point the run was placed on, so a run that quad
        // centered stays centered even where the document's face is not the one `measure` read.
        let at = self.point(line.anchor_at(), line.baseline);
        let anchor = match line.anchor {
            Anchor::Start => "base west",
            Anchor::Middle => "base",
        };
        let _ = writeln!(
            self.out,
            "  \\node[anchor={anchor},inner sep=0pt,text={},\
             font=\\fontsize{{{}}}{{{}}}\\selectfont] at {at} {{{}}};",
            pgf(ink.text),
            line.size.to_pt_string(),
            Points(line.size.get() * 5 / 4).to_pt_string(),
            escape(line.text())
        );
    }
}

impl Painter for Writer {
    fn panel(&mut self, rect: PageRect, fill: Color) {
        let (low, high) = self.corners(rect);
        let _ = writeln!(self.out, "  \\fill[{}] {low} rectangle {high};", pgf(fill));
    }

    fn region(&mut self, rect: PageRect, ink: Color, width: Points, dash: Points) {
        let (low, high) = self.corners(rect);
        let run = dash.to_pt_string();
        let _ = writeln!(
            self.out,
            "  \\draw[draw={},line width={}pt,dash pattern=on {run}pt off {run}pt] \
             {low} rectangle {high};",
            pgf(ink),
            width.to_pt_string()
        );
    }

    fn shape(&mut self, outline: &Outline, ink: &Ink) {
        let style = format!("fill={},{}", pgf(ink.fill), self.pen(ink, ink.dashed));
        match outline {
            Outline::Rect(rect) => {
                let (low, high) = self.corners(*rect);
                let _ = writeln!(self.out, "  \\draw[{style}] {low} rectangle {high};");
            }
            Outline::Stadium { rect, radius } => {
                let (low, high) = self.corners(*rect);
                let round = self.grid.to_points(*radius).to_pt_string();
                let _ = writeln!(
                    self.out,
                    "  \\draw[{style},rounded corners={round}pt] {low} rectangle {high};"
                );
            }
            Outline::Polygon(points) => {
                let path = self.path(points);
                let _ = writeln!(self.out, "  \\draw[{style}] {path} -- cycle;");
            }
        }
    }

    fn text(&mut self, line: &Painted<'_>, ink: &Ink) {
        self.run(line, ink);
    }

    fn route(&mut self, path: &Path, ink: &Ink, dashed: bool) {
        if path.steps.is_empty() {
            return;
        }
        let mut drawn = self.at(path.start);
        let mut from = path.start;
        for step in &path.steps {
            from = match *step {
                Step::Line(to) => {
                    drawn.push_str(&format!(" -- {}", self.at(to)));
                    to
                }
                Step::Curve { at, to } => {
                    // TikZ draws cubics, so a curve is written with the two controls that raise
                    // it to one.
                    let [first, second] = Step::cubic(&self.grid, from, at, to);
                    drawn.push_str(&format!(
                        " .. controls {} and {} .. {}",
                        self.point(first.0, first.1),
                        self.point(second.0, second.1),
                        self.at(to)
                    ));
                    to
                }
            };
        }
        let _ = writeln!(self.out, "  \\draw[{}] {drawn};", self.pen(ink, dashed));
    }

    fn arc(&mut self, turn: Turn, points: &[PagePoint], ink: &Ink, dashed: bool) {
        let Some(from) = points.first() else { return };
        let start = self.angle(turn, *from);
        // TikZ counts angles the way the flipped page does, so a turn that runs anticlockwise on
        // the page runs anticlockwise here, and three quarters is 270 degrees of it.
        let end = if turn.clockwise { start - 270 } else { start + 270 };
        let _ = writeln!(
            self.out,
            "  \\draw[{}] {} arc[start angle={start},end angle={end},radius={}pt];",
            self.pen(ink, dashed),
            self.at(*from),
            self.grid.to_points(turn.radius).to_pt_string()
        );
    }

    fn head(&mut self, corners: [(Points, Points); 3], ink: &Ink) {
        let path: Vec<String> =
            corners.iter().map(|(x, y)| self.point(*x, *y)).collect();
        let _ = writeln!(
            self.out,
            "  \\fill[{}] {} -- cycle;",
            pgf(ink.stroke),
            path.join(" -- ")
        );
    }

    fn text_on_panel(&mut self, line: &Painted<'_>, ink: &Ink, behind: Color) {
        let pad = Points(line.size.get() / 3);
        let left = Points(line.left.get() - pad.get());
        let right = Points(left.get() + line.run.width.get() + pad.get() * 2);
        let low = self.point(left, Points(line.baseline.get() + line.size.get() / 5));
        let high = self.point(right, Points(line.baseline.get() - line.size.get()));
        let _ = writeln!(self.out, "  \\fill[{}] {low} rectangle {high};", pgf(behind));
        self.run(line, ink);
    }
}

/// A color in pgf's inline form, which needs no `\definecolor` in the document's preamble.
fn pgf(color: Color) -> String {
    format!("{{rgb,255:red,{};green,{};blue,{}}}", color.red, color.green, color.blue)
}

/// Escapes the characters TeX reads as markup.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\textbackslash{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                out.push('\\');
                out.push(character);
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tikz(source: &str) -> String {
        crate::tests_support::text_of(&Tikz, source)
    }

    /// The same curve `svg.rs` and `pdf.rs` draw, on TikZ's flipped axis. Counting the operator
    /// would pass on a swapped control, so the two controls are pinned.
    #[test]
    fn an_eased_corner_is_drawn_as_the_cubic_that_matches_the_curve() {
        let out = crate::tests_support::eased_text_of(&Tikz, "a -> b\na -> c");
        let drawn: Vec<&str> = out.lines().filter(|line| line.contains(".. controls ")).collect();
        assert_eq!(drawn.len(), 1, "{out}");
        assert!(
            drawn[0].ends_with("(120,112) .. controls (168,112) and (192,96) .. (192,64);"),
            "{}",
            drawn[0]
        );
    }

    #[test]
    fn the_house_share_draws_the_straight_runs_it_always_did() {
        assert!(!tikz("a -> b\na -> c").contains(".. controls "));
    }

    #[test]
    fn a_diagram_becomes_one_picture() {
        let out = tikz("a -> b");
        assert!(out.contains("\\begin{tikzpicture}"));
        assert!(out.trim_end().ends_with("\\end{tikzpicture}"));
    }

    #[test]
    fn every_node_and_edge_is_drawn() {
        let out = tikz("box a \"A\"\nbox b \"B\"\na -> b");
        assert_eq!(out.matches("rectangle").count(), 2, "one box per node");
        assert!(out.contains(" -- "), "and a route between them");
    }

    #[test]
    fn the_page_is_flipped_so_nothing_is_drawn_below_the_axis() {
        // TikZ counts y upward and the page downward, so a picture drawn without the flip would
        // sit entirely under the axis.
        let out = tikz("box a \"A\"\nbox b \"B\"\na -> b");
        assert!(!out.contains(",-"), "{out}");
    }

    #[test]
    fn a_color_needs_no_preamble() {
        assert!(tikz("a -> b").contains("{rgb,255:red,28;green,30;blue,34}"));
    }

    #[test]
    fn tex_markup_in_a_label_is_escaped() {
        assert!(tikz("box a \"50% & more\"").contains("50\\% \\& more"));
    }

    #[test]
    fn the_face_is_recorded_so_a_byte_difference_can_be_attributed() {
        assert!(tikz("a -> b").contains("% quad: face fixed"));
    }

    #[test]
    fn emitting_twice_gives_the_same_bytes() {
        assert_eq!(tikz("a -> b -> c"), tikz("a -> b -> c"));
    }
}
