//! The one walk over a finished diagram that every backend follows.
//!
//! Section 8.2 says the backends are the same walk over the same structure, and this is that
//! walk: what is drawn, in what order, and where. A backend says how to make each mark and never
//! what to make or where, so two of them cannot disagree about a diagram.
//!
//! Geometry arrives in whole grid units, the integers layout decided; text arrives in points,
//! because a baseline and a type size are lengths rather than grid positions. A backend that
//! works in something coarser than either rounds at its own edge, downstream of every invariant.

use crate::backend::Target;
use quad_geom::{Grid, PagePoint, PageRect, Points};
use quad_model::{creases, EdgeId, Layout, NodeId, Outline, Path, RoutedEdge, Turn};
use quad_theme::{Color, Ink, ShapedRun, Theme};

/// The marks a diagram is made of.
pub trait Painter {
    /// The band behind one lane, in the color the theme gives it.
    fn panel(&mut self, rect: PageRect, fill: Color);

    /// The rule round one group: its color, how wide it is drawn and how long each dash.
    fn region(&mut self, rect: PageRect, ink: Color, width: Points, dash: Points);

    /// A node's drawn edge.
    fn shape(&mut self, outline: &Outline, ink: &Ink);

    /// One line of a node's label.
    fn text(&mut self, line: &Painted<'_>, ink: &Ink);

    /// One line of the diagram: an edge's route, or the fold on a note.
    ///
    /// A backend with no curve of its own draws [`Path::corners`], which is the same shape at
    /// every tightness.
    fn route(&mut self, path: &Path, ink: &Ink, dashed: bool);

    /// One edge's route where it is an arc of a circle: the circle, and the two ends on it.
    ///
    /// The default draws the corners themselves, for a backend with no curve of its own. Every
    /// quarter point of the arc is one of them, so that default keeps the route's extent and its
    /// two ends exactly.
    fn arc(&mut self, turn: Turn, points: &[PagePoint], ink: &Ink, dashed: bool) {
        let _ = turn;
        self.route(&Path::straight(points), ink, dashed);
    }

    /// The head at the end of a route: the triangle to fill, in page points.
    fn head(&mut self, corners: [(Points, Points); 3], ink: &Ink);

    /// Text set on a panel of `behind`, so the line or rule under it does not read through. An
    /// edge's label and a group's are both drawn this way.
    fn text_on_panel(&mut self, line: &Painted<'_>, ink: &Ink, behind: Color);
}

/// The point on a run a backend keeps fixed. A backend that hands the string to a text engine
/// gets that engine's width, so a centered run must be handed its middle rather than its left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anchor {
    /// The run starts here.
    Start,
    /// The run is centered here.
    Middle,
}

/// A run of text, and where it goes.
pub struct Painted<'a> {
    pub run: &'a ShapedRun,
    /// The left edge of the run, in page points.
    pub left: Points,
    /// The baseline it sits on, in page points.
    pub baseline: Points,
    pub size: Points,
    /// The point on the run that [`Painted::anchor_at`] reports.
    pub anchor: Anchor,
}

impl Painted<'_> {
    pub fn text(&self) -> &str {
        &self.run.text
    }

    /// The point the run is anchored to, in page points: its left edge, or its middle.
    pub fn anchor_at(&self) -> Points {
        match self.anchor {
            Anchor::Start => self.left,
            Anchor::Middle => Points(self.left.get() + self.run.width.get() / 2),
        }
    }

    /// Each character, the glyph the face draws it with, and where its own left edge sits.
    pub fn characters(&self) -> impl Iterator<Item = (char, u16, Points)> + '_ {
        self.run.text.chars().enumerate().map(move |(index, character)| {
            let offset = self.run.offsets.get(index).copied().unwrap_or(Points::ZERO);
            let glyph = self.run.glyphs.get(index).copied().unwrap_or(0);
            (character, glyph, Points(self.left.get() + offset.get()))
        })
    }
}

/// Walks the diagram, handing each mark to the painter in drawing order.
///
/// Lanes and groups first, then routes, then nodes over them, so a node's fill hides the stub of
/// a route that ends on it.
pub fn walk(target: &Target<'_>, painter: &mut impl Painter) {
    let layout = target.verified.layout();
    let theme = target.theme;

    // Bands alternate between the shade the theme names and the page itself.
    let annotation = |ink: Color| Ink { text: ink, ..theme.default_ink.clone() };

    for (index, lane) in layout.lanes.iter().enumerate() {
        let fill = if index % 2 == 0 { theme.style.lane } else { theme.style.page };
        painter.panel(lane.page, fill);
        // A lane's title stands in the band reserved at the head of the diagram, where no rule
        // runs under it, so it is set like any other run of text rather than on a panel of its own.
        if let Some(line) = caption(layout, theme, lane.label.as_ref(), lane.label_at, true) {
            painter.text(&line, &annotation(theme.style.group));
        }
    }
    for group in &layout.groups {
        painter.region(
            group.page,
            theme.style.group,
            Points(theme.style.rule_width),
            Points(theme.style.rule_dash),
        );
        // The label sits on the rule itself, on a panel of the page, so the rule does not strike
        // through it and the region needs no room set aside for it.
        if let Some(line) = caption(layout, theme, group.label.as_ref(), group.label_at, false) {
            painter.text_on_panel(&line, &annotation(theme.style.group), theme.style.page);
        }
    }

    // The name takes the default ink: a role names nodes, edges and groups, never the diagram.
    if let Some(line) = title(layout, theme) {
        painter.text(&line, &theme.default_ink);
    }

    for (index, edge) in layout.edges.iter().enumerate() {
        let ink = target
            .roles
            .of_edge(EdgeId(index as u32))
            .next()
            .map_or(&theme.default_ink, |role| theme.ink(&role.name))
            .clone();
        let dashed = edge.dashed || ink.dashed;
        match edge.turn {
            // A loop drawn on a circle is already round, so the share a theme names eases every
            // other corner on the page and not this one.
            Some(turn) => painter.arc(turn, &edge.points, &ink, dashed),
            None => {
                painter.route(&Path::of(&edge.points, theme.style.corners), &ink, dashed);
            }
        }
        for head in arrow_heads(edge, &layout.grid, ink.head_length) {
            painter.head(head, &ink);
        }
        if let Some(line) = edge_label(layout, theme, edge) {
            painter.text(&line, &ink);
        }
    }

    for (index, node) in layout.nodes.iter().enumerate() {
        let ink = target
            .roles
            .of_node(NodeId(index as u32))
            .next()
            .map_or(&theme.default_ink, |role| theme.ink(&role.name))
            .clone();
        painter.shape(&Outline::of(node.shape, node.page), &ink);
        // A note's fold is drawn over its fill, from the same corner the outline turned back.
        for crease in creases(node.shape, node.page) {
            painter.route(&Path::straight(&crease), &ink, false);
        }

        let center = layout.grid.to_points(node.page.center_x());
        for (line, baseline) in node
            .lines
            .iter()
            .zip(node.baselines(&layout.grid, theme.face_size, theme.leading))
        {
            painter.text(
                &Painted {
                    run: &line.run,
                    left: Points(center.get() - line.run.width.get() / 2),
                    baseline,
                    size: theme.face_size,
                    anchor: Anchor::Middle,
                },
                &ink,
            );
        }
    }
}

/// The heads a route carries: one at the target, and one at the source too where the author
/// wrote the arrow both ways.
///
/// Each is the triangle to fill, in page points, set back along the route's own heading. Every
/// backend and the JSON output take the head from here, so none of them works out a size of its
/// own.
pub fn arrow_heads(
    edge: &RoutedEdge,
    grid: &Grid,
    length: i32,
) -> Vec<[(Points, Points); 3]> {
    let mut ends = Vec::new();
    if edge.points.len() >= 2 {
        let last = edge.points.len() - 1;
        // A head's tip sits on the node and its base stands back along the route, so the head
        // points into the node it touches. Each end names its own neighbor, so for a route drawn
        // straight the head a `<->` carries at the start already points the other way.
        ends.push((edge.points[last], edge.points[last - 1], 1));
        if edge.both_ways {
            ends.push((edge.points[0], edge.points[1], -1));
        }
    }
    ends.into_iter()
        // An end whose two points meet names no direction to stand a head back along, so there
        // is no head there to draw. A free `~>` edge on one node routes to just such a point.
        .filter(|(tip, before, _)| tip != before)
        .map(|(tip, before, sense)| {
            let (dx, dy) = match edge.turn {
                // A curved route's last two corners are a quarter turn apart, so the head points
                // along the circle's tangent rather than the line between them. The tangent reads
                // the way the route travels wherever it is asked, so the start of a `<->` takes
                // it turned round — which is what `sense` carries, and only here.
                Some(turn) => {
                    let (dx, dy) = turn.tangent_at(tip);
                    (dx * sense, dy * sense)
                }
                None => ((tip.x - before.x).get(), (tip.y - before.y).get()),
            };
            let (x, y) = (grid.to_points(tip.x), grid.to_points(tip.y));
            triangle((x, y), (dx, dy), length)
        })
        .collect()
}

/// The triangle for one head: the tip, then the two corners of its base.
///
/// `heading` is the direction the route travels there, of any magnitude: only where it points is
/// read. Both components are read together, because the sign of each on its own names eight
/// directions and none between them, and on a diagonal stands √2 long — which draws a head √2 too
/// long with its base across a coordinate rather than across the line.
///
/// The base stands `length` back along the heading and reaches `WIDTH` hundredths of that either
/// side of it, square to it, so a head is the same size and shape whichever way its line runs.
/// The heading is measured in thousandths of a unit before [`quad_geom::isqrt`] takes its length,
/// because a route one unit across and one along would otherwise give 1 where √2 is wanted.
fn triangle(tip: (Points, Points), heading: (i32, i32), length: i32) -> [(Points, Points); 3] {
    /// Thousandths of a unit, so a short heading keeps its direction through the square root.
    const FINE: i64 = 1_000;
    /// Half the base, in hundredths of the length: a head is nine tenths as wide as it is long.
    const WIDTH: i64 = 45;

    /// The longest either component may be scaled to: half the largest root an `i64` holds the
    /// square of, so the two squares still add inside one. A heading past it is shrunk rather
    /// than refused, because only its direction is read and shrinking keeps that.
    const WIDEST: i64 = quad_geom::LARGEST_ROOT / 2;

    let longest = i64::from(heading.0).abs().max(i64::from(heading.1).abs()) * FINE;
    let shrink = (longest / WIDEST) + 1;
    let (dx, dy) = (i64::from(heading.0) * FINE / shrink, i64::from(heading.1) * FINE / shrink);
    // `arrow_heads` drops an end with no direction and a circle's radius is never nothing, so a
    // heading of nothing does not arise; the floor is here because a divisor may not be zero.
    let reach = quad_geom::isqrt(dx * dx + dy * dy).max(1);
    let (half, long) = (i64::from(length) * WIDTH / 100, i64::from(length));
    // Back along the heading, then square to it. Both corners are taken from the same turned
    // heading, positive first, so every head winds the same way whichever way its line runs.
    let corner = |across: i64| {
        let place = |at: i32, by: i64| {
            let placed = i64::from(at) - by / reach;
            Points(placed.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
        };
        (
            place(tip.0.get(), long * dx + across * dy),
            place(tip.1.get(), long * dy - across * dx),
        )
    };
    [tip, corner(half), corner(-half)]
}

/// The diagram's own name, and where it goes: in the band at the head of the page, set about the
/// point [`Layout::title_at`] carries.
///
/// That point is the top of the line the name is set on, so the baseline is one size below it.
/// Every backend reads this rather than working the placement out again, so two of them cannot
/// disagree over where a rounding fell.
pub fn title<'a>(layout: &'a Layout, theme: &Theme) -> Option<Painted<'a>> {
    let (run, at) = (layout.title.as_ref()?, layout.title_at?);
    Some(Painted {
        run,
        left: layout.grid.to_points(at.x),
        baseline: Points(layout.grid.to_points(at.y).get() + theme.title_size.get()),
        size: theme.title_size,
        anchor: Anchor::Middle,
    })
}

/// A caption, and where it goes.
///
/// `centered` places the run about the point rather than starting from it, which is what a lane's
/// title wants and a group's label does not: one names the band it sits over, the other sits at
/// the corner of the rule it belongs to.
pub fn caption<'a>(
    layout: &Layout,
    theme: &Theme,
    run: Option<&'a ShapedRun>,
    at: Option<PagePoint>,
    centered: bool,
) -> Option<Painted<'a>> {
    let (run, at) = (run?, at?);
    let size = theme.label_size;
    let x = layout.grid.to_points(at.x);
    let left = if centered { Points(x.get() - run.width.get() / 2) } else { x };
    // A title sits on the grid line it names; a label sits on the rule it belongs to, so it is
    // dropped by the same fraction of its size an edge label is.
    let baseline = layout.grid.to_points(at.y);
    let baseline = if centered { baseline } else { Points(baseline.get() + size.get() * 7 / 20) };
    let anchor = if centered { Anchor::Middle } else { Anchor::Start };
    Some(Painted { run, left, baseline, size, anchor })
}

/// An edge's label, and where it goes: in the band the route reserved for it, set four fifths of
/// the diagram's size so it reads as an annotation on the line rather than as another node.
pub fn edge_label<'a>(
    layout: &Layout,
    theme: &Theme,
    edge: &'a RoutedEdge,
) -> Option<Painted<'a>> {
    let (run, at) = (edge.label.as_ref()?, edge.label_at?);
    let size = theme.label_size;
    // `at` is the left edge of the label and the middle of its line, which is where layout put
    // it: beside the run rather than across it, so the line under it is never broken.
    Some(Painted {
        run,
        left: layout.grid.to_points(at.x),
        baseline: Points(layout.grid.to_points(at.y).get() + size.get() / 3),
        size,
        anchor: Anchor::Start,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_support::compile;

    /// `Layout::title_at` is the top of the line the name is set on, where every other placed run
    /// carries its baseline. This is the one place that turns the one into the other, so a
    /// backend reading `title_at` the way it reads a lane's `label_at` would set the name a whole
    /// size too high and nothing but a golden would notice.
    #[test]
    fn the_name_sits_a_size_below_the_top_of_its_line_rather_than_on_it() {
        let theme = Theme::default();
        let (verified, _) = compile("diagram \"Named\"\nbox a\nbox b\na -> b");
        let layout = verified.layout();
        let at = layout.title_at.expect("the diagram is named");
        let painted = title(layout, &theme).expect("the diagram is named");
        assert_eq!(
            painted.baseline.get() - layout.grid.to_points(at.y).get(),
            theme.title_size.get(),
        );
        assert_eq!(painted.size, theme.title_size, "and the name is set at the title size");
    }

    /// A head is drawn back along the line it ends, whatever direction that line runs.
    ///
    /// Taking the direction from the sign of each axis on its own names eight directions and
    /// none between them: on a diagonal it stands √2 long, so the head comes out that much too
    /// long with its base across a coordinate rather than across the line.
    ///
    /// Measured in whole thousandths of a point, the way the rest of this compiler measures. The
    /// head's length is the one quantity a square root rounds, so it is held to a band; the two
    /// angles are cross and dot products, which are exact.
    #[test]
    fn a_head_is_its_own_length_and_square_to_the_line_it_ends() {
        // `isqrt` floors, and each corner is then placed by its own division, so a head stands
        // within `length / reach + 2` thousandths of a point of what was asked. For this theme's
        // head that is under 8; a larger one would want a band that scales with it.
        const SLACK: i64 = 8;

        let (verified, _) =
            compile("box a \"Alpha\"\nbox b \"Beta\"\nbox c \"Gamma\"\na -> b\na ~> c");
        let layout = verified.layout();
        let length = i64::from(Theme::default().default_ink.head_length);
        let mut seen = 0;
        for edge in &layout.edges {
            let last = edge.points.len() - 1;
            let run = (
                i64::from((edge.points[last].x - edge.points[last - 1].x).get()),
                i64::from((edge.points[last].y - edge.points[last - 1].y).get()),
            );
            for head in arrow_heads(edge, &layout.grid, length as i32) {
                seen += 1;
                let (x, y) = axis(&head);
                let (x, y) = (i64::from(x), i64::from(y));
                let stands = x * x + y * y;
                assert!(
                    (stands - length * length).abs() <= 2 * length * SLACK,
                    "a head stands {stands} squared where the theme asks for {length}"
                );
                // Each corner is placed by its own division, so both are within a thousandth of
                // where the line wants them, and a product against the run carries that through.
                let rounding = 2 * (run.0.abs() + run.1.abs());
                // Along its own line: nothing of it lies across the run, and it points forward.
                assert!(
                    (x * run.1 - y * run.0).abs() <= rounding,
                    "a head leans off its own line"
                );
                assert!(x * run.0 + y * run.1 > 0, "a head points back down its own line");
                // Square to it: nothing of the base lies along the run.
                let across = (
                    i64::from(head[2].0.get() - head[1].0.get()),
                    i64::from(head[2].1.get() - head[1].1.get()),
                );
                assert!(
                    (across.0 * run.0 + across.1 * run.1).abs() <= rounding,
                    "a head's base is not square to its line"
                );
                // The width is otherwise held by the pinned figures alone, so re-blessing one
                // would lose it.
                let base = across.0 * across.0 + across.1 * across.1;
                let wanted = length * 90 / 100;
                assert!(
                    (base - wanted * wanted).abs() <= 2 * wanted * SLACK,
                    "a head's base stands {base} squared where {wanted} was asked"
                );
            }
        }
        assert_eq!(seen, 2, "one head on each arrow");
    }

    fn grid_at(layout: &Layout, at: quad_geom::Units) -> i32 {
        layout.grid.to_points(at).get()
    }

    /// The tip of a head less the middle of its base: its length, and the way it points.
    fn axis(head: &[(Points, Points); 3]) -> (i32, i32) {
        (
            head[0].0.get() - (head[1].0.get() + head[2].0.get()) / 2,
            head[0].1.get() - (head[1].1.get() + head[2].1.get()) / 2,
        )
    }

    /// A head points into the node it touches, at both ends of an arrow written both ways.
    ///
    /// Each end names its own neighbor on the route, so the direction is already turned round at
    /// the start. Turning it again puts the triangle inside the node it started from, where that
    /// node's own fill paints over it.
    #[test]
    fn each_head_of_an_arrow_both_ways_points_into_the_node_it_touches() {
        let (verified, _) = compile("box a \"Alpha\"\nbox b \"Beta\"\na <-> b");
        let layout = verified.layout();
        let edge = &layout.edges[0];
        assert!(edge.both_ways, "the source asks for a head at each end");
        let length = Theme::default().default_ink.head_length;
        let heads = arrow_heads(edge, &layout.grid, length);
        assert_eq!(heads.len(), 2, "one head at each end");
        let (first, second) = (axis(&heads[0]), axis(&heads[1]));
        assert_eq!(first, (0, length), "the head that ends the route points along it");
        assert_eq!(second, (0, -length), "and the one at its start points back out");
    }

    /// A route that ends where it began draws no head.
    ///
    /// `~>` releases an edge from I5, and a free edge on one node routes to a single point. There
    /// is no run there to stand a head back along, so leaving the head out is what this owes —
    /// rather than stopping the compiler, or filling a triangle of no area that every backend
    /// then writes out.
    #[test]
    fn a_route_that_ends_where_it_began_draws_no_head() {
        let (verified, _) =
            compile("box a \"Alpha\"\nmark b \"Beta\"\na -> c\nb <-> a\na ~> b\nb ~> b");
        let layout = verified.layout();
        let length = Theme::default().default_ink.head_length;
        let mut met = false;
        for edge in &layout.edges {
            met |= edge.points.windows(2).any(|pair| pair[0] == pair[1]);
            for head in arrow_heads(edge, &layout.grid, length) {
                assert_ne!(axis(&head), (0, 0), "a head of no size was drawn at {:?}", head[0]);
            }
        }
        assert!(met, "this source is here because one of its routes ends where it began");
    }

    /// A heading no square fits draws a head rather than stopping the compiler.
    ///
    /// Only the direction of a heading is read, so one too long to square is shrunk until it can
    /// be. A theme may set a grid whose ranks stand millions of units apart, and `head` is a
    /// length rather than a count, so nothing upstream bounds how far apart a route's last two
    /// points can be.
    #[test]
    fn a_heading_too_long_to_square_still_draws_a_head() {
        let length = Theme::default().default_ink.head_length;
        let far = i32::MAX / 2;
        for heading in [(far, 0), (0, far), (far, far), (far, 1), (i32::MIN, 7)] {
            let head = triangle((Points(0), Points(0)), heading, length);
            let (x, y) = axis(&head);
            let stands = i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y);
            let asked = i64::from(length) * i64::from(length);
            assert!(
                (stands - asked).abs() <= 2 * i64::from(length) * 8,
                "a head on {heading:?} stands {stands} squared where {asked} was asked"
            );
        }
    }

    /// A round self-loop takes its direction from the circle, which is the one place the head
    /// turns the direction round itself rather than reading its own end of the route.
    #[test]
    fn a_round_loop_both_ways_points_each_head_into_the_side_it_meets() {
        let theme = crate::tests_support::round();
        let (verified, _) = crate::tests_support::compile_with("box w \"Work\"\nw <-> w", &theme);
        let layout = verified.layout();
        let edge = &layout.edges[0];
        assert!(edge.turn.is_some(), "this theme draws a loop on a circle");
        let length = theme.default_ink.head_length;
        let heads = arrow_heads(edge, &layout.grid, length);
        assert_eq!(heads.len(), 2, "one head at each end");
        assert_ne!(axis(&heads[0]), axis(&heads[1]), "the two ends meet different sides");
        let drawn = layout.nodes[0].page;
        let (left, right) = (grid_at(layout, drawn.x), grid_at(layout, drawn.right()));
        let (top, bottom) = (grid_at(layout, drawn.y), grid_at(layout, drawn.bottom()));
        for (at, head) in heads.iter().enumerate() {
            let (x, y) = axis(head);
            assert_eq!(x.abs() + y.abs(), length, "head {at} stands {x},{y}");
            assert!(x == 0 || y == 0, "head {at} leaves a side square to it");
            // Turned the other way the triangle lies inside the box, under its own fill.
            let base = (head[0].0.get() - x, head[0].1.get() - y);
            assert!(
                base.0 <= left || base.0 >= right || base.1 <= top || base.1 >= bottom,
                "head {at}'s base at {base:?} stands inside the box it touches"
            );
        }
    }

    #[test]
    fn a_diagram_that_does_not_name_itself_paints_no_name() {
        let (verified, _) = compile("box a\nbox b\na -> b");
        assert!(title(verified.layout(), &Theme::default()).is_none());
    }
}
