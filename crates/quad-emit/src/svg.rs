//! The SVG backend.

use crate::backend::{Backend, Target};
use crate::scene::{walk, Painted, Painter};
use quad_geom::{Grid, PagePoint, PageRect, Points, Units};
use quad_model::{Outline, Turn};
use quad_theme::{Colour, Ink};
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

    fn points(&self, points: &[PagePoint]) -> String {
        points
            .iter()
            .map(|p| format!("{},{}", self.length(p.x), self.length(p.y)))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn stroked(&self, ink: &Ink) -> String {
        let run = Points(ink.dash).to_pt_string();
        let dash =
            if ink.dashed { format!(" stroke-dasharray=\"{run} {run}\"") } else { String::new() };
        format!(
            "stroke=\"{}\" stroke-width=\"{}\"{dash}",
            ink.stroke,
            Points(ink.stroke_width).to_pt_string()
        )
    }

    fn run(&mut self, line: &Painted<'_>, colour: Colour) {
        let _ = writeln!(
            self.out,
            "  <text x=\"{}\" y=\"{}\" font-family=\"{}\" font-size=\"{}\" fill=\"{colour}\">{}\
             </text>",
            line.left.to_pt_string(),
            line.baseline.to_pt_string(),
            escape(&self.family),
            line.size.to_pt_string(),
            escape(line.text())
        );
    }
}

impl Painter for Writer {
    fn panel(&mut self, rect: PageRect, fill: Colour) {
        self.rect(rect, None, &format!("fill=\"{fill}\""));
    }

    fn region(&mut self, rect: PageRect, ink: Colour, width: Points, dash: Points) {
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
        let fill = format!("fill=\"{}\" {}", ink.fill, self.stroked(ink));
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

    fn route(&mut self, points: &[PagePoint], ink: &Ink, dashed: bool) {
        let run = Points(ink.dash).to_pt_string();
        let dash =
            if dashed { format!(" stroke-dasharray=\"{run} {run}\"") } else { String::new() };
        let _ = writeln!(
            self.out,
            "  <polyline points=\"{}\" fill=\"none\" {}{dash}/>",
            self.points(points),
            self.stroked(ink)
        );
    }

    fn arc(&mut self, turn: Turn, points: &[PagePoint], ink: &Ink, dashed: bool) {
        let (Some(from), Some(to)) = (points.first(), points.last()) else { return };
        let run = Points(ink.dash).to_pt_string();
        let dash =
            if dashed { format!(" stroke-dasharray=\"{run} {run}\"") } else { String::new() };
        // A three-quarter turn is the long way round, so the large-arc flag is set; the sweep
        // flag counts positive angles on a page whose y grows downward, which is clockwise.
        let radius = self.length(turn.radius);
        let _ = writeln!(
            self.out,
            "  <path d=\"M {},{} A {radius},{radius} 0 1 {} {},{}\" fill=\"none\" {}{dash}/>",
            self.length(from.x),
            self.length(from.y),
            i32::from(turn.clockwise),
            self.length(to.x),
            self.length(to.y),
            self.stroked(ink)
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

    fn text_on_panel(&mut self, line: &Painted<'_>, ink: &Ink, behind: Colour) {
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

    #[test]
    fn a_diagram_becomes_a_well_formed_document() {
        let out = svg("a -> b");
        assert!(out.starts_with("<svg xmlns="));
        assert!(out.trim_end().ends_with("</svg>"));
        assert_eq!(out.matches("<rect").count(), 2, "one box per node");
        assert_eq!(out.matches("<polyline").count(), 1, "one route per edge");
    }

    #[test]
    fn the_face_is_recorded_so_a_byte_difference_can_be_attributed() {
        assert!(svg("a -> b").contains("quad: face fixed"));
    }

    #[test]
    fn a_role_changes_the_ink_and_not_the_coordinates() {
        let plain = svg("box a\nbox b\na -> b");
        let coloured = svg("box a\nbox b\na -> b\nrole error { b }");
        let coordinates = |svg: &str| {
            svg.lines()
                .filter(|l| l.contains("<rect"))
                .map(|l| l.split("fill=").next().unwrap_or("").to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(coordinates(&plain), coordinates(&coloured), "I10: nothing moved");
        assert_ne!(plain, coloured, "but the ink changed");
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
    fn an_unlabelled_edge_draws_no_label() {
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
