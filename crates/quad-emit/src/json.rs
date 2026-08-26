//! The JSON backend: finished geometry, for a tool that draws it itself.
//!
//! Everything here is the integers layout decided, in grid units, beside the point size the grid
//! multiplies them by. A tool reading this draws quad's geometry rather than working out its own,
//! which is the same promise the other backends keep.

use crate::backend::{Backend, Target};
use crate::scene::{arrow_heads, caption, edge_label, title, Anchor, Painted};
use quad_geom::{PagePoint, PageRect};
use quad_model::{Layout, Outline, RoleMap, Shape};
use std::fmt::Write;

pub struct Json;

impl Backend for Json {
    fn name(&self) -> &'static str {
        "json"
    }

    fn extension(&self) -> &'static str {
        "json"
    }

    fn emit(&self, target: &Target<'_>) -> Vec<u8> {
        let layout = target.verified.layout();
        let mut out = String::new();
        let _ = writeln!(out, "{{");
        let _ = writeln!(out, "  \"face\": \"{}\",", escape(target.face_identity));
        let _ = writeln!(out, "  \"unit\": {},", layout.grid.unit.get());
        let _ = writeln!(out, "  \"fontSize\": {},", target.theme.face_size.get());
        let _ = writeln!(out, "  \"labelSize\": {},", target.theme.label_size.get());
        let _ = writeln!(out, "  \"titleSize\": {},", target.theme.title_size.get());
        let title = title(layout, target.theme);
        let _ = writeln!(
            out,
            "  \"title\": {},",
            title.as_ref().map_or("null".into(), painted)
        );
        let _ = writeln!(out, "  \"chrome\": {},", chrome(&target.theme.chrome));
        let (width, height) = layout.size();
        let _ = writeln!(out, "  \"width\": {},", width.get());
        let _ = writeln!(out, "  \"height\": {},", height.get());
        let _ = writeln!(out, "  \"lanes\": [{}],", lanes(layout, target.theme));
        let _ = writeln!(out, "  \"groups\": [{}],", groups(layout, target.theme));
        let _ = writeln!(out, "  \"nodes\": [{}],", nodes(layout, target.roles, target.theme));
        let _ = writeln!(out, "  \"edges\": [{}]", edges(layout, target.roles, target.theme));
        out.push_str("}\n");
        out.into_bytes()
    }
}

/// The ink the diagram's own furniture is drawn in.
fn chrome(chrome: &quad_theme::Chrome) -> String {
    format!(
        "{{\"lane\": \"{}\", \"page\": \"{}\", \"group\": \"{}\", \"rule\": {}, \
         \"dash\": {}}}",
        chrome.lane, chrome.page, chrome.group, chrome.rule_width, chrome.rule_dash
    )
}

/// The ink one thing is drawn in, resolved against the theme rather than left as a role's name.
///
/// A tool drawing this geometry draws the theme quadc was handed. Naming only the role would
/// leave it to keep a color table of its own, which is one more place for the house gray to
/// drift from the house gray.
fn ink(ink: &quad_theme::Ink) -> String {
    format!(
        "{{\"stroke\": \"{}\", \"fill\": \"{}\", \"text\": \"{}\", \"width\": {}, \
         \"dash\": {}, \"head\": {}, \"dashed\": {}}}",
        ink.stroke, ink.fill, ink.text, ink.stroke_width, ink.dash, ink.head_length, ink.dashed
    )
}

fn rect(r: PageRect) -> String {
    format!(
        "\"x\": {}, \"y\": {}, \"w\": {}, \"h\": {}",
        r.x.get(),
        r.y.get(),
        r.width.get(),
        r.height.get()
    )
}

fn lanes(layout: &Layout, theme: &quad_theme::Theme) -> String {
    join(layout.lanes.iter().map(|lane| {
        let line = caption(layout, theme, lane.label.as_ref(), lane.label_at, true);
        format!("{{{}, \"title\": {}}}", rect(lane.page), line.as_ref().map_or("null".into(), painted))
    }))
}

fn groups(layout: &Layout, theme: &quad_theme::Theme) -> String {
    join(layout.groups.iter().map(|group| {
        let line = caption(layout, theme, group.label.as_ref(), group.label_at, false);
        format!(
            "{{{}, \"label\": {}}}",
            rect(group.page),
            line.as_ref().map_or("null".into(), painted)
        )
    }))
}

fn nodes(layout: &Layout, roles: &RoleMap, theme: &quad_theme::Theme) -> String {
    let (size, leading) = (theme.face_size, theme.leading);
    join(layout.nodes.iter().enumerate().map(|(index, node)| {
        let role = roles.of_node(quad_model::NodeId(index as u32)).next();
        let name = role.map_or(String::new(), |r| escape(&r.name));
        let drawn = role.map_or(&theme.default_ink, |r| theme.ink(&r.name));
        format!(
            "\n    {{{}, \"shape\": \"{}\", \"outline\": {}, \"role\": \"{name}\", \
             \"ink\": {}, \"lines\": [{}]}}",
            rect(node.page),
            shape(node.shape),
            outline(&Outline::of(node.shape, node.page)),
            ink(drawn),
            join(node.lines.iter().zip(node.baselines(&layout.grid, size, leading)).map(
                |(line, baseline)| {
                    painted(&Painted {
                        run: &line.run,
                        left: quad_geom::Points(
                            layout.grid.to_points(node.page.center_x()).get()
                                - line.run.width.get() / 2,
                        ),
                        baseline,
                        size,
                        anchor: Anchor::Middle,
                    })
                }
            ))
        )
    }))
}

/// The circle a round self-loop is drawn on, where it has one.
fn turn(turn: quad_model::Turn) -> String {
    format!(
        "{{\"center\": {}, \"radius\": {}, \"clockwise\": {}}}",
        point(&turn.center),
        turn.radius.get(),
        turn.clockwise
    )
}

fn edges(layout: &Layout, roles: &RoleMap, theme: &quad_theme::Theme) -> String {
    join(layout.edges.iter().enumerate().map(|(index, edge)| {
        let role = roles.of_edge(quad_model::EdgeId(index as u32)).next();
        let name = role.map_or(String::new(), |r| escape(&r.name));
        let drawn = role.map_or(&theme.default_ink, |r| theme.ink(&r.name));
        format!(
            "\n    {{\"points\": [{}], \"turn\": {}, \"heads\": [{}], \"dashed\": {}, \
             \"free\": {}, \"bothWays\": {}, \"labelLine\": {}, \"labelAt\": {}, \
             \"role\": \"{name}\", \"ink\": {}}}",
            join(edge.points.iter().map(point)),
            edge.turn.map_or("null".into(), turn),
            join(
                arrow_heads(edge, &layout.grid, drawn.head_length)
                    .iter()
                    .map(|head| {
                        format!(
                            "[{}]",
                            join(head.iter().map(|(x, y)| format!("[{}, {}]", x.get(), y.get())))
                        )
                    })
            ),
            edge.dashed,
            edge.free,
            edge.both_ways,
            edge_label(layout, theme, edge).as_ref().map_or("null".into(), painted),
            edge.label_at.as_ref().map_or("null".into(), point),
            ink(drawn)
        )
    }))
}

/// The line the shape is drawn along, so a tool drawing this geometry draws quad's outline
/// rather than working out its own and putting a port beside the shape instead of on it.
fn outline(outline: &Outline) -> String {
    let corners = join(outline.corners().iter().map(point));
    match outline {
        Outline::Rect(_) => format!("{{\"kind\": \"rect\", \"points\": [{corners}]}}"),
        Outline::Stadium { rect, radius } => format!(
            "{{\"kind\": \"stadium\", {}, \"radius\": {}}}",
            self::rect(*rect),
            radius.get()
        ),
        Outline::Polygon(_) => format!("{{\"kind\": \"polygon\", \"points\": [{corners}]}}"),
    }
}

/// A measured run of text: what it says, how wide it came out, where it starts, the baseline it
/// sits on, and where each of its characters goes from there.
fn painted(line: &Painted<'_>) -> String {
    format!(
        "{{\"text\": \"{}\", \"width\": {}, \"left\": {}, \"baseline\": {}, \
         \"offsets\": [{}]}}",
        escape(&line.run.text),
        line.run.width.get(),
        line.left.get(),
        line.baseline.get(),
        join(line.run.offsets.iter().map(|o| o.get().to_string()))
    )
}

fn point(p: &PagePoint) -> String {
    format!("[{}, {}]", p.x.get(), p.y.get())
}

fn shape(shape: Shape) -> &'static str {
    match shape {
        Shape::Box => "box",
        Shape::Choice => "choice",
        Shape::End => "end",
        Shape::Io => "io",
        Shape::Mark => "mark",
        Shape::Note => "note",
    }
}

fn join(parts: impl Iterator<Item = String>) -> String {
    parts.collect::<Vec<_>>().join(", ")
}

/// Escapes the characters JSON forbids in a string.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(source: &str) -> String {
        crate::tests_support::text_of(&Json, source)
    }

    #[test]
    fn the_output_parses_as_json() {
        // A whole-document check without a parser: braces and brackets must balance and the
        // document must open and close exactly once.
        let out = json("box a \"A\"\nbox b \"B\"\na -> b");
        let balance = |open: char, close: char| {
            let mut depth = 0i32;
            let mut lowest = 0i32;
            for c in out.chars() {
                if c == open {
                    depth += 1;
                }
                if c == close {
                    depth -= 1;
                    lowest = lowest.min(depth);
                }
            }
            (depth, lowest)
        };
        assert_eq!(balance('{', '}'), (0, 0));
        assert_eq!(balance('[', ']'), (0, 0));
        assert!(out.starts_with('{') && out.trim_end().ends_with('}'));
    }

    #[test]
    fn it_carries_the_geometry_rather_than_a_drawing() {
        let out = json("box a \"A\"\nbox b \"B\"\na -> b");
        assert!(out.contains("\"nodes\""));
        assert!(out.contains("\"edges\""));
        assert!(out.contains("\"points\""));
        assert!(out.contains("\"unit\": 4000"), "the grid unit travels with it");
    }

    /// The book draws its own pages from this geometry and sets the name from `titleSize`, so a
    /// key that stopped travelling would be a page drawn at the wrong size rather than an error.
    #[test]
    fn a_named_diagram_carries_its_name_and_the_size_it_is_set_at() {
        let out = json("diagram \"Named\"\nbox a \"A\"");
        assert!(out.contains("\"titleSize\": 13500"), "{out}");
        assert!(out.contains("\"title\": {\"text\": \"Named\""), "{out}");

        let bare = json("box a \"A\"");
        assert!(bare.contains("\"title\": null"), "and an unnamed one carries none: {bare}");
    }

    #[test]
    fn an_edge_carries_the_head_it_is_drawn_with() {
        // The head is the compiler's, so a tool drawing this geometry cannot invent one of its
        // own size.
        let out = json("box a \"A\"\nbox b \"B\"\na -> b");
        assert!(out.contains("\"heads\": [[["), "{out}");
    }

    #[test]
    fn a_label_carries_the_offsets_it_was_measured_at() {
        let out = json("box a \"Hi\"");
        assert!(out.contains("\"text\": \"Hi\""));
        assert!(out.contains("\"offsets\": [0,"), "so a tool paints where quad measured");
    }

    #[test]
    fn a_role_is_named_so_a_tool_can_ink_it() {
        assert!(json("box a \"A\"\nrole error { a }").contains("\"role\": \"error\""));
        assert!(json("box a \"A\"").contains("\"role\": \"\""));
    }

    #[test]
    fn quotes_and_backslashes_are_escaped() {
        let out = json(r#"box a "say \"hi\"""#);
        assert!(out.contains(r#"say \"hi\""#), "{out}");
    }

    #[test]
    fn every_shape_is_named() {
        for kind in ["box", "choice", "end", "io", "mark", "note"] {
            assert!(json(&format!("{kind} a \"A\"")).contains(&format!("\"shape\": \"{kind}\"")));
        }
    }

    #[test]
    fn an_edge_label_travels_with_the_place_it_goes() {
        let out = json("box a \"A\"\nbox b \"B\"\nbox c \"C\"\na -> b : yes\na -> c");
        assert!(out.contains("\"text\": \"yes\""), "{out}");
        assert!(out.contains("\"labelAt\": ["), "{out}");
        assert!(out.contains("\"labelLine\": null"), "an unlabeled edge says so");
    }

    #[test]
    fn emitting_twice_gives_the_same_bytes() {
        assert_eq!(json("a -> b -> c"), json("a -> b -> c"));
    }
}
