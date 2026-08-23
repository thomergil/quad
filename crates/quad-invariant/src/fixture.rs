//! A tidy diagram to bend.
//!
//! Every check in this crate is tested the same way: build geometry that satisfies the contract,
//! introduce exactly one departure from it, and require the check to catch that one. A check
//! that passes a diagram it should reject is worth nothing, and this is how that is found out
//! here rather than in the panel.

use quad_geom::{AxisExtent, AxisRect, Direction, Flow, Grid, PagePoint, Ranks, Side, Tracks};
use quad_model::{
    Attached,
    GroupId, KindId, Layout, Metrics, NodeId, Placement, PlacedGroup, PlacedNode, Port,
    Provenance, RoutedEdge, TextLine,
};
use quad_syntax::Shape;

pub struct Builder {
    grid: Grid,
    flow: Flow,
    extent: AxisExtent,
    nodes: Vec<PlacedNode>,
    edges: Vec<RoutedEdge>,
    groups: Vec<PlacedGroup>,
}

impl Builder {
    pub fn new(ranks: i32, tracks: i32) -> Self {
        Self {
            grid: Grid::default(),
            flow: Flow(Direction::Down),
            extent: AxisExtent { ranks: Ranks(ranks), tracks: Tracks(tracks) },
            nodes: Vec::new(),
            edges: Vec::new(),
            groups: Vec::new(),
        }
    }

    pub fn flowing(mut self, direction: Direction) -> Self {
        self.flow = Flow(direction);
        self
    }

    /// Adds a node of one kind, placed the way the grid says it must be.
    pub fn node(mut self, kind: u32, rank: i32, track: i32, tracks_wide: i32) -> Self {
        let rect = AxisRect {
            rank: Ranks(rank),
            rank_span: Ranks(1),
            track: Tracks(track),
            track_span: Tracks(tracks_wide),
        };
        self.nodes.push(PlacedNode {
            kind: KindId(kind),
            shape: Shape::Box,
            rect,
            page: self.flow.to_page(&self.grid, rect, self.extent),
            lines: vec![TextLine {
                run: quad_theme::ShapedRun {
                    text: "label".into(),
                    ..Default::default()
                },
                width: quad_geom::Units(10),
            }],
            covers: None,
        });
        self
    }

    /// Joins two nodes with the straight edge their placement calls for.
    pub fn edge(mut self, from: usize, to: usize) -> Self {
        let (source, target) = (&self.nodes[from], &self.nodes[to]);
        let start = PagePoint { x: source.page.centre_x(), y: source.page.bottom() };
        let end = PagePoint { x: target.page.centre_x(), y: target.page.y };
        self.edges.push(RoutedEdge {
            points: vec![start, end],
            turn: None,
            from: Port {
                on: Attached::Node(NodeId(from as u32)),
                side: Side::Trailing,
                placed: Placement::Slot { at: 0, of: 1 },
                at: start,
            },
            to: Port {
                on: Attached::Node(NodeId(to as u32)),
                side: Side::Leading,
                placed: Placement::Slot { at: 0, of: 1 },
                at: end,
            },
            label: None,
            label_at: None,
            free: false,
            dashed: false,
            both_ways: false,
        });
        self
    }

    /// Draws a region round the named nodes, a gutter clear of them, the way `route` does.
    pub fn group(mut self, members: &[usize]) -> Self {
        let pages = members.iter().map(|at| self.nodes[*at].page);
        let x = pages.clone().map(|p| p.x).min().expect("a member");
        let y = pages.clone().map(|p| p.y).min().expect("a member");
        let right = pages.clone().map(|p| p.right()).max().expect("a member");
        let bottom = pages.map(|p| p.bottom()).max().expect("a member");
        self.groups.push(PlacedGroup {
            group: GroupId(self.groups.len() as u32),
            label: None,
            label_at: None,
            members: members.iter().map(|at| NodeId(*at as u32)).collect(),
            page: quad_geom::PageRect { x, y, width: right - x, height: bottom - y }
                .grown_by(quad_geom::PagePoint {
                    x: quad_geom::Units(self.grid.gutter.get() / 2),
                    y: quad_geom::Units(self.grid.rhythm.get() / 2),
                }),
        });
        self
    }

    pub fn build(self) -> Layout {
        let node_count = self.nodes.len();
        Layout {
            title: None,
            title_at: None,
            origin: quad_geom::PagePoint::ORIGIN,
            grid: self.grid,
            flow: self.flow,
            extent: self.extent,
            nodes: self.nodes,
            edges: self.edges,
            lanes: Vec::new(),
            groups: self.groups,
            provenance: Provenance {
                rank: vec![None; node_count],
                track: vec![None; node_count],
            },
            metrics: Metrics::default(),
        }
    }
}

/// Two nodes on one track, one rank apart, joined by a straight edge.
pub fn tidy() -> Layout {
    Builder::new(2, 1).node(0, 0, 0, 1).node(0, 1, 0, 1).edge(0, 1).build()
}
