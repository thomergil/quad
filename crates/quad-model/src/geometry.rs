//! The finished geometry.
//!
//! This lives beside the document rather than inside the layout crate so that the invariant
//! checks can read it without depending on the code that produced it. A checker sharing a
//! helper with its subject cannot fail, and the crate boundary is what keeps them apart.

use crate::document::{EdgeId, GroupId, KindId, LaneId, NodeId};
use crate::turn::Turn;
use quad_geom::{AxisExtent, AxisRect, Flow, Grid, PagePoint, PageRect, Points, Side, Units};
use quad_syntax::{Shape, Span};
use quad_theme::ShapedRun;

/// One line of a label, carrying the measurement a backend paints from.
///
/// The run holds where every character sits, so a backend places the text exactly where it was
/// measured rather than measuring it again with a different engine (section 8.2).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TextLine {
    pub run: ShapedRun,
    /// The run's width rounded up to whole grid units, which is what the fit was judged on.
    pub width: Units,
}

impl TextLine {
    pub fn text(&self) -> &str {
        &self.run.text
    }
}

/// The thing an edge's end stands on: a node, or the region drawn round a group.
///
/// A group is placed as one unit (section 5.4), so an edge naming one is about the region and
/// ends on its rule rather than reaching past it for a node the author did not name.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Attached {
    Node(NodeId),
    Group(GroupId),
}

/// The place an edge meets what it names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Port {
    pub on: Attached,
    pub side: Side,
    pub placed: Placement,
    pub at: PagePoint,
}

/// The way a port's position along its side was decided.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placement {
    /// Slot `at` of `of` on the side's lattice, counting from the low end (section 4.3).
    Slot { at: usize, of: usize },
    /// By the circle the edge is drawn on rather than by the lattice. A round self-loop arrives
    /// where its circle meets the side, and that point is the circle's to name: no lattice on the
    /// side can also be made to fall there.
    OnACurve,
}

impl Port {
    /// The slot of the side's lattice this port took, and how many share it. A port the curve
    /// placed is on no lattice, so it counts as the only one of one.
    pub fn index(&self) -> usize {
        match self.placed {
            Placement::Slot { at, .. } => at,
            Placement::OnACurve => 0,
        }
    }

    pub fn shares(&self) -> usize {
        match self.placed {
            Placement::Slot { of, .. } => of,
            Placement::OnACurve => 1,
        }
    }
}

impl PlacedNode {
    /// The baseline each line of the label sits on, in page points.
    ///
    /// The block of lines is centered on the cell, at the leading the theme sets, and then dropped
    /// by whatever its shape asks for. This is the rule for every backend: two of them working it
    /// out separately is how a label came to sit a fraction lower in one drawing than in another.
    pub fn baselines(&self, grid: &Grid, size: Points, leading: Points) -> Vec<Points> {
        let count = self.lines.len() as i32;
        let height = grid.to_points(self.page.height).get();
        let drop = height * self.shape.label_drop_percent() / 100;
        let first = Points(
            grid.to_points(self.page.center_y()).get() + drop - leading.get() * (count - 1) / 2
                + size.get() / 3,
        );
        (0..count).map(|index| Points(first.get() + leading.get() * index)).collect()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlacedNode {
    pub kind: KindId,
    pub shape: Shape,
    pub rect: AxisRect,
    pub page: PageRect,
    pub lines: Vec<TextLine>,
    /// Set where a `covers` statement fixed this node's extent, which is I2's one exception.
    pub covers: Option<Span>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RoutedEdge {
    /// The corners of the route, first point on the source node, last on the target.
    pub points: Vec<PagePoint>,
    /// The circle a round self-loop is drawn on. Where it is set the corners are the circle's
    /// quarter points, so a backend with no curve of its own draws those instead.
    pub turn: Option<Turn>,
    pub from: Port,
    pub to: Port,
    /// The edge's label as it was measured, and where it sits in the reserved band of the gutter
    /// it runs through.
    pub label: Option<quad_theme::ShapedRun>,
    pub label_at: Option<PagePoint>,
    /// True where the author wrote `~>` and released this edge from I5.
    pub free: bool,
    /// True where the author wrote `-->`, which a backend draws as a dashed line.
    pub dashed: bool,
    /// True where the author wrote `<->`, so the route carries a head at both ends.
    pub both_ways: bool,
}

impl RoutedEdge {
    /// The number of corners in the route, which `quadc lint` reports.
    pub fn bends(&self) -> usize {
        self.points.len().saturating_sub(2)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlacedLane {
    pub lane: LaneId,
    /// The band's title, and the baseline it sits on in the band reserved at the head of the
    /// diagram (section 4.4).
    pub label: Option<quad_theme::ShapedRun>,
    pub label_at: Option<PagePoint>,
    /// The band's own tracks: where it starts, and how many it was given. Carried rather than
    /// inferred from where the next band starts, so a check of one can fail.
    pub first_track: i32,
    pub tracks: i32,
    /// The nodes the band holds, a named group's members included. I9 is a statement about what
    /// the band contains, so the band and its membership travel together.
    pub members: Vec<NodeId>,
    pub page: PageRect,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlacedGroup {
    pub group: GroupId,
    /// The region's label, and where it sits on the rule drawn round it.
    pub label: Option<quad_theme::ShapedRun>,
    pub label_at: Option<PagePoint>,
    /// Every node the group holds, its nested groups' members included. I11 is a statement about
    /// what the region encloses, so the region and its membership travel together.
    pub members: Vec<NodeId>,
    pub page: PageRect,
}

/// The reason each node landed where it did, which is what `quadc why` prints.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Provenance {
    /// One entry per node: the statement that fixed its rank, where a statement did.
    pub rank: Vec<Option<Reason>>,
    /// One entry per node: the statement that fixed its track, where a statement did.
    pub track: Vec<Option<Reason>>,
}

/// A placement decision, named the way a person would ask about it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Reason {
    pub statement: &'static str,
    pub span: Span,
}

/// The counts `quadc lint` leads with (section 5.6).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Metrics {
    pub crossings: usize,
    /// Pairs of runs lying on one line, which a reader sees as one run rather than two.
    pub shared_runs: usize,
    pub bends: usize,
    pub size_classes: usize,
    pub unreachable_nodes: usize,
    /// Edges between two nodes an `along` put on one track that did not come out straight, which
    /// each of these is a promise the diagram could not keep.
    pub bent_aligned_edges: usize,
    /// Ranks holding a different number of nodes from the rank before, which is what makes a
    /// diagram read as lumpy rather than as a sequence.
    pub uneven_ranks: usize,
    /// Edges reaching past the next rank, which a reader has to follow rather than glance at.
    pub long_edges: usize,
}

/// A laid-out diagram, in whole grid units throughout.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layout {
    pub grid: Grid,
    pub flow: Flow,
    pub extent: AxisExtent,
    /// The room around the track grid on every side.
    ///
    /// A channel outside the last track is as much part of the drawing as a box, so the page is
    /// the grid with room around it for the ones the routes used. The margin is one number for
    /// the whole diagram rather than a nudge on the side that needed it, which is the only
    /// freedom section 4.5 allows.
    pub margin: PagePoint,
    /// One entry per node, in `Document::nodes` order.
    pub nodes: Vec<PlacedNode>,
    /// One entry per edge, in `Document::edges` order.
    pub edges: Vec<RoutedEdge>,
    pub lanes: Vec<PlacedLane>,
    pub groups: Vec<PlacedGroup>,
    /// The diagram's own name, as `diagram "…"` gave it, and `None` for one that did not name
    /// itself.
    pub title: Option<quad_theme::ShapedRun>,
    /// The top of the line the title is set on, rather than its baseline.
    ///
    /// The baseline falls between two grid lines, so a whole-unit point can only be the line's
    /// top; rounding the baseline to a grid line would move the name off the band sized for it.
    /// Every backend reads this, and `quad_emit::scene::title` is the one place that turns it
    /// into a baseline.
    pub title_at: Option<PagePoint>,
    /// The height of the band at the head of the page that the title sits in, and zero for a
    /// diagram that does not name itself.
    ///
    /// The band is on the page's vertical axis whatever the flow, because a name reads at the top
    /// of a sheet. Nothing else is drawn in it, which is I12.
    pub title_band: Units,
    pub provenance: Provenance,
    pub metrics: Metrics,
}

impl Layout {
    pub fn node(&self, id: NodeId) -> &PlacedNode {
        &self.nodes[id.index()]
    }

    /// The region drawn round a group, by the group it is drawn for.
    pub fn region(&self, id: GroupId) -> &PlacedGroup {
        self.groups.iter().find(|placed| placed.group == id).expect("every group is placed")
    }

    /// The rectangle a port stands on the side of.
    pub fn under(&self, port: &Port) -> PageRect {
        match port.on {
            Attached::Node(id) => self.node(id).page,
            Attached::Group(id) => self.region(id).page,
        }
    }

    pub fn edge(&self, id: EdgeId) -> &RoutedEdge {
        &self.edges[id.index()]
    }

    /// The place the track grid sits on the page: under the margin, and under the band the
    /// title sits in.
    pub fn origin(&self) -> PagePoint {
        PagePoint { x: self.margin.x, y: self.margin.y + self.title_band }
    }

    /// The page size, in units: the track grid, the margin on each side of it, and the band the
    /// title sits in at the top.
    pub fn size(&self) -> (Units, Units) {
        let (width, height) = self.flow.page_size(&self.grid, self.extent);
        (width + self.margin.x * 2, height + self.margin.y * 2 + self.title_band)
    }

    /// The place a footprint sits on the page, margin included.
    ///
    /// Every stage that needs a page rectangle goes through here, so the margin is applied in one
    /// place and the checker of I3 reads the same rule the router laid the diagram out by.
    pub fn page_of(&self, rect: AxisRect) -> PageRect {
        self.flow.to_page(&self.grid, rect, self.extent).offset(self.origin())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quad_theme::ShapedRun;

    fn cell(shape: Shape) -> PlacedNode {
        PlacedNode {
            kind: KindId(0),
            shape,
            rect: AxisRect::cell(quad_geom::Ranks(0), quad_geom::Tracks(0)),
            page: PageRect { x: Units(0), y: Units(0), width: Units(24), height: Units(8) },
            lines: vec![TextLine {
                run: ShapedRun::default(),
                width: Units(12),
            }],
            covers: None,
        }
    }

    /// The width a label was fitted to is the width of the rectangle its shape leaves, and in a
    /// triangle that rectangle is in the lower half. A block centered on the cell would put the
    /// topmost glyphs where the triangle is narrower than the fit assumed, which is how a mark's
    /// label came to be drawn outside its own outline.
    #[test]
    fn a_marks_label_sits_where_its_triangle_is_as_wide_as_the_fit_assumed() {
        let grid = Grid::default();
        let node = cell(Shape::Mark);
        let size = Points(9_000);
        let baseline = node.baselines(&grid, size, Points(11_250))[0];

        // The highest ink of the line, a cap height above the baseline.
        let cap = Points(baseline.get() - size.get() * 7 / 10);
        let depth = cap.get() - grid.to_points(node.page.y).get();
        let height = grid.to_points(node.page.height).get();

        // A triangle with its apex at the top is `depth / height` of its base wide at that line.
        let available = depth * 100 / height;
        assert!(
            available >= Shape::Mark.inscribed_width_percent(),
            "the label was fitted to {}% of the cell but sits where the triangle is {available}%",
            Shape::Mark.inscribed_width_percent()
        );
    }

    /// Every other shape holds its widest rectangle about the center, so its block stays there.
    #[test]
    fn every_other_shape_centers_its_label_on_the_cell() {
        let grid = Grid::default();
        for shape in [Shape::Box, Shape::Note, Shape::End, Shape::Choice, Shape::Io] {
            let node = cell(shape);
            let baseline = node.baselines(&grid, Points(9_000), Points(11_250))[0];
            let center = grid.to_points(node.page.center_y()).get();
            assert_eq!(baseline.get() - center, 9_000 / 3, "{shape:?}");
        }
    }
}
