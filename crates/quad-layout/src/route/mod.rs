//! Ports, channels and the finished page geometry (section 8.1 step 6).
//!
//! Three steps, each with one owner. `plan` chooses a route for every edge, weighing every legal
//! one against the same cost. `ports` decides where on its side each end of those routes sits.
//! This module turns the two into the finished [`Layout`] a backend is handed.

mod plan;
mod ports;
mod segment;

use crate::place::Placed;
use plan::{outward_from, Box2, Plan, Router, Sides};
use ports::{Endpoint as PortEnd, Lattice, WhichEnd};
use quad_geom::{AxisRect, Flow, Grid, PagePoint, PageRect, Points, Ranks, Side, Tracks, Units};
use quad_model::{
    Attached, Conflict, Document, EdgeId, Layout, Metrics, NodeId, PlacedGroup, PlacedLane,
    Placement, PlacedNode, Port, Provenance, RoutedEdge, Turn,
};
use quad_theme::{to_units, LoopStyle};
use segment::segments;

/// Turns placed footprints into page geometry, with every edge on a channel.
pub fn route(placed: Placed) -> Result<Layout, Conflict> {
    let assembly = Assembly::new(&placed);
    let nodes = assembly.nodes();
    let mut edges = assembly.edges(&nodes);
    let rules: Vec<PageRect> = assembly.regions(&nodes);
    assembly.place_labels(&mut edges, &nodes, &rules);
    let bends = edges.iter().map(RoutedEdge::bends).sum();
    let (crossings, shared_runs) = collisions(&edges);

    // The bands are laid in last: each one runs the length of the diagram, and the diagram
    // reaches its final length only when the margin and the title's band are in.
    let mut layout = with_margin(assembly.lane_title_band(), assembly.title_band(), Layout {
        margin: PagePoint::ORIGIN,
        title: placed.ranked.sized.title.clone(),
        title_at: None,
        title_band: Units::ZERO,
        grid: assembly.grid,
        flow: assembly.flow,
        extent: placed.extent,
        lanes: Vec::new(),
        groups: assembly.groups(&nodes),
        metrics: Metrics {
            crossings,
            shared_runs,
            bends,
            size_classes: assembly.size_classes(),
            unreachable_nodes: assembly.unreachable(),
            bent_aligned_edges: assembly.bent_aligned_edges(&edges),
            uneven_ranks: assembly.uneven_ranks(),
            long_edges: assembly.long_edges(),
        },
        provenance: Provenance {
            rank: placed.ranked.why.clone(),
            track: placed.why.clone(),
        },
        nodes,
        edges,
    });
    layout.lanes = assembly.lanes(layout.origin(), layout.size(), layout.title_band);
    Ok(layout)
}

/// The band at the head of the page that the diagram's own name sits in.
#[derive(Clone, Copy)]
struct TitleBand {
    height: Units,
    /// The room over the line the name is set on. Nothing else stands between the name and the
    /// page edge.
    above: Units,
}

/// Gives the diagram a margin wide enough for the channels its routes used, and a band at the
/// head of the page for its own name, then moves everything into both.
///
/// Every diagram gets one gutter of air on each side, so nothing is drawn on the page's own edge.
/// A self-loop leaves the last track and a back edge turns clear of both its ends, so where the
/// drawing reaches past the grid the nodes sit on, the margin grows by as much. It grows on all
/// four sides at once: one margin for the diagram rather than extra room where a route happened
/// to need it, which is the only freedom section 4.5 allows.
///
/// The title's band stands above that margin, on the page's vertical axis alone, and
/// [`Layout::title_band`] carries its height so the page's size counts it once at the top rather
/// than on both ends the way the margin is counted.
fn with_margin(lane_title_band: Units, title: TitleBand, mut layout: Layout) -> Layout {
    let (width, height) = layout.flow.page_size(&layout.grid, layout.extent);
    let across = layout.flow.across_gap(&layout.grid);
    // The head of the diagram holds the lane titles (section 4.4), so the air along the flow is
    // whichever is larger: the gap every diagram gets, or the band those titles need.
    let along = layout.flow.along_gap(&layout.grid).max(lane_title_band);
    let air = if layout.flow.0.is_vertical() {
        PagePoint { x: across, y: along }
    } else {
        PagePoint { x: along, y: across }
    };
    let mut overshoot = PagePoint::ORIGIN;
    for point in drawn_points(&layout) {
        overshoot.x = overshoot.x.max(Units::ZERO - point.x).max(point.x - width);
        overshoot.y = overshoot.y.max(Units::ZERO - point.y).max(point.y - height);
    }
    // The name is centered across the drawing, so one wider than the drawing reaches past both
    // its sides. The margin grows by that reach the way it grows for a route that left the grid,
    // because a name drawn off the page is a name nobody reads.
    let reach = layout.title.as_ref().map_or(Units::ZERO, |run| {
        Units((to_units(&layout.grid, run.width).get() - width.get()).max(0).div_euclid(2))
    });
    let margin = PagePoint { x: air.x + overshoot.x + reach, y: air.y + overshoot.y };
    // The grid starts under the margin and the title's band both, so everything the diagram
    // draws moves by their sum.
    let origin = PagePoint { x: margin.x, y: margin.y + title.height };
    for node in &mut layout.nodes {
        node.page = node.page.offset(origin);
    }
    for edge in &mut layout.edges {
        for point in &mut edge.points {
            *point = point.offset(origin);
        }
        edge.turn = edge.turn.map(|turn| Turn { center: turn.center.offset(origin), ..turn });
        edge.label_at = edge.label_at.map(|at| at.offset(origin));
        edge.from.at = edge.from.at.offset(origin);
        edge.to.at = edge.to.at.offset(origin);
    }
    for lane in &mut layout.lanes {
        lane.page = lane.page.offset(origin);
    }
    for group in &mut layout.groups {
        group.page = group.page.offset(origin);
        group.label_at = group.label_at.map(|at| at.offset(origin));
    }
    // The name sits in that band, centered across what was drawn and below the room the band
    // leaves over it. It is placed here because centering it reads the margin worked out above.
    layout.title_at = layout.title.as_ref().map(|run| {
        let (width, _) = layout.flow.page_size(&layout.grid, layout.extent);
        let across = Units(margin.x.get() + width.get() / 2)
            - Units(to_units(&layout.grid, run.width).get() / 2);
        PagePoint { x: across, y: title.above }
    });
    layout.title_band = title.height;
    layout.margin = margin;
    layout
}

/// Every footprint but one, which is what a self-loop measures its room against.
fn others(of: usize, pages: &[PageRect]) -> Vec<PageRect> {
    pages.iter().enumerate().filter(|(at, _)| *at != of).map(|(_, page)| *page).collect()
}

/// The room a self-loop on one corner needs: the footprint grown by the clearance it turns in,
/// on the two sides it leaves and arrives by.
fn reach(page: PageRect, out: (i32, i32), back: (i32, i32), by: Units) -> PageRect {
    let grow = |side: (i32, i32), rect: PageRect| PageRect {
        x: if side.0 < 0 { rect.x - by } else { rect.x },
        y: if side.1 < 0 { rect.y - by } else { rect.y },
        width: rect.width + if side.0 == 0 { Units::ZERO } else { by },
        height: rect.height + if side.1 == 0 { Units::ZERO } else { by },
    };
    grow(back, grow(out, page))
}

/// The axis-parallel path a route takes up, which is what reservation and the crossing count
/// read.
fn occupied(points: &[PagePoint], turn: Option<Turn>) -> Vec<PagePoint> {
    turn.map_or_else(|| points.to_vec(), |turn| turn.hull(points))
}

/// Every point the diagram draws, which is what the page has to hold.
fn drawn_points(layout: &Layout) -> impl Iterator<Item = PagePoint> + '_ {
    let corners = |rect: PageRect| {
        [
            PagePoint { x: rect.x, y: rect.y },
            PagePoint { x: rect.right(), y: rect.bottom() },
        ]
    };
    let nodes = layout.nodes.iter().flat_map(move |node| corners(node.page));
    // A label reaches its own width past the point that names it, so the far corner is what the
    // page has to hold: a label placed at the edge of the drawing would otherwise be cut off.
    let far = move |at: Option<PagePoint>, run: Option<&quad_theme::ShapedRun>| {
        let (at, run) = (at?, run?);
        Some(PagePoint {
            x: at.x + to_units(&layout.grid, run.width),
            y: at.y + to_units(&layout.grid, layout.grid.unit),
        })
    };

    let groups = layout.groups.iter().flat_map(move |group| {
        corners(group.page).into_iter().chain(far(group.label_at, group.label.as_ref()))
    });
    let edges = layout.edges.iter().flat_map(move |edge| {
        edge.points
            .iter()
            .copied()
            .chain(edge.label_at)
            .chain(far(edge.label_at, edge.label.as_ref()))
    });
    // Lanes are not here: a band is a background sized to the finished page rather than
    // something the page has to grow around.
    nodes.chain(groups).chain(edges)
}

/// Everything one self-loop is drawn from.
struct SelfLoop<'a> {
    sides: (Side, Side),
    /// The place its two ports sit: the side centers while the room it takes is being reserved, and
    /// the slots the lattice gave it afterwards. A round loop names its own and ignores these.
    at: (PagePoint, PagePoint),
    page: PageRect,
    round: bool,
    /// The ring this loop is drawn on, counted in gutters, so a node's fifth loop clears its first.
    ring: usize,
    /// Every other node's footprint, which a round loop sizes itself to stand clear of.
    beside: &'a [PageRect],
}

/// Everything finishing one edge reads: the routes already chosen and the ports already assigned.
struct Routed<'a> {
    plans: &'a [Option<Plan>],
    loops: &'a [Option<Vec<PagePoint>>],
    lattice: &'a Lattice,
    ends: &'a [(usize, usize)],
    pages: &'a [PageRect],
    /// The thing each router index stands for: the nodes first, then one entry per group whose
    /// region an edge names, so a group's rule is a footprint the router can end on.
    attached: &'a [Attached],
    /// The self-loops the theme's round style applies to, indexed by edge.
    round: &'a [bool],
}

struct Assembly<'a> {
    placed: &'a Placed,
    grid: Grid,
    flow: Flow,
}

impl<'a> Assembly<'a> {
    fn new(placed: &'a Placed) -> Self {
        Self { grid: placed.ranked.sized.theme.grid, flow: placed.document().flow, placed }
    }

    fn document(&self) -> &Document {
        self.placed.document()
    }

    fn theme(&self) -> &quad_theme::Theme {
        &self.placed.ranked.sized.theme
    }

    fn rect_of(&self, node: NodeId) -> AxisRect {
        AxisRect {
            rank: self.placed.ranked.rank[node.index()],
            rank_span: Ranks(1),
            track: Tracks(self.placed.track[node.index()]),
            track_span: Tracks(self.placed.track_span[node.index()]),
        }
    }

    fn nodes(&self) -> Vec<PlacedNode> {
        self.document()
            .node_ids()
            .map(|id| {
                let node = self.document().node(id);
                let rect = self.rect_of(id);
                PlacedNode {
                    kind: node.kind,
                    shape: self.document().kind(node.kind).shape,
                    page: self.flow.to_page(&self.grid, rect, self.placed.extent),
                    rect,
                    lines: self.placed.ranked.sized.lines[id.index()].clone(),
                    covers: self.placed.why[id.index()]
                        .as_ref()
                        .filter(|reason| reason.statement == "covers")
                        .map(|reason| reason.span),
                }
            })
            .collect()
    }

    /// The band drawn behind each lane.
    ///
    /// A band runs the length of the diagram (section 4.4), so it spans the whole page along the
    /// flow rather than only the ranks its members sit on — a group's rule reaches a gutter past
    /// its last member, and a band that stopped at the rank grid would end short of it.
    ///
    /// Across the flow the boundary is the gutter's center line, so the band reaches half a
    /// gutter past its members and nothing it holds touches the rule. Where the gutter is an odd
    /// number of units the extra one falls on the far side: a band edge sits on the grid like
    /// every other coordinate, and the bands still meet exactly.
    fn lanes(&self, origin: PagePoint, page: (Units, Units), title_band: Units) -> Vec<PlacedLane> {
        let pad = self.half_gap();
        let pad = if self.flow.0.is_vertical() { pad.x } else { pad.y };
        self.document()
            .lanes
            .iter()
            .enumerate()
            .map(|(index, _)| {
                let first = self.placed.lane_first_track[index];
                let rect = AxisRect {
                    rank: Ranks::ZERO,
                    rank_span: self.placed.extent.ranks.max(Ranks(1)),
                    track: Tracks(first),
                    track_span: Tracks(self.placed.lane_widths[index]),
                };
                let band = self.flow.to_page(&self.grid, rect, self.placed.extent).offset(origin);
                let lane = quad_model::LaneId(index as u32);
                let label = self.placed.ranked.sized.lane_labels[index].clone();
                let band = if self.flow.0.is_vertical() {
                    // Along a vertical flow a band's length runs on the page's own vertical axis,
                    // the axis the title's band sits on, so it starts at that band's foot rather
                    // than at the page edge.
                    PageRect { x: band.x - pad, y: title_band, width: band.width + pad * 2, height: page.1 - title_band }
                } else {
                    PageRect { x: Units::ZERO, y: band.y - pad, width: page.0, height: band.height + pad * 2 }
                };
                PlacedLane {
                    lane,
                    label_at: label.as_ref().map(|run| self.lane_title_at(band, origin, run)),
                    label,
                    first_track: first,
                    tracks: self.placed.lane_widths[index],
                    members: self
                        .document()
                        .node_ids()
                        .filter(|id| self.document().node(*id).lane == Some(lane))
                        .collect(),
                    page: band,
                }
            })
            .collect()
    }

    /// The band the diagram's own name sits in, at the head of the page.
    ///
    /// One line set at the title size, with half a line of air above it. The air below is the
    /// margin the drawing already has, so the band adds nothing beyond that half line.
    fn title_band(&self) -> TitleBand {
        let sized = &self.placed.ranked.sized;
        if sized.title.is_none() {
            return TitleBand { height: Units::ZERO, above: Units::ZERO };
        }
        let leading = sized.theme.title_leading();
        let above = to_units(&self.grid, Points(leading.get() / 2));
        TitleBand { height: above + to_units(&self.grid, leading), above }
    }

    /// The room the lane titles need at the head of the diagram, in whole units.
    ///
    /// Section 4.4 reserves a band there for them. Along a vertical flow that is a line of type;
    /// along a horizontal one the titles read across the head, so it is the widest of them.
    fn lane_title_band(&self) -> Units {
        let titles = &self.placed.ranked.sized.lane_labels;
        if titles.iter().all(Option::is_none) {
            return Units::ZERO;
        }
        let theme = &self.placed.ranked.sized.theme;
        // A group's rule stands half a gutter clear of the first rank and carries its own label
        // on it, on a panel of the page. This band holds the lane titles a whole line above that
        // rule, so the panel cannot cover the bottom of a title: a panel around one line cannot
        // be taller than the line it is drawn for.
        let pad = self.half_gap();
        if self.flow.0.is_vertical() {
            return to_units(&self.grid, theme.leading)
                + pad.y
                + to_units(&self.grid, theme.label_size);
        }
        // Along a horizontal flow a title reads across the band rather than over it, so the band
        // holds the widest of them: one unit of air on each side of it, which is what leaves the
        // run clear of both the page edge and the first rank however the width rounds.
        let widest = titles.iter().flatten().map(|run| run.width.get()).max().unwrap_or(0);
        to_units(&self.grid, Points(widest)) + pad.x + Units(2)
    }

    /// The place a lane's title sits in the band reserved at the head of the diagram: over the middle
    /// of its own band, against the last grid line before the first rank.
    ///
    /// The flow decides which page axis carries which half of that, so it is written as a
    /// choice between the two rather than in x and y. Under `flow right` the bands are rows, and
    /// a title placed by its band's horizontal middle would land on the same point for every one
    /// of them.
    fn lane_title_at(&self, band: PageRect, origin: PagePoint, run: &quad_theme::ShapedRun) -> PagePoint {
        let pad = self.half_gap();
        let clear = to_units(&self.grid, self.theme().label_size);
        if self.flow.0.is_vertical() {
            return PagePoint { x: band.center_x(), y: origin.y - pad.y - clear };
        }
        // A title is set about the point it is given, so half its width stands between that point
        // and the first rank. Rounded up, so the run ends before the rank rather than on it.
        let half = Units((to_units(&self.grid, run.width).get() + 1) / 2);
        PagePoint { x: origin.x - pad.x - Units(1) - half, y: band.center_y() }
    }

    /// Half a gap on each page axis, rounded down, which is the inset a band and a group's rule
    /// are both drawn at.
    ///
    /// Rounded down and used on both sides, so the inset is the same either side of what it
    /// surrounds. The alternative — splitting an odd gap unevenly so two bands meet on one line —
    /// buys a shared edge and pays for it with a rule that stands closer to its boxes on one side
    /// than the other, which is visible at a glance. Between two bands is bare page,
    /// a unit wide under the default grid; the tracks still partition the cross axis, and it is
    /// only the ink that leaves a gap.
    fn half_gap(&self) -> PagePoint {
        let half = |gap: Units| Units(gap.get() / 2);
        if self.flow.0.is_vertical() {
            PagePoint {
                x: half(self.flow.across_gap(&self.grid)),
                y: half(self.flow.along_gap(&self.grid)),
            }
        } else {
            PagePoint {
                x: half(self.flow.along_gap(&self.grid)),
                y: half(self.flow.across_gap(&self.grid)),
            }
        }
    }

    /// The rule drawn round each group.
    ///
    /// A group encloses what it holds with half a gap of clearance — the gutter's center line,
    /// the same place a lane boundary falls — and what it holds may be another group, so a nested
    /// rule sits inside the one around it rather than on top of it.
    fn groups(&self, nodes: &[PlacedNode]) -> Vec<PlacedGroup> {
        (0..self.document().groups.len() as u32)
            .map(quad_model::GroupId)
            .filter_map(|group| {
                let page = self.group_rect(group, nodes)?;
                let label = self.placed.ranked.sized.group_labels[group.index()].clone();
                Some(PlacedGroup {
                    group,
                    label_at: label.as_ref().map(|_| PagePoint {
                        x: page.x + self.grid.gutter,
                        y: page.y,
                    }),
                    label,
                    members: self.document().group_nodes(group),
                    page,
                })
            })
            .collect()
    }

    fn group_rect(&self, group: quad_model::GroupId, nodes: &[PlacedNode]) -> Option<PageRect> {
        let held = self.document().group(group).members.iter().filter_map(|member| match member {
            quad_model::Member::Node(node) => Some(nodes[node.index()].page),
            quad_model::Member::Group(inner) => self.group_rect(*inner, nodes),
        });
        {
            let (x, y) = self.flow.clearance(&self.grid);
            Some(enclosing(held)?.grown_by(PagePoint { x, y }))
        }
    }


    /// The place each region's own label sits, for an edge label to keep off.
    fn region_labels(&self, nodes: &[PlacedNode]) -> Vec<PageRect> {
        let height = to_units(&self.grid, self.theme().label_size).max(Units(1));
        (0..self.document().groups.len())
            .filter_map(|index| {
                let run = self.placed.ranked.sized.group_labels[index].as_ref()?;
                let page = self.group_rect(quad_model::GroupId(index as u32), nodes)?;
                Some(PageRect {
                    x: page.x + self.grid.gutter,
                    y: Units(page.y.get() - height.get() / 2),
                    width: to_units(&self.grid, run.width).max(Units(1)),
                    height,
                })
            })
            .collect()
    }

    /// Every group's region, for the rules a label has to keep off.
    fn regions(&self, nodes: &[PlacedNode]) -> Vec<PageRect> {
        (0..self.document().groups.len() as u32)
            .filter_map(|id| self.group_rect(quad_model::GroupId(id), nodes))
            .collect()
    }

    fn edges(&self, nodes: &[PlacedNode]) -> Vec<RoutedEdge> {
        // A group named by an edge is a footprint of its own: the rule drawn round it. It joins
        // the nodes in one list, after them, so the router weighs a region the way it weighs a
        // box and the edge ends on the rule rather than reaching past it for a member.
        let regions: Vec<quad_model::GroupId> = self
            .document()
            .edge_ids()
            .flat_map(|id| {
                let edge = self.document().edge(id);
                [edge.from, edge.to].into_iter().filter_map(|end| match end {
                    quad_model::Endpoint::Group(group) => Some(group),
                    quad_model::Endpoint::Node(_) => None,
                })
            })
            .fold(Vec::new(), |mut out, group| {
                if !out.contains(&group) {
                    out.push(group);
                }
                out
            });
        let mut boxes: Vec<Box2> = nodes
            .iter()
            .map(|node| Box2 {
                page: node.page,
                shape: node.shape,
                covers: node.covers.is_some(),
                rank: node.rect.rank.get(),
            })
            .collect();
        let mut attached: Vec<Attached> =
            self.document().node_ids().map(Attached::Node).collect();
        for &group in &regions {
            let page = self.group_rect(group, nodes).expect("a named group holds a node");
            let rank = self
                .document()
                .group_nodes(group)
                .iter()
                .map(|node| nodes[node.index()].rect.rank.get())
                .min()
                .expect("a named group holds a node");
            boxes.push(Box2 { page, shape: quad_model::Shape::Box, covers: false, rank });
            attached.push(Attached::Group(group));
        }
        let index_of = |end: quad_model::Endpoint| match end {
            quad_model::Endpoint::Node(id) => id.index(),
            quad_model::Endpoint::Group(id) => {
                nodes.len() + regions.iter().position(|&g| g == id).expect("every region is here")
            }
        };
        let ends: Vec<(usize, usize)> = self
            .document()
            .edge_ids()
            .map(|id| {
                let edge = self.document().edge(id);
                (index_of(edge.from), index_of(edge.to))
            })
            .collect();
        // The sides the author named, where they named any (section 5.3).
        let wanted: Vec<Sides> = self
            .document()
            .edge_ids()
            .map(|id| {
                let edge = self.document().edge(id);
                Sides { leaving: edge.from_side, arriving: edge.to_side }
            })
            .collect();

        // Edges are routed in source order, each one avoiding what the ones before it laid down,
        // because section 6.3 makes source order the tie-break that keeps I7.
        let mut router = Router::new(self.flow, self.grid.gutter, &boxes, nodes.len());
        let mut plans: Vec<Option<Plan>> = Vec::with_capacity(ends.len());
        let mut loops: Vec<Option<Vec<PagePoint>>> = Vec::with_capacity(ends.len());
        let pages: Vec<PageRect> = boxes.iter().map(|it| it.page).collect();
        let round = self.round_loops(&ends, &wanted, &pages);

        for (index, &(from, to)) in ends.iter().enumerate() {
            if from == to {
                let node = NodeId(from as u32);
                let id = EdgeId(index as u32);
                let page = nodes[from].page;
                let others = others(from, &pages);
                let sides = self.loop_sides(node, id, wanted[index], page, &others);
                let at = self.self_loop_at_centers(page, sides);
                let shape = self.loop_shape(id, node, page, at, round[index], &others);
                let (corners, turn) = self.self_loop(&shape);
                let held = occupied(&corners, turn);
                router.reserve(from, sides, &held.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>());
                plans.push(None);
                loops.push(Some(corners));
            } else {
                plans.push(router.route(
                    from,
                    to,
                    wanted[index],
                    self.reads_back(attached[from], attached[to]),
                ));
                loops.push(None);
            }
        }

        let covers_span: Vec<Option<i32>> = attached
            .iter()
            .map(|it| match it {
                Attached::Node(id) => {
                    nodes[id.index()].covers.map(|_| self.placed.track_span[id.index()])
                }
                Attached::Group(_) => None,
            })
            .collect();
        let endpoints = self.endpoints(&plans, &loops, &ends, &pages, &attached);
        let lattice = ports::assign(
            self.flow,
            &boxes,
            &covers_span,
            self.flow.across_pitch(&self.grid),
            &endpoints,
        );

        self.document()
            .edge_ids()
            .map(|id| {
                self.finish(
                    id,
                    &Routed {
                        plans: &plans,
                        loops: &loops,
                        lattice: &lattice,
                        ends: &ends,
                        pages: &pages,
                        attached: &attached,
                        round: &round,
                    },
                )
            })
            .collect()
    }

    /// Every end of every edge, ready for the lattice to place.
    ///
    /// A self-loop contributes its two ends here like any other edge, because section 4.3 counts
    /// it on each side it touches and a side carrying one alongside an ordinary edge has to lay
    /// both out on the one lattice.
    fn endpoints(
        &self,
        plans: &[Option<Plan>],
        loops: &[Option<Vec<PagePoint>>],
        ends: &[(usize, usize)],
        pages: &[PageRect],
        attached: &[Attached],
    ) -> Vec<PortEnd> {
        // Two edges between one pair cannot both be a single segment, so neither claims to be:
        // I5's straightness is for an edge that is alone between its two nodes, and a bundle of
        // parallel ones is laid out evenly about the side's center instead (section 4.3).
        let alone = |from: usize, to: usize| {
            ends.iter().filter(|pair| **pair == (from, to) || **pair == (to, from)).count() == 1
        };
        // I5 promises a single segment between two nodes on one track. A region stands on no
        // track, so an edge ending on one is outside that promise and does not claim the center
        // slot for it: claiming it took the slot away from an edge that had to be straight.
        let between_nodes = |from: usize, to: usize| {
            matches!((attached[from], attached[to]), (Attached::Node(_), Attached::Node(_)))
        };
        let mut out = Vec::new();
        for (edge, &(from, to)) in ends.iter().enumerate() {
            match (&plans[edge], &loops[edge]) {
                (Some(plan), _) => {
                    let corners = plan.corners(self.flow, plan.from.at, plan.to.at);
                    for (end, node, side, from_start) in [
                        (WhichEnd::Leaving, from, plan.from.side, true),
                        (WhichEnd::Arriving, to, plan.to.side, false),
                    ] {
                        let (along, reach) =
                            outward_from(self.flow, side, &corners, from_start);
                        out.push(PortEnd {
                            edge,
                            end,
                            node,
                            side,
                            along,
                            reach,
                            straight: plan.is_straight()
                                && alone(from, to)
                                && between_nodes(from, to),
                        });
                    }
                }
                (None, Some(corners)) => {
                    let points: Vec<(Units, Units)> =
                        corners.iter().map(|point| (point.x, point.y)).collect();
                    let node = NodeId(from as u32);
                    let sides = self.loop_sides(
                        node,
                        EdgeId(edge as u32),
                        Sides {
                            leaving: self.document().edge(EdgeId(edge as u32)).from_side,
                            arriving: self.document().edge(EdgeId(edge as u32)).to_side,
                        },
                        pages[from],
                        &others(from, pages),
                    );
                    for (end, side, from_start) in [
                        (WhichEnd::Leaving, sides.0, true),
                        (WhichEnd::Arriving, sides.1, false),
                    ] {
                        let (along, reach) =
                            outward_from(self.flow, side, &points, from_start);
                        out.push(PortEnd {
                            edge,
                            end,
                            node: from,
                            side,
                            along,
                            reach,
                            straight: false,
                        });
                    }
                }
                (None, None) => {}
            }
        }
        out
    }

    /// Turns one chosen route into the edge a backend draws.
    fn finish(&self, id: EdgeId, routed: &Routed<'_>) -> RoutedEdge {
        let edge = self.document().edge(id);
        let (from_index, to_index) = routed.ends[id.index()];
        let mut turn = None;
        let (points, from, to) =
            match (&routed.plans[id.index()], &routed.loops[id.index()]) {
            (Some(plan), _) => {
                let leaving =
                    routed.lattice.of(id.index(), WhichEnd::Leaving).expect("a planned end");
                let arriving =
                    routed.lattice.of(id.index(), WhichEnd::Arriving).expect("a planned end");
                let corners = plan.corners(self.flow, leaving.at, arriving.at);
                (
                    corners.into_iter().map(|(x, y)| PagePoint { x, y }).collect(),
                    port(routed.attached[from_index], leaving),
                    port(routed.attached[to_index], arriving),
                )
            }
            (None, Some(_)) => {
                let node = NodeId(from_index as u32);
                let leaving =
                    routed.lattice.of(id.index(), WhichEnd::Leaving).expect("a looped end");
                let arriving =
                    routed.lattice.of(id.index(), WhichEnd::Arriving).expect("a looped end");
                let out = PagePoint { x: leaving.at.0, y: leaving.at.1 };
                let back = PagePoint { x: arriving.at.0, y: arriving.at.1 };
                let others: Vec<PageRect> = routed
                    .pages
                    .iter()
                    .enumerate()
                    .filter(|(at, _)| *at != from_index)
                    .map(|(_, page)| *page)
                    .collect();
                let shape = self.loop_shape(
                    id,
                    node,
                    routed.pages[from_index],
                    (out, back),
                    routed.round[id.index()],
                    &others,
                );
                let (points, curve) = self.self_loop(&shape);
                turn = curve;
                // A round loop names both its own ports: its radius comes from the grid, so the
                // two ends are where that circle meets the two sides rather than where the
                // lattice put a corner. It still takes its slot on each side, so turning the
                // style on moves the loop and nothing else.
                let ends = |at: PagePoint, slot: ports::Slot| match turn {
                    Some(_) => {
                        Port { at, placed: Placement::OnACurve, ..port(Attached::Node(node), slot) }
                    }
                    None => port(Attached::Node(node), slot),
                };
                let first = *points.first().expect("a loop has corners");
                let last = *points.last().expect("a loop has corners");
                (points, ends(first, leaving), ends(last, arriving))
            }
            (None, None) => {
                // No route was found, which needs a footprint with no usable side at all.
                let page = routed.pages[from_index];
                let at = PagePoint { x: page.center_x(), y: page.bottom() };
                let stub = |index: usize, at: PagePoint| Port {
                    on: routed.attached[index],
                    side: Side::Trailing,
                    placed: Placement::Slot { at: 0, of: 1 },
                    at,
                };
                (vec![at, at], stub(from_index, at), stub(to_index, at))
            }
        };

        // `a ~> b` releases the edge from I5, so it is drawn as the direct line the author asked
        // for. It was still routed and reserved as an orthogonal one, which keeps the edges that
        // route after it clear of the space it runs through.
        let points = if edge.is_free() && points.len() > 2 {
            vec![points[0], points[points.len() - 1]]
        } else {
            points
        };
        let label = self.placed.ranked.sized.edge_labels[id.index()].clone();
        RoutedEdge {
            points,
            turn,
            from,
            to,
            label,
            // Filled in once every route is drawn, because where one label goes depends on where
            // the others went.
            label_at: None,
            free: edge.is_free(),
            dashed: matches!(edge.arrow, quad_model::Arrow::Dashed),
            both_ways: matches!(edge.arrow, quad_model::Arrow::Both),
        }
    }

    /// The place every edge label sits.
    ///
    /// Section 4.3 gives labels a band of their own, so a label keeps clear of every box, every
    /// other label, every other run on the page and the room each eased corner takes. A label is
    /// set beside a run of its edge rather than across it: a line broken to let text through
    /// reads as two lines, and the knock-out panel that does the breaking is what makes these
    /// drawings look patched together. A label lying across a line it does not belong to reads as
    /// that line's.
    ///
    /// The longest run of the edge is tried first, then its other runs, and on each one both
    /// sides and a few steps along it. Where a diagram is crowded enough that none of them is
    /// clear, the label goes beside its own run anyway, which section 4.3 states outright.
    /// Labels are placed in source order, so one file always gives one answer.
    fn place_labels(&self, edges: &mut [RoutedEdge], nodes: &[PlacedNode], rules: &[PageRect]) {
        let height = to_units(&self.grid, self.theme().label_size).max(Units(1));
        let gap = Units(1);
        let mut taken: Vec<PageRect> = nodes.iter().map(|node| node.page).collect();
        // A group's rule is drawn ink like a box's outline, and its own label sits on it, so a
        // word laid across either reads as that region's rather than as the arrow's. Only the
        // rule and the label are out of bounds: the page inside a region is where its members'
        // labels go.
        taken.extend(rules.iter().flat_map(|page| edges_of(*page, gap)));
        taken.extend(self.region_labels(nodes));
        // The inside of a loop is as much drawn-on as a box is. A path names the arc's outline
        // only, and a label a unit clear of that outline can still land on the curve, so what a
        // label keeps out of is the circle's square.
        taken.extend(edges.iter().filter_map(|edge| edge.turn.map(quad_model::Turn::bounds)));
        // A theme that eases a corner draws a curve across the space where the two runs met, so
        // each curve's room is out of bounds the same way a loop's circle is. A loop drawn on a
        // circle takes none: its corners are quarter points, so every run between two of them is
        // diagonal, and `Path::of` eases no diagonal.
        for edge in edges.iter() {
            let drawn = quad_model::Path::of(&edge.points, self.theme().style.corners);
            taken.extend(drawn.curved());
        }
        // A curve has no run to sit beside, so the label reads the path that holds it: the sides
        // of the square its arc is inscribed in, which are runs like any other.
        let paths: Vec<Vec<PagePoint>> =
            edges.iter().map(|edge| occupied(&edge.points, edge.turn)).collect();
        let routes: Vec<Vec<PageRect>> = paths.iter().map(|path| run_rects(path, gap)).collect();
        let footprints: Vec<PageRect> = nodes.iter().map(|node| node.page).collect();
        for (index, edge) in edges.iter_mut().enumerate() {
            let Some(run) = edge.label.as_ref() else { continue };
            let size = (to_units(&self.grid, run.width).max(Units(1)), height);
            let path = &paths[index];
            // Nodes are drawn over routes, so the part of a run that passes under a shape is not
            // there to the reader. The label goes beside the part that is.
            let seen: Vec<(PagePoint, PagePoint)> = path
                .windows(2)
                .map(|pair| visible_run(pair[0], pair[1], &footprints))
                .collect();
            // A run with another run alongside it is the wrong place for the label whether or not
            // a box will fit: the reader has two lines to attach the word to and the drawing does
            // not say which. So the runs a route has to itself are tried first, and only then the
            // longest. A back edge is the case that matters — its corridor is the longest run it
            // has and the one every other back edge runs beside, while the stubs at either end
            // stand alone.
            let mut order: Vec<usize> = (0..seen.len()).collect();
            order.sort_by_key(|&at| {
                (alongside(seen[at], index, &paths, height + gap), std::cmp::Reverse(span(seen[at])))
            });
            let mut best = None;
            for &chosen in &order {
                // Every run of every route is an obstacle but the one the label sits beside, its
                // own route's other runs included: a label at a corner is as hard to read as one
                // on a line, and the square an arc is inscribed in keeps the label off it.
                let clear = |box_at: &PageRect| {
                    let others = routes.iter().enumerate().flat_map(|(other, rects)| {
                        rects.iter().enumerate().filter_map(move |(at, rect)| {
                            (other != index || at != chosen).then_some(rect)
                        })
                    });
                    taken.iter().chain(others).all(|held| !overlaps(held, &pad(box_at, gap)))
                };
                if let Some(found) = self.beside(seen[chosen].0, seen[chosen].1, size, gap, clear)
                {
                    best = Some(found);
                    break;
                }
            }
            // Nothing was clear, so the label goes beside the run it belongs to anyway and the
            // drawing shows the crowding rather than hiding it where a reader cannot tie it to a
            // line.
            let chosen = order.first().copied().unwrap_or(0);
            let box_at = best.unwrap_or_else(|| {
                self.candidate(seen[chosen].0, seen[chosen].1, size, gap, 1, 0)
            });
            edge.label_at = Some(PagePoint { x: box_at.x, y: box_at.center_y() });
            taken.push(box_at);
        }
    }

    /// The first place beside one run that nothing else has taken.
    ///
    /// Both sides are tried, the high-track side of a run along the flow and the leading side of
    /// one across it first, and then a few steps each way along the run.
    fn beside(
        &self,
        from: PagePoint,
        to: PagePoint,
        size: (Units, Units),
        gap: Units,
        clear: impl Fn(&PageRect) -> bool,
    ) -> Option<PageRect> {
        for away in [1, -1] {
            for step in 0..STEPS_ALONG_A_RUN {
                for sense in if step == 0 { &[1][..] } else { &[1, -1][..] } {
                    let box_at = self.candidate(from, to, size, gap, away, step * sense);
                    let along_flow = from.x == to.x;
                    let (at, low, high) = if along_flow {
                        (box_at.center_y(), from.y.min(to.y), from.y.max(to.y))
                    } else {
                        (box_at.center_x(), from.x.min(to.x), from.x.max(to.x))
                    };
                    if at < low || at > high || !clear(&box_at) {
                        continue;
                    }
                    return Some(box_at);
                }
            }
        }
        None
    }

    /// One place a label could go beside a run: `away` picks the side, `step` how far along.
    fn candidate(
        &self,
        from: PagePoint,
        to: PagePoint,
        size: (Units, Units),
        gap: Units,
        away: i32,
        step: i32,
    ) -> PageRect {
        let along_flow = from.x == to.x;
        // A label beside a run that goes along the flow stands on the high-track side; one beside
        // a run across the flow stands on the side the ranks arrive from. Written as sides rather
        // than as up and left, so all four flows read the same.
        let out = self.flow.side_normal(if along_flow { Side::CrossEnd } else { Side::Leading });
        let out = (out.0 * away, out.1 * away);
        let (low, high) = if along_flow {
            (from.y.min(to.y), from.y.max(to.y))
        } else {
            (from.x.min(to.x), from.x.max(to.x))
        };
        // The sweep is the run's own length shared out, so a short run is read at whole units
        // rather than skipped. Stepping by the label's width instead offered a run shorter than
        // its label one position, its middle, and jumped clear of the run at the next step: a
        // long word on a stub had nowhere to sit but beside the corridor the stub turns into.
        let sweep = (high - low).get() / STEPS_ALONG_A_RUN;
        let stride = sweep.max(1);
        let at = Units((low.get() + high.get()) / 2 + step * stride);
        let across = if along_flow { from.x } else { from.y };
        label_box(across, at, size, out, gap, along_flow)
    }

    /// A self-loop runs out one side, along the gutter, and back into the leading side.
    ///
    /// Section 4.3 makes it one edge with both endpoints on one node, on two different sides, so
    /// it is a shape of its own rather than a route between two footprints. Like every other
    /// route it is a function of where its two ports ended up, so it is built once the lattice
    /// has placed them rather than built at the side centers and moved afterwards.
    fn square_loop(
        &self,
        sides: (Side, Side),
        page: PageRect,
        out: PagePoint,
        back: PagePoint,
        ring: usize,
    ) -> Vec<PagePoint> {
        let clearance = self.flow.across_gap(&self.grid) * (ring as i32 + 1);
        // Measured from the side of the footprint rather than from the port, so ring 1 stands a
        // gutter outside ring 0 whatever the lattice did with the two ports. Stepping out from
        // the port put a node's fifth loop on its first loop's line: the slots differ by as much
        // as the rings do on a shape whose ports sit inside its footprint, and on a diamond the
        // two cancelled exactly.
        let step = |from: PagePoint, side: Side| {
            let (dx, dy) = self.flow.side_normal(side);
            let outward = |low: Units, high: Units, sign: i32| match sign {
                sign if sign > 0 => high + Units(clearance.get() * sign),
                sign if sign < 0 => low + Units(clearance.get() * sign),
                _ => Units::ZERO,
            };
            PagePoint {
                x: if dx == 0 { from.x } else { outward(page.x, page.right(), dx) },
                y: if dy == 0 { from.y } else { outward(page.y, page.bottom(), dy) },
            }
        };
        let away = step(out, sides.0);
        let approach = step(back, sides.1);
        // The two sides face different ways, which `resolve` holds an author to, so the two runs
        // leave on perpendicular axes and one corner joins them. Which corner is decided by the
        // axis the route left on.
        let corner = if self.flow.side_normal(sides.0).0 == 0 {
            PagePoint { x: approach.x, y: away.y }
        } else {
            PagePoint { x: away.x, y: approach.y }
        };
        vec![out, away, corner, approach, back]
    }

    /// The same loop drawn as three quarters of one circle, where the theme asks for it.
    ///
    /// The two sides face different ways, so the route turns through three right angles either
    /// way it is drawn; a circle is that turn taken in one sweep. Its quarter points are the two
    /// ends and the two extremes of the bulge, and those four points are the route a backend
    /// without a curve falls back to and the extent the page margin is measured from.
    ///
    /// The circle names its own arriving port. A circle through a given point, leaving square to
    /// the side it is on, meets a perpendicular side at exactly one point, so the arrival follows
    /// from the departure and cannot also be read off the lattice. Where it would land off the
    /// end of that side there is no such circle, and the loop is drawn square instead.
    fn round_loop(
        &self,
        sides: (Side, Side),
        page: PageRect,
        beside: &[PageRect],
    ) -> Option<(Vec<PagePoint>, Turn)> {
        let leaving = self.flow.side_normal(sides.0);
        let arriving = self.flow.side_normal(sides.1);
        if leaving.0 * arriving.0 + leaving.1 * arriving.1 != 0 {
            return None;
        }
        let step = |point: PagePoint, (dx, dy): (i32, i32), by: Units| PagePoint {
            x: point.x + Units(by.get() * dx),
            y: point.y + Units(by.get() * dy),
        };
        let coordinate = |first: i32, second: i32, low: Units, high: Units| {
            let outward = if first == 0 { second } else { first };
            if outward > 0 {
                high
            } else {
                low
            }
        };
        let center = PagePoint {
            x: coordinate(leaving.0, arriving.0, page.x, page.right()),
            y: coordinate(leaving.1, arriving.1, page.y, page.bottom()),
        };
        // The circle sits on the corner the two sides meet at, so it reaches its radius past each
        // of them. Half a cell is the size a loop wants to be, and it gives that up a unit at a
        // time until it stands clear of everything else on the page: a node with room beside it
        // gets the loop the drawing wants, and one hemmed in gets a smaller one rather than a
        // circle that touches its neighbor. Where even the smallest would touch, there is no
        // round loop to draw.
        let air = Units(1);
        let wanted = Units(self.grid.cell_height.get() / 2)
            .min(self.flow.side_length(page, sides.0))
            .min(self.flow.side_length(page, sides.1));
        let radius = (air.get()..=wanted.get())
            .rev()
            .map(Units)
            .find(|&radius| {
                let bounds = Turn { center, radius, clockwise: false }.bounds();
                beside.iter().all(|held| !overlaps(held, &pad(&bounds, air)))
            })?;
        // Both ports follow from the radius: the route leaves the side it leaves a radius from
        // that corner, and arrives on the other side a radius from it the other way.
        let out = step(center, (-arriving.0, -arriving.1), radius);
        let back = step(center, (-leaving.0, -leaving.1), radius);
        // Anticlockwise on a page whose y grows downward turns (dx, dy) into (dy, -dx). The route
        // leaves along the side's normal, so whichever sense gives that tangent is the one.
        let turn = Turn { center, radius, clockwise: false };
        let turn = Turn { clockwise: turn.tangent_at(out) != leaving, ..turn };
        Some((
            vec![out, step(center, leaving, radius), step(center, arriving, radius), back],
            turn,
        ))
    }

    /// A self-loop's corners, and the circle they belong to where the theme draws one.
    fn self_loop(&self, shape: &SelfLoop<'_>) -> (Vec<PagePoint>, Option<Turn>) {
        if shape.round {
            if let Some(drawn) = self.round_loop(shape.sides, shape.page, shape.beside) {
                return (drawn.0, Some(drawn.1));
            }
        }
        (self.square_loop(shape.sides, shape.page, shape.at.0, shape.at.1, shape.ring), None)
    }

    /// Everything one self-loop is drawn from, gathered because it is built twice: once to
    /// reserve the room it takes, and once with the ports the lattice finally gave it.
    fn loop_shape<'b>(
        &self,
        edge: EdgeId,
        node: NodeId,
        page: PageRect,
        at: (PagePoint, PagePoint),
        round: bool,
        beside: &'b [PageRect],
    ) -> SelfLoop<'b> {
        SelfLoop {
            sides: self.loop_sides(
                node,
                edge,
                Sides {
                    leaving: self.document().edge(edge).from_side,
                    arriving: self.document().edge(edge).to_side,
                },
                page,
                beside,
            ),
            at,
            page,
            round,
            ring: self.loop_ring(node, edge).0,
            beside,
        }
    }

    /// The self-loops the theme's round style actually applies to.
    ///
    /// A round loop's radius comes from the grid rather than from where its ports landed, so two
    /// on one corner would be one circle drawn twice. The first between a given pair of sides is
    /// round and the rest are square, which is the drawing saying that only one of them fits.
    fn round_loops(
        &self,
        ends: &[(usize, usize)],
        wanted: &[Sides],
        pages: &[PageRect],
    ) -> Vec<bool> {
        if self.theme().style.loops != LoopStyle::Round {
            return vec![false; ends.len()];
        }
        let mut seen: Vec<(usize, (Side, Side))> = Vec::new();
        ends.iter()
            .enumerate()
            .map(|(index, &(from, to))| {
                if from != to {
                    return false;
                }
                let corner = (
                    from,
                    self.loop_sides(
                        NodeId(from as u32),
                        EdgeId(index as u32),
                        wanted[index],
                        pages[from],
                        &others(from, pages),
                    ),
                );
                let first = !seen.contains(&corner);
                seen.push(corner);
                first
            })
            .collect()
    }

    /// True where both ends of an edge lie under one group whose own flow runs back along the
    /// diagram's axis.
    ///
    /// Such a group's members are laid on the diagram's ranks in reverse, so an edge that reads
    /// forward inside the group counts down rather than up, and the router has to be told which
    /// way forward is or it gives the group's own path the outer channel a back edge gets.
    fn reads_back(&self, from: Attached, to: Attached) -> bool {
        let document = self.document();
        // A region is laid out by the diagram's flow, not by one of its own, so an end on a
        // region reads with the diagram like any node outside a turned group.
        let flow_at = |end: Attached| match end {
            Attached::Node(id) => document.flow_at(id),
            Attached::Group(_) => self.flow,
        };
        let (here, there) = (flow_at(from), flow_at(to));
        here == there
            && here.0.is_vertical() == self.flow.0.is_vertical()
            && here.0 != self.flow.0
    }

    /// The two sides a self-loop touches.
    ///
    /// Section 4.3 sends it out of the outward side and back in by the leading one. A `side`
    /// statement mirrors the first, and a side written on the edge itself names either outright.
    fn loop_clearance(&self) -> Units {
        self.flow.across_gap(&self.grid)
    }

    fn loop_sides(
        &self,
        node: NodeId,
        edge: EdgeId,
        wanted: Sides,
        page: PageRect,
        beside: &[PageRect],
    ) -> (Side, Side) {
        let mirrored = self
            .document()
            .constraints
            .tracks
            .sides
            .iter()
            .find(|rule| rule.value.0 == node)
            .map(|rule| match rule.value.1 {
                quad_model::SideChoice::Left => Side::CrossStart,
                quad_model::SideChoice::Right => Side::CrossEnd,
            });
        // Where the author names no side, successive loops on one node take successive corners.
        // Two on one corner cannot both be drawn: they leave from the same place, turn in the
        // same gutter and come back to the same place, so the second is the first drawn again.
        //
        // A corner with a box beside it is skipped. A loop turns a gutter clear of the side it
        // leaves, and a gutter is exactly the room between two tracks, so a loop on that side
        // lands on the neighbor rather than beside it.
        const CORNERS: &[(Side, Side)] = &[
            (Side::CrossEnd, Side::Leading),
            (Side::CrossEnd, Side::Trailing),
            (Side::CrossStart, Side::Leading),
            (Side::CrossStart, Side::Trailing),
        ];
        let first = self.loop_ring(node, edge).1;
        let free = |corner: &&(Side, Side)| {
            let out = self.flow.side_normal(corner.0);
            let back = self.flow.side_normal(corner.1);
            // Padded, because a loop that ends exactly on a neighbor's edge touches it: the
            // gutter it turns in is the whole of the room between two tracks.
            let room = pad(&reach(page, out, back, self.loop_clearance()), Units(1));
            beside.iter().all(|held| !overlaps(held, &room))
        };
        let taken = CORNERS
            .iter()
            .cycle()
            .skip(first)
            .take(CORNERS.len())
            .find(free)
            .unwrap_or(&CORNERS[first % CORNERS.len()]);
        (wanted.leaving.or(mirrored).unwrap_or(taken.0), wanted.arriving.unwrap_or(taken.1))
    }

    /// The ring a self-loop is drawn on, and the corner of that ring it takes.
    ///
    /// Loops on one node are counted in source order: the first four take the four corners, and
    /// the four after them go round again a gutter further out.
    fn loop_ring(&self, node: NodeId, edge: EdgeId) -> (usize, usize) {
        let earlier = self
            .document()
            .edge_ids()
            .take_while(|id| *id != edge)
            .filter(|id| {
                let other = self.document().edge(*id);
                let document = self.document();
                let (Some(a), Some(b)) =
                    (document.endpoint_node(other.from), document.endpoint_node(other.to))
                else {
                    return false;
                };
                a == b && a == node
            })
            .count();
        (earlier / 4, earlier)
    }

    /// The place a self-loop's two ports sit before the lattice has placed them.
    fn self_loop_at_centers(&self, page: PageRect, sides: (Side, Side)) -> (PagePoint, PagePoint) {
        (self.point_on(page, sides.0), self.point_on(page, sides.1))
    }

    fn point_on(&self, page: PageRect, side: Side) -> PagePoint {
        let along = self.flow.side_center(page, side);
        match self.flow.side_normal(side) {
            (0, 1) => PagePoint { x: along, y: page.bottom() },
            (0, -1) => PagePoint { x: along, y: page.y },
            (1, 0) => PagePoint { x: page.right(), y: along },
            _ => PagePoint { x: page.x, y: along },
        }
    }

    fn size_classes(&self) -> usize {
        let mut seen = self.placed.ranked.sized.span_of_kind.clone();
        seen.sort_unstable();
        seen.dedup();
        seen.len()
    }

    /// Edges joining two nodes an `sameline` names in succession, that did not come out straight.
    fn bent_aligned_edges(&self, edges: &[RoutedEdge]) -> usize {
        let aligned = |from: NodeId, to: NodeId| {
            self.document().constraints.tracks.same_line.iter().any(|rule| {
                rule.value.windows(2).any(|pair| pair == [from, to] || pair == [to, from])
            })
        };
        self.document()
            .edge_ids()
            .filter(|id| {
                let edge = self.document().edge(*id);
                let document = self.document();
                let (Some(from), Some(to)) =
                    (document.endpoint_node(edge.from), document.endpoint_node(edge.to))
                else {
                    return false;
                };
                aligned(from, to) && edges[id.index()].points.len() > 2
            })
            .count()
    }

    /// Ranks holding a different number of nodes from the rank before.
    fn uneven_ranks(&self) -> usize {
        let filled: Vec<usize> = (0..self.placed.ranked.ranks.get())
            .map(|rank| self.placed.ranked.on_rank(Ranks(rank)).len())
            .collect();
        filled.windows(2).filter(|pair| pair[0] != pair[1]).count()
    }

    /// Edges reaching past the next rank.
    fn long_edges(&self) -> usize {
        self.document()
            .edge_ids()
            .filter(|id| {
                let edge = self.document().edge(*id);
                let document = self.document();
                let (Some(from), Some(to)) =
                    (document.endpoint_anchor(edge.from), document.endpoint_anchor(edge.to))
                else {
                    return false;
                };
                let span = self.placed.ranked.rank[to.index()].get()
                    - self.placed.ranked.rank[from.index()].get();
                span.abs() > 1
            })
            .count()
    }

    fn unreachable(&self) -> usize {
        let mut touched = vec![false; self.document().nodes.len()];
        for id in self.document().edge_ids() {
            let edge = self.document().edge(id);
            for endpoint in [edge.from, edge.to] {
                for node in self.document().endpoint_nodes(endpoint) {
                    touched[node.index()] = true;
                }
            }
        }
        touched.iter().filter(|seen| !**seen).count()
    }
}

fn port(on: Attached, slot: ports::Slot) -> Port {
    Port {
        on,
        side: slot.side,
        placed: Placement::Slot { at: slot.index, of: slot.of },
        at: PagePoint { x: slot.at.0, y: slot.at.1 },
    }
}

/// The four bands of ink a rectangle's rule is drawn in, each a gap thick.
fn edges_of(page: PageRect, gap: Units) -> Vec<PageRect> {
    let (w, h) = (page.width, page.height);
    vec![
        PageRect { x: page.x, y: page.y, width: w, height: gap },
        PageRect { x: page.x, y: page.bottom() - gap, width: w, height: gap },
        PageRect { x: page.x, y: page.y, width: gap, height: h },
        PageRect { x: page.right() - gap, y: page.y, width: gap, height: h },
    ]
}

/// The smallest rectangle holding all of them.
fn enclosing(mut boxes: impl Iterator<Item = PageRect>) -> Option<PageRect> {
    let first = boxes.next()?;
    let (mut left, mut top) = (first.x, first.y);
    let (mut right, mut bottom) = (first.right(), first.bottom());
    for page in boxes {
        left = left.min(page.x);
        top = top.min(page.y);
        right = right.max(page.right());
        bottom = bottom.max(page.bottom());
    }
    Some(PageRect { x: left, y: top, width: right - left, height: bottom - top })
}

/// The middle of the route's longest straight run, which is where a label has most room.
/// The distance along its own run a label may step to find room, in whole label heights.
const STEPS_ALONG_A_RUN: i32 = 4;

/// The footprint of one label set beside a run.
///
/// `samestep` is the run's own coordinate on the axis it does not travel along, `at` is how far
/// along it the label is centered, and `out` is the direction it stands off the line in.
fn label_box(
    across: Units,
    at: Units,
    (width, height): (Units, Units),
    out: (i32, i32),
    gap: Units,
    along_flow: bool,
) -> PageRect {
    let (size, reach) = if along_flow { (width, out.0) } else { (height, out.1) };
    let offset = if reach < 0 { Units::ZERO - gap - size } else { gap };
    if along_flow {
        PageRect {
            x: across + offset,
            y: Units(at.get() - height.get() / 2),
            width,
            height,
        }
    } else {
        PageRect {
            x: Units(at.get() - width.get() / 2),
            y: across + offset,
            width,
            height,
        }
    }
}

/// A footprint grown by `by` on every side.
fn pad(rect: &PageRect, by: Units) -> PageRect {
    PageRect {
        x: rect.x - by,
        y: rect.y - by,
        width: rect.width + by * 2,
        height: rect.height + by * 2,
    }
}

/// Each run of a route as a footprint, so a label can be kept off it.
fn run_rects(points: &[PagePoint], thickness: Units) -> Vec<PageRect> {
    points
        .windows(2)
        .map(|pair| {
            let (x, y) = (pair[0].x.min(pair[1].x), pair[0].y.min(pair[1].y));
            PageRect {
                x,
                y,
                width: (pair[0].x.max(pair[1].x) - x).max(thickness),
                height: (pair[0].y.max(pair[1].y) - y).max(thickness),
            }
        })
        .collect()
}

/// True where two footprints share any area at all.
fn overlaps(first: &PageRect, second: &PageRect) -> bool {
    first.x < second.right()
        && second.x < first.right()
        && first.y < second.bottom()
        && second.y < first.bottom()
}

/// A run's length, on whichever axis it travels.
fn span((from, to): (PagePoint, PagePoint)) -> i32 {
    quad_model::span(from, to).get()
}

/// The number of other routes' runs lying alongside this one, near enough that a label beside it
/// would sit between two lines.
///
/// Parallel, overlapping and within `near` on either side. A run with none of these is one the
/// reader can attach a word to without ambiguity.
fn alongside(
    run: (PagePoint, PagePoint),
    edge: usize,
    paths: &[Vec<PagePoint>],
    near: Units,
) -> usize {
    let (from, to) = run;
    let upright = from.x == to.x;
    let (fixed, low, high) = if upright {
        (from.x, from.y.min(to.y), from.y.max(to.y))
    } else {
        (from.y, from.x.min(to.x), from.x.max(to.x))
    };
    paths
        .iter()
        .enumerate()
        .filter(|(other, _)| *other != edge)
        .flat_map(|(_, path)| path.windows(2))
        .filter(|pair| {
            let (theirs, mine) = (pair[0].x == pair[1].x, upright);
            if theirs != mine || pair[0] == pair[1] {
                return false;
            }
            let (their_fixed, their_low, their_high) = if theirs {
                (pair[0].x, pair[0].y.min(pair[1].y), pair[0].y.max(pair[1].y))
            } else {
                (pair[0].y, pair[0].x.min(pair[1].x), pair[0].x.max(pair[1].x))
            };
            (their_fixed - fixed).get().abs() <= near.get()
                && their_low < high
                && low < their_high
        })
        .count()
}

/// The longest stretch of one run that no node covers.
///
/// Nodes are drawn over routes, so a run passing under a shape is not there to the reader, and a
/// label beside the hidden part reads as an annotation on the shape rather than on a line. Where
/// a run is covered end to end there is nothing to clip to, and the whole of it comes back.
fn visible_run(from: PagePoint, to: PagePoint, nodes: &[PageRect]) -> (PagePoint, PagePoint) {
    let upright = from.x == to.x;
    let (fixed, low, high) = if upright {
        (from.x, from.y.min(to.y), from.y.max(to.y))
    } else {
        (from.y, from.x.min(to.x), from.x.max(to.x))
    };
    let mut clear = vec![(low, high)];
    for node in nodes {
        // Only a node the run passes through the middle of hides any of it; one the run meets at
        // an edge is the node it starts or ends on.
        let (edges, covers) = if upright {
            ((node.x, node.right()), (node.y, node.bottom()))
        } else {
            ((node.y, node.bottom()), (node.x, node.right()))
        };
        if fixed <= edges.0 || fixed >= edges.1 {
            continue;
        }
        clear = clear
            .into_iter()
            .flat_map(|(a, b)| [(a, b.min(covers.0)), (a.max(covers.1), b)])
            .filter(|(a, b)| b > a)
            .collect();
    }
    let Some(&(a, b)) = clear.iter().max_by_key(|(a, b)| (*b - *a).get()) else {
        return (from, to);
    };
    let at = |along: Units| {
        if upright {
            PagePoint { x: fixed, y: along }
        } else {
            PagePoint { x: along, y: fixed }
        }
    };
    (at(a), at(b))
}

/// The two counts `quadc lint` leads with: pairs of runs that cross, and pairs drawn on one line.
///
/// An edge the author released with `~>` is left out: it is not on the channel model, so there
/// is no run of it to count, and counting it would report a number the router cannot act on.
fn collisions(edges: &[RoutedEdge]) -> (usize, usize) {
    let runs: Vec<Vec<segment::Segment>> = edges
        .iter()
        .map(|edge| {
            if edge.free {
                return Vec::new();
            }
            let path = occupied(&edge.points, edge.turn);
            segments(&path.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>())
        })
        .collect();
    let (mut crossings, mut shared) = (0, 0);
    for (index, first) in runs.iter().enumerate() {
        for second in &runs[index + 1..] {
            for a in first {
                for b in second {
                    match a.meets(b) {
                        segment::Meeting::Clear => {}
                        segment::Meeting::Crossing => crossings += 1,
                        segment::Meeting::Shared(_) => shared += 1,
                    }
                }
            }
        }
    }
    (crossings, shared)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layer, measure, place};
    use quad_model::resolve;
    use quad_syntax::parse;
    use quad_theme::{FixedMetrics, Theme};

    fn routed(source: &str) -> Layout {
        drawn(source, &Theme::default())
    }

    fn drawn(source: &str, theme: &Theme) -> Layout {
        let document = resolve(&parse(source).expect("parses")).expect("resolves").document;
        let sized = measure(document, theme, &FixedMetrics::new()).expect("sizes");
        route(place(layer(sized).expect("layers")).expect("places")).expect("routes")
    }

    fn round() -> Theme {
        Theme {
            style: quad_theme::Style { loops: LoopStyle::Round, ..Default::default() },
            ..Theme::default()
        }
    }

    /// The theme that keeps none of a corner, so every route that turns is drawn as a curve.
    fn eased() -> Theme {
        Theme {
            style: quad_theme::Style {
                corners: quad_theme::Tightness::BARE,
                ..Default::default()
            },
            ..Theme::default()
        }
    }

    /// Where each edge label was placed, as the box `place_labels` kept clear for it.
    ///
    /// As deep as the type the label is set in, which is what `place_labels` reserved. Read as a
    /// unit deep instead, a test asks whether half a label overlaps something.
    fn label_boxes(layout: &Layout, theme: &Theme) -> Vec<PageRect> {
        layout
            .edges
            .iter()
            .filter_map(|edge| {
                let (run, at) = (edge.label.as_ref()?, edge.label_at?);
                let height = to_units(&layout.grid, theme.label_size).max(Units(1));
                Some(PageRect {
                    x: at.x,
                    y: Units(at.y.get() - height.get() / 2),
                    width: to_units(&layout.grid, run.width),
                    height,
                })
            })
            .collect()
    }

    #[test]
    fn a_lane_title_stands_beside_its_own_band_whichever_way_the_flow_runs() {
        for source in [
            "diagram \"d\" { flow right }\nbox a\nbox b\na -> b\nlane one \"One\" { a }\n\
             lane two \"Two\" { b }",
            "box a\nbox b\na -> b\nlane one \"One\" { a }\nlane two \"Two\" { b }",
        ] {
            let layout = routed(source);
            let at: Vec<PagePoint> =
                layout.lanes.iter().filter_map(|lane| lane.label_at).collect();
            assert_eq!(at.len(), 2, "both bands are named");
            assert_ne!(at[0], at[1], "two titles on one point are one title: {source}");
            for (lane, at) in layout.lanes.iter().zip(&at) {
                let across =
                    if layout.flow.0.is_vertical() { at.x } else { at.y };
                let (low, high) = if layout.flow.0.is_vertical() {
                    (lane.page.x, lane.page.right())
                } else {
                    (lane.page.y, lane.page.bottom())
                };
                assert!(across >= low && across <= high, "the title stands on its own band");
            }
        }
    }

    #[test]
    fn a_port_inside_its_own_cell_does_not_move_the_channel_into_a_box() {
        // A triangle carries its cross-side ports a quarter of the cell in. Turning between two
        // ports rather than between two footprints would put the turn inside a box, and the
        // router would then prefer a route straight through the rank between them.
        let layout = routed("box a\nmark b\nbox c\na -> c\nb -> c\nb -> a");
        for at in [0, 2] {
            assert_eq!(layout.edges[at].points.len(), 2, "edge {at} runs straight");
        }
        let long = &layout.edges[1].points;
        for node in &layout.nodes {
            for pair in long.windows(2) {
                let inside = |p: &PagePoint| {
                    p.x > node.page.x
                        && p.x < node.page.right()
                        && p.y > node.page.y
                        && p.y < node.page.bottom()
                };
                assert!(!inside(&pair[0]) || !inside(&pair[1]), "the long edge goes round");
            }
        }
    }

    #[test]
    fn a_group_that_reads_the_other_way_still_routes_its_own_path_straight() {
        let layout = routed(
            "box a\nbox b\nbox c\na -> b -> c\ngroup back \"Back\" { flow up; a b c }",
        );
        for edge in &layout.edges {
            assert_eq!(edge.points.len(), 2, "one segment: the group's path advances its flow");
            assert_eq!(edge.points[0].x, edge.points[1].x, "and it runs straight along the axis");
            assert!(edge.points[1].y < edge.points[0].y, "upward, the way the group reads");
        }
    }

    #[test]
    fn a_diagram_that_names_itself_gets_a_band_at_the_head_of_the_page_whichever_way_it_runs() {
        for source in [
            "diagram \"Named\" { flow right }\nbox a\nbox b\na -> b\nlane one \"One\" { a b }",
            "diagram \"Named\"\nbox a\nbox b\na -> b\nlane one \"One\" { a b }",
        ] {
            let layout = routed(source);
            let at = layout.title_at.expect("the diagram is named");
            assert!(layout.title_band > Units::ZERO, "the page reserves a band for it: {source}");
            assert!(at.y > Units::ZERO, "the name stands clear of the page edge: {source}");
            assert!(at.y < layout.title_band, "and inside the band: {source}");
            assert!(
                layout.lanes.iter().all(|lane| lane.page.y >= layout.title_band),
                "and no band paints over it: {source}",
            );
            assert!(
                layout.nodes.iter().all(|node| node.page.y >= layout.title_band),
                "and nothing the diagram draws reaches into it: {source}",
            );
        }
    }

    /// The default grid: a 13.5pt name on 16.875pt of leading, over half a line of air, on a 4pt
    /// unit. Half a line rounds up to 3 units and the line itself to 5, so the band is 8.
    #[test]
    fn the_name_band_is_one_line_of_the_title_leading_over_half_a_line_of_air() {
        let layout = routed("diagram \"Named\"\nbox a");
        assert_eq!(layout.title_at.expect("the diagram is named").y, Units(3));
        assert_eq!(layout.title_band, Units(8));
    }

    /// A line is never shorter than the type set on it, so a theme whose leading is tighter than
    /// its face still gets a band its own name fits inside.
    #[test]
    fn the_name_sits_on_a_baseline_inside_the_band_however_tight_the_leading() {
        let tight = Theme::from_toml("[grid]\nleading = \"6pt\"").expect("reads");
        for theme in [Theme::default(), tight] {
            let layout = drawn("diagram \"Named\"\nbox a\nbox b\na -> b", &theme);
            let at = layout.title_at.expect("the diagram is named");
            let baseline = layout.grid.to_points(at.y).get() + theme.title_size.get();
            assert!(
                baseline <= layout.grid.to_points(layout.title_band).get(),
                "a baseline of {baseline} falls past the {:?} band sized for it",
                layout.title_band,
            );
        }
    }

    #[test]
    fn a_lane_band_runs_from_the_foot_of_the_name_band_to_the_foot_of_the_page() {
        let layout = routed(
            "diagram \"Named\"\nbox a\nbox b\na -> b\nlane one \"One\" { a b }",
        );
        let band = layout.lanes[0].page;
        assert_eq!(band.y, layout.title_band, "it starts where the name band ends");
        assert_eq!(band.bottom(), layout.size().1, "and ends at the page foot");
    }

    /// The name is centered across the drawing, so one wider than the drawing would reach past
    /// both its edges if the margin did not grow for it.
    #[test]
    fn the_page_is_wide_enough_for_the_name_it_carries() {
        let layout =
            routed("diagram \"A rather long name for one small box indeed\"\nbox a \"a\"");
        let at = layout.title_at.expect("the diagram is named");
        let run = layout.title.as_ref().expect("the diagram is named");
        let left = layout.grid.to_points(at.x).get();
        assert!(left >= 0, "the name starts on the page, not {left} thousandths off its edge");
        assert!(
            left + run.width.get() <= layout.grid.to_points(layout.size().0).get(),
            "and ends on the page rather than past its right edge",
        );
    }

    #[test]
    fn a_diagram_that_names_itself_nothing_is_a_diagram_that_did_not_name_itself() {
        let empty = routed("diagram \"\"\nbox a\nbox b\na -> b");
        let bare = routed("box a\nbox b\na -> b");
        assert_eq!(empty.title, None, "a name of no words is no name");
        assert_eq!(empty.title_band, Units::ZERO);
        assert_eq!(empty.size(), bare.size(), "and costs the page nothing");
    }

    #[test]
    fn a_diagram_that_does_not_name_itself_carries_no_band_and_no_room_for_one() {
        let named = routed("diagram \"Named\"\nbox a\nbox b\na -> b");
        let bare = routed("box a\nbox b\na -> b");
        assert_eq!(bare.title_band, Units::ZERO, "no name, no band");
        assert_eq!(bare.title_at, None);
        assert_eq!(
            bare.size().1 + named.title_band,
            named.size().1,
            "the band is the whole of what naming the diagram adds to the page",
        );
    }

    /// The band is on the page's vertical axis whatever the flow, so a name under `flow right`
    /// or `flow up` reads at the top of the sheet rather than beside or below the drawing.
    #[test]
    fn the_name_band_grows_the_page_downward_under_every_flow() {
        let body = "box a\nbox b\na -> b\nlane one \"One\" { a b }";
        for flow in ["down", "right", "up", "left"] {
            let named = routed(&format!("diagram \"Named\" {{ flow {flow} }}\n{body}"));
            let bare = routed(&format!("diagram {{ flow {flow} }}\n{body}"));
            assert_eq!(
                named.size().1 - bare.size().1,
                named.title_band,
                "the page grows by the band and by nothing else: flow {flow}",
            );
            assert_eq!(named.size().0, bare.size().0, "and only downward: flow {flow}");
            assert_eq!(
                named.lanes[0].page.y - bare.lanes[0].page.y,
                named.title_band,
                "the lane's band starts at the foot of the title's: flow {flow}",
            );
        }
    }

    #[test]
    fn a_lane_title_stands_clear_of_a_group_that_starts_on_the_first_rank() {
        let layout = routed(
            "box a\nbox b\na -> b\ngroup pair \"Pair\" { a b }\nlane one \"One\" { pair }",
        );
        let title = layout.lanes[0].label_at.expect("the band is named");
        let rule = layout.groups[0].page.y;
        let clear = to_units(&layout.grid, Theme::default().label_size);
        assert!(
            title.y + clear <= rule,
            "the title sits a whole line above the rule the group's label is drawn on",
        );
    }

    #[test]
    fn a_label_stands_beside_the_part_of_its_run_a_shape_does_not_cover() {
        // A choice carries its ports on the corners of its footprint, so the route out of one
        // starts under the diamond and only becomes visible past it.
        let layout = routed(
            "box start \"Start\"\nchoice valid \"Valid?\"\nbox charge \"Charge\"\n\
             start -> valid\nvalid -> charge : yes",
        );
        let at = layout.edges[1].label_at.expect("the label was placed");
        for node in &layout.nodes {
            assert!(
                at.x < node.page.x
                    || at.x > node.page.right()
                    || at.y < node.page.y
                    || at.y > node.page.bottom(),
                "the label stands clear of every footprint, not inside the diamond's",
            );
        }
    }

    #[test]
    fn a_round_loop_is_drawn_on_the_circle_it_names() {
        let layout = drawn("box a \"A\"\na -> a", &round());
        let edge = &layout.edges[0];
        let turn = edge.turn.expect("the theme asks for a circle");
        for point in &edge.points {
            let (dx, dy) = (
                (point.x - turn.center.x).get().abs(),
                (point.y - turn.center.y).get().abs(),
            );
            assert!(
                (dx == turn.radius.get() && dy == 0) || (dy == turn.radius.get() && dx == 0),
                "{point:?} is a quarter point of {turn:?}",
            );
        }
        assert_eq!(edge.points.len(), 4, "three quarters of a circle");
        assert_eq!(edge.to.placed, Placement::OnACurve, "the circle names where it arrives");
        assert_eq!(edge.to.at, *edge.points.last().expect("a corner"));
    }

    #[test]
    fn a_loop_takes_a_corner_with_room_beside_it() {
        // `mid` has a box on its high-track side, and a loop turns exactly one gutter clear of
        // the side it leaves — which is the whole of the room between two tracks. Left there it
        // would land on the neighbor, so it goes round a corner that has room.
        for theme in [Theme::default(), round()] {
            let layout = drawn(
                "box west\nbox mid\nbox east\nwest -> mid\nmid -> mid\nsamestep mid east",
                &theme,
            );
            let loops = layout.edges.iter().find(|edge| edge.from.on == edge.to.on);
            let held = &layout.nodes[2].page;
            for point in &loops.expect("a loop").points {
                assert!(
                    point.x < held.x || point.x > held.right() || point.y < held.y
                        || point.y > held.bottom(),
                    "the loop keeps out of the box beside it",
                );
            }
        }
    }

    /// An arrow naming a group is about the region, so it ends on the rule drawn round it
    /// rather than reaching past it for a member the author did not name (section 5.3).
    #[test]
    fn an_arrow_naming_a_group_ends_on_the_region() {
        let layout = drawn(
            "box source\nbox a\nbox b\na -> b\nsource -> pair\ngroup pair \"Pair\" { a b }",
            &Theme::default(),
        );
        let edge = layout
            .edges
            .iter()
            .find(|edge| matches!(edge.to.on, quad_model::Attached::Group(_)))
            .expect("the arrow ends on the region");
        let region = layout.groups.first().expect("a region").page;
        let end = *edge.points.last().expect("an arrow has an end");
        assert_eq!(end.y, region.y, "the arrow stops on the region's leading rule");
        assert!(end.x >= region.x && end.x <= region.right(), "and along that rule");
        assert!(
            layout.nodes.iter().all(|node| end.y != node.page.y),
            "the arrow reaches no box's own side"
        );
    }

    #[test]
    fn a_round_loop_stands_clear_of_every_other_box() {
        let layout = drawn("box a\nbox b\nb -> a\na -> a", &round());
        let turn = layout.edges.iter().find_map(|edge| edge.turn).expect("a circle");
        let looped = layout.edges.iter().find(|edge| edge.turn.is_some()).expect("a loop").from.on;
        let quad_model::Attached::Node(looped) = looped else { panic!("a loop is on a node") };
        // Its own node is the one box the circle does straddle: it sits on that box's corner.
        for (_, node) in layout.nodes.iter().enumerate().filter(|(at, _)| *at != looped.index()) {
            let held = turn.bounds();
            assert!(
                node.page.x >= held.right()
                    || held.x >= node.page.right()
                    || node.page.y >= held.bottom()
                    || held.y >= node.page.bottom(),
                "the circle stands clear of every box",
            );
        }
    }

    #[test]
    fn two_loops_on_one_node_take_two_corners() {
        for theme in [Theme::default(), round()] {
            let layout = drawn("box a \"A\"\na -> a : one\na -> a : two", &theme);
            let corners: Vec<(quad_geom::Side, quad_geom::Side)> =
                layout.edges.iter().map(|edge| (edge.from.side, edge.to.side)).collect();
            assert_ne!(corners[0], corners[1], "two loops drawn on one corner are one loop");
        }
    }

    #[test]
    fn a_square_loop_is_what_the_house_theme_draws() {
        let layout = routed("box a \"A\"\na -> a");
        assert!(layout.edges[0].turn.is_none());
        for pair in layout.edges[0].points.windows(2) {
            assert!(pair[0].x == pair[1].x || pair[0].y == pair[1].y, "and it is orthogonal");
        }
    }

    #[test]
    fn a_label_never_lies_on_a_box_or_on_another_label() {
        let layout = routed(
            "box a \"Check\"\nbox b \"Charge\"\nbox c \"Reject\"\n\
             a -> b : yes\na -> c : no\nb -> c : refund",
        );
        let labels = label_boxes(&layout, &Theme::default());
        assert_eq!(labels.len(), 3, "every label was placed");
        for (index, label) in labels.iter().enumerate() {
            for node in &layout.nodes {
                assert!(!overlaps(&node.page, label), "label {index} lies on a box");
            }
            for other in &labels[index + 1..] {
                assert!(!overlaps(other, label), "label {index} lies on another label");
            }
        }
    }

    fn at(x: i32, y: i32) -> PagePoint {
        PagePoint { x: Units(x), y: Units(y) }
    }

    #[test]
    fn a_run_knows_what_is_alongside_it() {
        let paths = vec![
            vec![at(10, 0), at(10, 40)],
            vec![at(11, 10), at(11, 30)],
            vec![at(20, 0), at(20, 40)],
            vec![at(0, 50), at(40, 50)],
        ];
        let mine = (at(10, 0), at(10, 40));
        assert_eq!(alongside(mine, 0, &paths, Units(4)), 1, "the run a unit over counts");
        assert_eq!(alongside(mine, 0, &paths, Units(1)), 1, "and at exactly a unit");
        assert_eq!(alongside(mine, 0, &paths, Units(0)), 0, "nothing is alongside at zero");
        // The far run is out of reach and the crossing one runs the other way.
        assert_eq!(alongside(mine, 0, &paths, Units(9)), 1);
        assert_eq!(alongside((at(0, 50), at(40, 50)), 3, &paths, Units(9)), 0);
    }

    #[test]
    fn a_label_names_the_run_it_stands_nearest() {
        // Three back edges onto one node share a corridor, so a label there sits between two
        // lines with nothing to say which it belongs to. Whatever run each label ends up beside,
        // its own route has to be the nearest thing to it.
        let source = "box a\nbox b\nbox c\nbox d\na -> b -> c -> d\n\
                      d -> a : first\nd -> b : second\nd -> c : third\n\
                      sameline a b c d";
        let layout = routed(source);
        let paths: Vec<Vec<PagePoint>> =
            layout.edges.iter().map(|edge| occupied(&edge.points, edge.turn)).collect();
        let reach = |at: PagePoint, path: &[PagePoint]| {
            path.windows(2)
                .filter(|pair| pair[0] != pair[1])
                .map(|pair| {
                    let (low, high) = (pair[0], pair[1]);
                    let (x, y) = (
                        at.x.get().clamp(low.x.get().min(high.x.get()), low.x.get().max(high.x.get())),
                        at.y.get().clamp(low.y.get().min(high.y.get()), low.y.get().max(high.y.get())),
                    );
                    (at.x.get() - x).abs() + (at.y.get() - y).abs()
                })
                .min()
                .unwrap_or(i32::MAX)
        };
        for (index, edge) in layout.edges.iter().enumerate() {
            let (Some(at), true) = (edge.label_at, edge.label.is_some()) else { continue };
            let own = reach(at, &paths[index]);
            let nearest_other = paths
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index)
                .map(|(_, path)| reach(at, path))
                .min()
                .expect("another route");
            assert!(own <= nearest_other, "label {index} stands nearer another route than its own");
        }
    }

    /// A curve crosses the space where two runs met, which is where a label beside either of
    /// them would otherwise sit. Placement reads the room each curve takes, so a diagram with
    /// room for its labels keeps every one of them off the line it names.
    #[test]
    fn a_label_never_lies_on_the_curve_easing_a_corner() {
        let source = "box a \"Check\"\nbox b \"Charge\"\nbox c \"Reject\"\n\
                      a -> b : yes\na -> c : no\nb -> c : refund";
        let layout = drawn(source, &eased());
        let labels = label_boxes(&layout, &eased());
        assert_eq!(labels.len(), 3, "every label was placed");
        let curves: Vec<PageRect> = layout
            .edges
            .iter()
            .flat_map(|edge| {
                quad_model::Path::of(&edge.points, quad_theme::Tightness::BARE)
                    .curved()
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(!curves.is_empty(), "the diagram has a corner to ease");
        for (index, label) in labels.iter().enumerate() {
            for curve in &curves {
                assert!(!overlaps(curve, label), "label {index} lies on a curve");
            }
        }
    }

    /// I5 pins a straight-through edge to the middle of the side it meets, so a second edge
    /// arriving there could only sit off center beside it. It goes to a side of its own instead,
    /// and both read as centered.
    #[test]
    fn an_edge_keeps_off_a_side_a_straight_edge_already_holds() {
        let layout = routed(
            "box a \"Request\"\nchoice q \"In cache?\"\nbox f \"Fetch\"\nbox s \"Store\"\n\
             end done \"Serve\"\na -> q\nq -> done : yes\nq -> f : no\nf -> s\ns -> done",
        );
        let arriving: Vec<Side> =
            layout.edges.iter().filter(|e| e.to.on == quad_model::Attached::Node(NodeId(4)))
                .map(|e| e.to.side).collect();
        assert_eq!(arriving.len(), 2, "two edges reach the last box");
        assert_ne!(arriving[0], arriving[1], "so they do not share one side");
    }

    /// A route that runs through a box it does not join is charged, and one that runs through a
    /// box it *does* join was not — an edge leaving the far side of its own node and arriving at
    /// the far side of the other is straight, orthogonal, and passes through both shapes, so no
    /// invariant sees it either.
    #[test]
    fn no_route_runs_through_either_box_it_joins() {
        for source in [
            "a -> b -> c",
            "box a\nbox b\nbox c\na -> b\na -> c",
            "box s \"Submit\"\nbox c \"Check\"\nbox p \"Pay\"\n\
             box r \"Refund\"\nbox x \"Cancel\"\nbox d \"Closed\"\n\
             s -> c -> p\nr -> x -> d\ngroup u \"Unwinding\" { flow up; r x d }\n\
             lane f \"Forward\" { s c p }\nlane b \"Back out\" { u }",
        ] {
            let layout = routed(source);
            for (index, edge) in layout.edges.iter().enumerate() {
                let ends = [edge.from.at, edge.to.at];
                for pair in edge.points.windows(2) {
                    let run = segment::Segment::new(
                        (pair[0].x, pair[0].y),
                        (pair[1].x, pair[1].y),
                    );
                    for node in &layout.nodes {
                        let _ = &ends;
                        assert!(
                            !run.cuts_through(&node.page),
                            "edge {index} runs through a box it joins: {:?}",
                            edge.points
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_chain_on_one_track_routes_straight() {
        let layout = routed("a -> b -> c");
        for edge in &layout.edges {
            assert_eq!(edge.points.len(), 2, "one segment, so I5 holds");
            assert_eq!(edge.points[0].x, edge.points[1].x, "and it is vertical");
        }
    }

    #[test]
    fn every_run_is_axis_parallel() {
        let layout = routed("box a\nbox b\nbox c\na -> b\na -> c");
        for edge in &layout.edges {
            for pair in edge.points.windows(2) {
                assert!(pair[0].x == pair[1].x || pair[0].y == pair[1].y);
            }
        }
    }

    #[test]
    fn a_node_off_to_the_side_is_left_by_that_side() {
        // `sameline` pulls alpha onto gamma's track, and source order keeps beta — alpha's first
        // successor — on the near side of it, so the fan leaves by two different sides.
        let layout = routed("box alpha\nbox beta\nbox gamma\nalpha -> beta\nalpha -> gamma\nsameline alpha gamma");
        assert_eq!(layout.edges[0].from.side, Side::CrossStart, "beta stands off to the left");
        assert_eq!(layout.edges[1].from.side, Side::Trailing, "gamma stands under alpha");
    }

    #[test]
    fn a_node_in_the_way_keeps_the_route_off_the_side() {
        // The Recover to Done edge of the decision-join example: leaving sideways would run
        // through the box beside it, so it leaves the bottom instead.
        let layout = routed(
            "box start\nchoice ok\nbox carry\nbox recover\nend done\n\
             start -> ok\nok -> carry\nok -> recover\ncarry -> done\nrecover -> done",
        );
        let recover_to_done = layout.edges.last().expect("the last edge");
        assert_eq!(recover_to_done.from.side, Side::Trailing);
        for pair in recover_to_done.points.windows(2) {
            let run = segment::Segment::new((pair[0].x, pair[0].y), (pair[1].x, pair[1].y));
            for node in &layout.nodes {
                assert!(!run.cuts_through(&node.page), "no run cuts a footprint");
            }
        }
    }

    #[test]
    fn a_fan_of_five_crosses_nothing() {
        let layout = routed(
            "box parent\nbox a\nbox b\nbox c\nbox d\nbox e\n\
             parent -> a\nparent -> b\nparent -> c\nparent -> d\nparent -> e",
        );
        assert_eq!(layout.metrics.crossings, 0);
        for edge in &layout.edges {
            for pair in edge.points.windows(2) {
                let run = segment::Segment::new((pair[0].x, pair[0].y), (pair[1].x, pair[1].y));
                for node in &layout.nodes {
                    assert!(!run.cuts_through(&node.page));
                }
            }
        }
    }

    #[test]
    fn parallel_edges_take_one_slot_each() {
        let layout = routed("a -> b : one\na -> b : two");
        assert_ne!(layout.edges[0].from.index(), layout.edges[1].from.index());
        assert_ne!(layout.edges[0].from.at, layout.edges[1].from.at);
    }

    #[test]
    fn a_self_loop_takes_a_slot_on_each_of_two_sides() {
        let layout = routed("box a\nbox b\na -> a : retry\na -> b");
        let loop_edge = &layout.edges[0];
        assert_eq!(loop_edge.from.on, loop_edge.to.on);
        assert_ne!(loop_edge.from.side, loop_edge.to.side);
        assert!(loop_edge.points.len() >= 4);
    }

    #[test]
    fn an_edge_label_travels_with_its_route() {
        let layout = routed("box a\nbox b\nbox c\na -> b : yes\na -> c");
        assert_eq!(layout.edges[0].label.as_ref().map(|run| run.text.as_str()), Some("yes"));
        assert!(layout.edges[0].label_at.is_some());
        assert!(layout.edges[1].label_at.is_none());
    }

    #[test]
    fn an_arrow_written_both_ways_says_so() {
        let layout = routed("a <-> b");
        assert!(layout.edges[0].both_ways);
        assert!(!routed("a -> b").edges[0].both_ways);
    }

    #[test]
    fn a_free_edge_is_drawn_as_the_line_it_asked_for() {
        // Section 5.3: `~>` releases the edge from I5, so it may slant where an ordinary edge
        // would have to turn.
        let free = routed("box a\nbox b\nbox c\na -> b\na ~> c");
        let slanted = &free.edges[1];
        assert_eq!(slanted.points.len(), 2, "one run, corner to corner");
        assert!(slanted.free);
        assert_ne!(slanted.points[0].x, slanted.points[1].x, "and it is not axis-parallel");
        assert_ne!(slanted.points[0].y, slanted.points[1].y);
    }

    #[test]
    fn a_dashed_arrow_says_so() {
        assert!(routed("a --> b").edges[0].dashed);
    }

    #[test]
    fn lanes_span_the_whole_diagram() {
        let layout =
            routed("box a\nbox b\na -> b\nlane one \"One\" { a }\nlane two \"Two\" { b }");
        assert_eq!(layout.lanes.len(), 2);
        assert!(layout.lanes[0].page.height > Units::ZERO);
    }

    #[test]
    fn an_aligned_edge_that_came_out_straight_is_not_counted() {
        // I5 holds an aligned path's edges straight and `place` refuses an `sameline` whose members cannot
        // share a track, so this count is a guard: it reads zero, and an author who sees it read
        // anything else has found a compiler that let a promise slip.
        assert_eq!(routed("box a\nbox b\na -> b\nsameline a b").metrics.bent_aligned_edges, 0);
        // A bent edge between boxes no `sameline` named is not the count's business either.
        let bent = routed("box a\nbox b\nbox c\na -> b\na -> c");
        assert!(bent.edges.iter().any(|edge| edge.points.len() > 2), "one of them bends");
        assert_eq!(bent.metrics.bent_aligned_edges, 0);
    }

    #[test]
    fn a_rank_holding_a_different_number_is_counted() {
        assert_eq!(routed("box a\nbox b\na -> b").metrics.uneven_ranks, 0);
        assert_eq!(routed("box a\nbox b\nbox c\na -> b\na -> c").metrics.uneven_ranks, 1);
    }

    #[test]
    fn an_edge_past_the_next_rank_is_counted() {
        assert_eq!(routed("box a\nbox b\na -> b").metrics.long_edges, 0);
        let skipping = routed("box a\nbox b\nbox c\na -> b -> c\na -> c");
        assert_eq!(skipping.metrics.long_edges, 1);
    }

    #[test]
    fn a_lane_band_reaches_past_its_members_and_meets_the_next_exactly() {
        let layout = routed(
            "box a \"A\"\nbox b \"B\"\na -> b\nlane one \"One\" { a }\nlane two \"Two\" { b }",
        );
        let [first, second] = &layout.lanes[..] else { panic!("two bands") };
        for (band, member) in [(first, 0), (second, 1)] {
            let node = &layout.nodes[member];
            let (left, right) = (node.page.x - band.page.x, band.page.right() - node.page.right());
            assert!(left > Units::ZERO, "the band reaches past its member");
            assert_eq!(left, right, "by the same on both sides");
            assert!(band.page.y < node.page.y, "and above");
            assert!(band.page.bottom() > node.page.bottom(), "and below");
        }
        // An even gutter halves exactly and the two bands meet on one line; an odd one leaves a
        // unit of bare page between them. Either way the inset is the same on both sides.
        let between = second.page.x - first.page.right();
        assert!(between >= Units::ZERO, "the bands do not overlap");
        let inset = layout.nodes[0].page.x - first.page.x;
        assert_eq!(inset * 2 + between, layout.grid.gutter, "which is the rest of the gutter");
    }

    #[test]
    fn a_group_encloses_its_members() {
        let layout = routed("box a\nbox b\na -> b\ngroup pair \"Pair\" { a b }");
        let group = layout.groups.first().expect("a group");
        for member in [0usize, 1] {
            let page = layout.nodes[member].page;
            assert!(group.page.x <= page.x && group.page.right() >= page.right());
            assert!(group.page.y <= page.y && group.page.bottom() >= page.bottom());
        }
    }

    #[test]
    fn lint_counts_what_section_5_6_asks_for() {
        let layout = routed("box a\nbox b\nbox lonely\na -> b");
        assert_eq!(layout.metrics.unreachable_nodes, 1);
        assert!(layout.metrics.size_classes >= 1);
    }

    #[test]
    fn routing_the_same_source_twice_gives_the_same_geometry() {
        let source = "box a\nbox b\nbox c\na -> b\na -> c";
        assert_eq!(routed(source), routed(source));
    }

    #[test]
    fn every_flow_direction_routes_the_same_graph() {
        for flow in ["down", "right", "up", "left"] {
            let layout = routed(&format!(
                "diagram \"d\" {{ flow {flow} }}\nbox a\nbox b\nbox c\na -> b\na -> c"
            ));
            for edge in &layout.edges {
                for pair in edge.points.windows(2) {
                    assert!(
                        pair[0].x == pair[1].x || pair[0].y == pair[1].y,
                        "{flow} produced a diagonal"
                    );
                }
            }
        }
    }
}

