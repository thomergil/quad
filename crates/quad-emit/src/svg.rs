//! The SVG backend.

use crate::backend::{Backend, Target};
use crate::scene::{walk, Anchor, Painted, Painter};
use quad_geom::{Grid, PagePoint, PageRect, Points, Units};
use quad_model::{Outline, Path, Step, Turn};
use quad_theme::{Color, Ink};
use std::fmt::Write;

/// Writes a diagram as SVG.
///
/// Every number written here is a whole grid unit multiplied by the grid's unit, so the file
/// carries the integers layout decided rather than anything computed again at emission.
pub struct Svg;

impl Backend for Svg {
    fn name(&self) -> &'static str {
        "svg"
    }

    fn extension(&self) -> &'static str {
        "svg"
    }

    fn emit(&self, target: &Target<'_>) -> Vec<u8> {
        let layout = target.verified.layout();
        let (width, height) = layout.size();
        let mut writer = Writer {
            grid: layout.grid,
            family: target.theme.face_family.clone(),
            out: String::new(),
        };
        let _ = writeln!(
            writer.out,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}pt\" height=\"{h}pt\" \
             viewBox=\"0 0 {w} {h}\">",
            w = writer.length(width),
            h = writer.length(height)
        );
        // I7 promises the same bytes for one source and one face, so the file says which face.
        let _ = writeln!(writer.out, "  <!-- quad: face {} -->", escape(target.face_identity));
        walk(target, &mut writer);
        writer.out.push_str("</svg>\n");
        writer.out.into_bytes()
    }
}

struct Writer {
    grid: Grid,
    family: String,
    out: String,
}

impl Writer {
    fn length(&self, units: Units) -> String {
        self.grid.to_points(units).to_pt_string()
    }

    fn rect(&mut self, rect: PageRect, radius: Option<Units>, attributes: &str) {
        let round = radius.map_or(String::new(), |r| format!(" rx=\"{}\"", self.length(r)));
        let _ = writeln!(
            self.out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{round} {attributes}/>",
            self.length(rect.x),
            self.length(rect.y),
            self.length(rect.width),
            self.length(rect.height)
        );
    }

    fn pair(&self, at: PagePoint) -> String {
        format!("{},{}", self.length(at.x), self.length(at.y))
    }

    fn points(&self, points: &[PagePoint]) -> String {
        points.iter().map(|p| self.pair(*p)).collect::<Vec<_>>().join(" ")
    }

    /// The stroke on a line: its color, its width, and its dashes where it has any.
    ///
    /// An outline dashes when its role does; a route dashes when the arrow or the role does, so
    /// the caller passes the flag. Writing it here as well put `stroke-dasharray` on the element
    /// twice, and an SVG reader refuses a repeated attribute rather than taking the last one.
    fn stroked(&self, ink: &Ink, dashed: bool) -> String {
        let run = Points(ink.dash).to_pt_string();
        let dash =
            if dashed { format!(" stroke-dasharray=\"{run} {run}\"") } else { String::new() };
        format!(
            "stroke=\"{}\" stroke-width=\"{}\"{dash}",
            ink.stroke,
            Points(ink.stroke_width).to_pt_string()
        )
    }

    /// A run of text, placed by the point it is anchored to. A text engine without the face sets
    /// the run in another one, and only the anchor keeps a centered label centered in its box.
    fn run(&mut self, line: &Painted<'_>, color: Color) {
        let anchored = match line.anchor {
            Anchor::Start => "",
            Anchor::Middle => " text-anchor=\"middle\"",
        };
        let _ = writeln!(
            self.out,
            "  <text x=\"{}\" y=\"{}\"{anchored} font-family=\"{}\" font-size=\"{}\" \
             fill=\"{color}\">{}</text>",
            line.anchor_at().to_pt_string(),
            line.baseline.to_pt_string(),
            escape(&self.family),
            line.size.to_pt_string(),
            escape(line.text())
        );
    }
}

impl Painter for Writer {
    fn panel(&mut self, rect: PageRect, fill: Color) {
        self.rect(rect, None, &format!("fill=\"{fill}\""));
    }

    fn region(&mut self, rect: PageRect, ink: Color, width: Points, dash: Points) {
        let dash = dash.to_pt_string();
        self.rect(
            rect,
            None,
            &format!(
                "fill=\"none\" stroke=\"{ink}\" stroke-width=\"{}\" \
                 stroke-dasharray=\"{dash} {dash}\"",
                width.to_pt_string()
            ),
        );
    }

    fn shape(&mut self, outline: &Outline, ink: &Ink) {
        let fill = format!("fill=\"{}\" {}", ink.fill, self.stroked(ink, ink.dashed));
        match outline {
            Outline::Rect(rect) => self.rect(*rect, None, &fill),
            Outline::Stadium { rect, radius } => self.rect(*rect, Some(*radius), &fill),
            Outline::Polygon(corners) => {
                let points = self.points(corners);
                let _ = writeln!(self.out, "  <polygon points=\"{points}\" {fill}/>");
            }
        }
    }

    fn text(&mut self, line: &Painted<'_>, ink: &Ink) {
        self.run(line, ink.text);
    }

    fn route(&mut self, path: &Path, ink: &Ink, dashed: bool) {
        if path.steps.is_empty() {
            return;
        }
        let stroked = self.stroked(ink, dashed);
        if !path.eased() {
            let _ = writeln!(
                self.out,
                "  <polyline points=\"{}\" fill=\"none\" {stroked}/>",
                self.points(path.corners()),
            );
            return;
        }
        let mut d = format!("M {}", self.pair(path.start));
        for step in &path.steps {
            match *step {
                Step::Line(to) => d.push_str(&format!(" L {}", self.pair(to))),
                Step::Curve { at, to } => {
                    d.push_str(&format!(" Q {} {}", self.pair(at), self.pair(to)));
                }
            }
        }
        let _ = writeln!(self.out, "  <path d=\"{d}\" fill=\"none\" {stroked}/>");
    }

    fn arc(&mut self, turn: Turn, points: &[PagePoint], ink: &Ink, dashed: bool) {
        let (Some(from), Some(to)) = (points.first(), points.last()) else { return };
        // A three-quarter turn is the long way round, so the large-arc flag is set; the sweep
        // flag counts positive angles on a page whose y grows downward, which is clockwise.
        let radius = self.length(turn.radius);
        let _ = writeln!(
            self.out,
            "  <path d=\"M {},{} A {radius},{radius} 0 1 {} {},{}\" fill=\"none\" {}/>",
            self.length(from.x),
            self.length(from.y),
            i32::from(turn.clockwise),
            self.length(to.x),
            self.length(to.y),
            self.stroked(ink, dashed)
        );
    }

    fn head(&mut self, corners: [(Points, Points); 3], ink: &Ink) {
        let points: Vec<String> = corners
            .iter()
            .map(|(x, y)| format!("{},{}", x.to_pt_string(), y.to_pt_string()))
            .collect();
        let _ = writeln!(
            self.out,
            "  <polygon points=\"{}\" fill=\"{}\"/>",
            points.join(" "),
            ink.stroke
        );
    }

    fn text_on_panel(&mut self, line: &Painted<'_>, ink: &Ink, behind: Color) {
        let pad = Points(line.size.get() / 3);
        let _ = writeln!(
            self.out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{behind}\"/>",
            Points(line.left.get() - pad.get()).to_pt_string(),
            Points(line.baseline.get() - line.size.get()).to_pt_string(),
            Points(line.run.width.get() + pad.get() * 2).to_pt_string(),
            Points(line.size.get() * 6 / 5).to_pt_string()
        );
        self.run(line, ink.text);
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svg(source: &str) -> String {
        crate::tests_support::text_of(&Svg, source)
    }

    fn eased_svg(source: &str) -> String {
        crate::tests_support::eased_text_of(&Svg, source)
    }

    /// The branch gives one route that runs straight and one that turns, so a single diagram says
    /// both that a corner becomes a curve and that a straight arrow is left alone.
    const BRANCH: &str = "a -> b\na -> c";

    /// The curve `pdf.rs` and `tikz.rs` raise to a cubic, and the one the JSON hands the book:
    /// it leaves the box it starts on, turns at the corner the route turned at, and arrives on
    /// the next. Counting `Q` would pass on a control and an end swapped, so the path is pinned.
    #[test]
    fn an_eased_corner_is_drawn_as_a_curve_and_a_straight_arrow_is_not() {
        let out = eased_svg(BRANCH);
        let drawn = out.lines().find(|line| line.contains("<path d=")).expect("the route turns");
        let d = drawn.split("d=\"").nth(1).and_then(|rest| rest.split('"').next());
        assert_eq!(d, Some("M 120,48 Q 192,48 192,96"), "{out}");
        assert_eq!(out.matches("<polyline").count(), 1, "the straight arrow is not: {out}");
    }

    #[test]
    fn the_house_share_draws_the_polylines_it_always_did() {
        let out = svg(BRANCH);
        assert_eq!(out.matches("<polyline").count(), 2);
        assert!(!out.contains(" Q "), "{out}");
    }

    #[test]
    fn a_diagram_becomes_a_well_formed_document() {
        let out = svg("a -> b");
        assert!(out.starts_with("<svg xmlns="));
        assert!(out.trim_end().ends_with("</svg>"));
        assert_eq!(out.matches("<rect").count(), 2, "one box per node");
        assert_eq!(out.matches("<polyline").count(), 1, "one route per edge");
    }

    /// An SVG reader refuses a repeated attribute rather than taking the last one, so an element
    /// that names one twice is a file nothing will draw. Counting elements does not see it: the
    /// document that carried `stroke-dasharray` twice passed every other test here.
    #[test]
    fn no_element_names_one_attribute_twice() {
        let dashed = quad_theme::Theme {
            default_ink: quad_theme::Ink {
                dashed: true,
                ..quad_theme::Theme::default().default_ink
            },
            style: quad_theme::Style {
                loops: quad_theme::LoopStyle::Round,
                ..crate::tests_support::eased().style
            },
            ..quad_theme::Theme::default()
        };
        let out = String::from_utf8(crate::tests_support::emit_with(
            &Svg,
            "note n \"Filed\"\nbox a\nbox b\nbox c\na -> b : yes\na -> c\na -> a : again",
            &dashed,
        ))
        .expect("svg is text");
        for element in out.lines().filter(|line| line.trim_start().starts_with('<')) {
            let mut named: Vec<&str> = element
                .split_whitespace()
                .filter_map(|word| word.split_once('=').map(|(name, _)| name))
                .collect();
            let count = named.len();
            named.sort_unstable();
            named.dedup();
            assert_eq!(named.len(), count, "an attribute is named twice: {element}");
        }
        assert!(out.contains("stroke-dasharray"), "the theme dashes, so one is drawn: {out}");
        assert!(out.contains(" Q "), "a corner is eased, so `route` wrote a curve: {out}");
        assert!(out.contains(" A "), "a loop is round, so `arc` wrote one too: {out}");
    }

    #[test]
    fn the_face_is_recorded_so_a_byte_difference_can_be_attributed() {
        assert!(svg("a -> b").contains("quad: face fixed"));
    }

    #[test]
    fn a_role_changes_the_ink_and_not_the_coordinates() {
        let plain = svg("box a\nbox b\na -> b");
        let colored = svg("box a\nbox b\na -> b\nrole error { b }");
        let coordinates = |svg: &str| {
            svg.lines()
                .filter(|l| l.contains("<rect"))
                .map(|l| l.split("fill=").next().unwrap_or("").to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(coordinates(&plain), coordinates(&colored), "I10: nothing moved");
        assert_ne!(plain, colored, "but the ink changed");
    }

    #[test]
    fn a_label_is_escaped_rather_than_breaking_the_document() {
        assert!(svg("box a \"a < b & c\"").contains("a &lt; b &amp; c"));
    }

    #[test]
    fn an_edge_label_is_drawn_where_the_route_reserved_it() {
        let out = svg("box a\nbox b\nbox c\na -> b : yes\na -> c");
        assert!(out.contains(">yes</text>"), "{out}");
    }

    #[test]
    fn a_box_label_is_centered_by_the_viewer_rather_than_by_a_left_edge() {
        // The check is on the anchor rather than on a left edge computed from the width, because
        // a substituted face changes that width.
        let out = svg("box a \"wide label here\"");
        let box2 = out.lines().find(|l| l.contains("<rect")).expect("a box");
        let read = |key: &str| {
            box2.split(&format!("{key}=\""))
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .and_then(|value| value.parse::<f64>().ok())
                .expect("a number")
        };
        let center = read("x") + read("width") / 2.0;
        let label = out.lines().find(|l| l.contains("</text>")).expect("a label");
        assert!(label.contains("text-anchor=\"middle\""), "{label}");
        assert!(label.contains(&format!("x=\"{center}\"")), "{label} is not centered on {center}");
    }

    #[test]
    fn an_edge_label_starts_where_the_route_reserved_it_rather_than_centering() {
        // The route left room beside the line for a run of exactly this width, so the run starts
        // at that room's edge.
        let out = svg("box a\nbox b\nbox c\na -> b : yes\na -> c");
        let label = out.lines().find(|l| l.contains(">yes</text>")).expect("a label");
        assert!(!label.contains("text-anchor"), "{label}");
    }

    #[test]
    fn an_unlabeled_edge_draws_no_label() {
        assert!(!svg("a -> b").contains("</text>\n  <text"));
    }

    #[test]
    fn an_arrow_written_both_ways_gets_a_head_at_each_end() {
        let one_way = svg("a -> b").matches("<polygon").count();
        let both_ways = svg("a <-> b").matches("<polygon").count();
        assert_eq!(both_ways, one_way + 1);
    }

    #[test]
    fn emitting_twice_gives_the_same_bytes() {
        assert_eq!(svg("a -> b -> c"), svg("a -> b -> c"));
    }

    #[test]
    fn every_shape_draws_something() {
        for kind in ["box", "choice", "end", "io", "mark", "note"] {
            let out = svg(&format!("{kind} a \"A\"\na -> b"));
            assert!(out.contains("<rect") || out.contains("<polygon"), "{kind} drew nothing");
        }
    }
}
