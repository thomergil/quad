//! Choosing a route for every edge.
//!
//! The sides an edge leaves by and arrives at, where it turns and what shape it
//! takes are one decision, not four. Splitting them is what makes each rule contradict the
//! others: a rule that picks a side cannot know whether the route it implies runs through a
//! node, and a rule that picks a shape cannot go back and choose a different side.
//!
//! So every legal route is generated and scored, and the best one wins. The score is
//! lexicographic — a route that cuts through a node loses to one that does not, however many
//! bends it saves — which is what lets the rules live in one place with no weights to tune.

use crate::route::segment::{segments, Meeting, Segment};
use quad_geom::{Flow, PageRect, Side, Units};
use quad_model::{Outline, Shape};

/// One end of an edge: the side of the footprint the route touches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct End {
    pub side: Side,
    /// The center of that side, which is where the route is scored from. `ports` moves it onto
    /// the lattice afterwards, along the side, which changes no crossing this scored.
    pub at: (Units, Units),
}

/// A route chosen for one edge.
///
/// The corners are not stored, because the ports move once `ports` puts them on their lattice
/// and every corner follows them. This stores the one thing the router chose that the
/// ports cannot imply: where a route that turns twice runs between its turns.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Plan {
    pub from: End,
    pub to: End,
    pub channel: Option<Units>,
}

impl Plan {
    /// The corners of this route, given where its two ports ended up.
    ///
    /// Total over any pair of ports on the two sides it chose, because the lattice moves both
    /// after the route is picked and a second edge onto a side that also carries a self-loop can
    /// separate two ports the route was scored as joining straight. A route that no longer lines
    /// up turns twice rather than running diagonally.
    pub fn corners(
        &self,
        flow: Flow,
        from_at: (Units, Units),
        to_at: (Units, Units),
    ) -> Vec<(Units, Units)> {
        let out_horizontal = flow.side_normal(self.from.side).0 != 0;
        let in_horizontal = flow.side_normal(self.to.side).0 != 0;

        if out_horizontal != in_horizontal {
            let corner = if out_horizontal { (to_at.0, from_at.1) } else { (from_at.0, to_at.1) };
            return vec![from_at, corner, to_at];
        }
        let lines_up =
            if out_horizontal { from_at.1 == to_at.1 } else { from_at.0 == to_at.0 };
        if lines_up {
            return vec![from_at, to_at];
        }
        let channel = self.channel.unwrap_or_else(|| {
            let (first, last) =
                if out_horizontal { (from_at.0, to_at.0) } else { (from_at.1, to_at.1) };
            Units((first.get() + last.get()) / 2)
        });
        if out_horizontal {
            vec![from_at, (channel, from_at.1), (channel, to_at.1), to_at]
        } else {
            vec![from_at, (from_at.0, channel), (to_at.0, channel), to_at]
        }
    }

    pub fn segments(&self, flow: Flow) -> Vec<Segment> {
        segments(&self.corners(flow, self.from.at, self.to.at))
    }

    /// True where this route joins two footprints facing each other, so I5 holds it straight.
    pub fn is_straight(&self) -> bool {
        self.channel.is_none() && self.from.side.opposite() == self.to.side
    }
}

/// The distance a route travels along a side, and away from it, before it turns.
///
/// Both are read walking outward from that end, so the far end of an edge is read backwards: the
/// question either way is what the route does once it is clear of the node. The two answers are
/// what order the endpoints sharing a side.
pub fn outward_from(
    flow: Flow,
    side: Side,
    corners: &[(Units, Units)],
    from_the_start: bool,
) -> (Units, Units) {
    let mut outward = corners.to_vec();
    if !from_the_start {
        outward.reverse();
    }
    let on_x = flow.slots_run_along_x(side);
    let along = |point: &(Units, Units)| if on_x { point.0 } else { point.1 };
    let away = |point: &(Units, Units)| if on_x { point.1 } else { point.0 };

    let start_along = along(&outward[0]);
    let start_away = away(&outward[0]);
    let moved =
        outward.iter().map(along).find(|value| *value != start_along).unwrap_or(start_along);
    let turned = outward
        .iter()
        .skip(1)
        .map(away)
        .find(|value| *value != start_away)
        .unwrap_or(start_away);
    (moved, Units((turned - start_away).get().abs()))
}

/// Everything the router must know about a footprint to route to and from it.
#[derive(Clone, Copy)]
pub struct Box2 {
    pub page: PageRect,
    pub shape: Shape,
    /// True where `covers` set this node's extent, so its long sides carry a slot per track it
    /// covers rather than the centered lattice every other side uses (section 4.3).
    pub covers: bool,
    /// The rank it sits on, which is how the router tells an edge that advances the flow from
    /// one that runs back against it. The two are read in opposite shapes.
    pub rank: i32,
}

/// Everything the router weighs, in the order it weighs it.
///
/// Lexicographic rather than a weighted sum: the orders of magnitude between "runs through a
/// node" and "one more bend" are not something a weight can express honestly, and a weighted
/// sum invites tuning every time a diagram looks wrong.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Cost {
    /// Footprints the route runs through. A route that does this is barely a route.
    cuts: i32,
    /// Runs an edge that does not advance the flow lays in the corridor the flow itself uses.
    /// One drawn there sits beside the path forward and is read as part of it, so section 8.1
    /// step 3 sends a back edge round the outside instead.
    against: i32,
    /// The distance it runs along a channel another edge is already using.
    ///
    /// Above the crossings, because two runs in one channel are drawn as one line and the
    /// reader does not see the second edge at all. A crossing is a point they can read past.
    shared: i32,
    /// Edges already routed that this one crosses.
    crossings: i32,
    bends: i32,
    /// Ends of this route landing on a side that already carries a straight-through edge.
    ///
    /// I5 pins a straight-through edge to the middle of the side it meets, so whatever joins it
    /// there can only sit lopsided beside it, and the side reads as one centered arrow and one
    /// pushed aside. A fan with no straight edge among it is already even about the side's center
    /// (I6), so this never fires on one.
    beside_straight: i32,
    /// The distance the route departs from the shape its direction is read in. An edge that advances
    /// the flow is read down out of one rank and into the top of the next, so arriving anywhere
    /// but the leading side costs more than leaving by a cross side: "into the top" is what tells
    /// a reader the rank advanced. An edge that runs back against the flow is read the opposite
    /// way, out of the side and around, because a back edge drawn between the ranks runs in the
    /// same gutter as the path forward and is mistaken for it (section 8.1 step 3).
    unconventional: i32,
    length: i32,
    /// The cross side a route that could take either one takes. Ties go to the
    /// outward side — east under `flow down` — which is the side section 4.3 sends a self-loop
    /// out of, so a loop and a back edge on one node read as one gesture.
    inward: i32,
    /// Twice the distance from the channel a route turns in to the middle of its gutter. Without
    /// it the run between two turns was drawn hard against the footprint it left.
    off_center: i32,
}

/// Routes every edge in turn, each one avoiding what the ones before it laid down.
///
/// Source order decides who chooses first, which is the tie-break section 6.3 makes binding, so
/// the same diagram always routes the same way.
pub struct Router<'a> {
    /// The count of `boxes` that are shapes rather than regions.
    solid: usize,
    flow: Flow,
    grid_gutter: Units,
    boxes: &'a [Box2],
    routed: Vec<Laid>,
    /// The sides already carrying a straight-through edge, with the pair of footprints that put
    /// it there. I5 pins such an edge to the middle of its side — but only where it is alone
    /// between its two nodes, so the pair is kept and an edge parallel to it is not charged.
    straight_sides: Vec<(usize, Side, (usize, usize))>,
}

/// What one side costs the end of a route that reads in a given direction.
///
/// An edge that advances the flow is read out of the trailing side and into the leading one, so
/// "into the top" is what tells a reader the rank advanced. A cross side is the second choice: a
/// successor standing off to one side is left by that side rather than dropped into the gutter and
/// doubled back. The along-flow side facing the wrong way is worse than either — a route out of the
/// leading side that then runs forward, or into the trailing side having come up from under it,
/// reads as running against the flow it is part of.
///
/// An edge that does not advance the flow reads the opposite way round, out of a cross side and
/// around, so for it a cross side is free and both along-flow sides cost the same.
///
/// `reads_back` swaps the two along-flow sides. A group that declares a flow running back along
/// the diagram's axis has its members laid on the diagram's ranks in reverse, so an edge that
/// advances inside it leaves by the side the diagram calls leading and arrives at the trailing
/// one — the page's top and bottom the other way about.
fn off_the_shape(side: Side, advances: bool, arriving: bool, reads_back: bool) -> i32 {
    if !advances {
        return i32::from(side.runs_across_flow());
    }
    let facing = if arriving != reads_back { Side::Leading } else { Side::Trailing };
    if side == facing {
        0
    } else if side.runs_across_flow() {
        2
    } else {
        1
    }
}

/// Whether an edge advances the flow that governs it.
///
/// Ranks count along the diagram's flow, and a group may declare its own. Where that group's flow
/// runs back along the same axis, its members are laid on the diagram's ranks in reverse, so an
/// edge that reads forward inside the group counts down rather than up. Reading it the other way
/// gives the group's own path the outer channel a back edge gets, which is what put a loop round
/// the outside of a lane that reads upward.
fn advances(to: i32, from: i32, reads_back: bool) -> bool {
    if reads_back {
        to < from
    } else {
        to > from
    }
}

/// A run already on the page, with what the router needs to weigh a later route against it.
struct Laid {
    touches: Touches,
    run: Segment,
}

/// The node sides one run of a route touches: the side its route leaves by, the side it arrives
/// at, or both where the route is a single run between them.
///
/// `plan` works from side centers, so at planning time every route leaving one side starts at the
/// same point and those runs lie on one another. I6 gives each of them a slot of its own
/// afterwards, so that overlap is an artifact of the planning coordinates rather than ink: two
/// runs touching one node side are not charged for it. Two runs touching different sides are ink,
/// and are.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Touches {
    leaving: Option<(usize, Side)>,
    arriving: Option<(usize, Side)>,
}

impl Touches {
    /// The sides the run at `index` of a route of `runs` runs touches.
    fn of(index: usize, runs: usize, leaving: (usize, Side), arriving: (usize, Side)) -> Self {
        let last = runs.saturating_sub(1);
        // A route drawn as one run leaves a port and arrives at one, so it touches both sides.
        // Reading the two ends as alternatives loses whichever the index did not name, and a
        // straight edge was then charged for the port every edge on that side starts at.
        Self { leaving: (index == 0).then_some(leaving), arriving: (index == last).then_some(arriving) }
    }

    /// True where the two runs both touch one node side.
    fn share_a_side(self, other: Self) -> bool {
        [self.leaving, self.arriving]
            .iter()
            .flatten()
            .any(|side| [other.leaving, other.arriving].iter().flatten().any(|theirs| side == theirs))
    }
}

impl<'a> Router<'a> {
    /// `solid` is how many of `boxes` are shapes drawn on the page. The rest are the regions
    /// drawn round groups, which an edge may end on but never has to go round: a rule is not ink
    /// a line can hide behind, and every arrow into a group crosses one to reach what it holds.
    pub fn new(flow: Flow, grid_gutter: Units, boxes: &'a [Box2], solid: usize) -> Self {
        Self { flow, grid_gutter, boxes, solid, routed: Vec::new(), straight_sides: Vec::new() }
    }

    /// The best route between two footprints, or `None` where the two are the same one.
    ///
    /// A self-loop is a different shape with its own rule in section 4.3, so it is not routed
    /// here; the caller builds it.
    pub fn route(
        &mut self,
        from: usize,
        to: usize,
        wanted: Sides,
        reads_back: bool,
    ) -> Option<Plan> {
        if from == to {
            return None;
        }
        let best = self
            .candidates(from, to, wanted)
            .into_iter()
            .map(|plan| (self.cost(&plan, from, to, reads_back), plan))
            .min_by(|(a, _), (b, _)| a.cmp(b))
            .map(|(_, plan)| plan)?;
        if best.is_straight() {
            self.straight_sides.push((from, best.from.side, (from, to)));
            self.straight_sides.push((to, best.to.side, (from, to)));
        }
        self.routed.extend(laid(
            best.segments(self.flow),
            (from, best.from.side),
            (to, best.to.side),
        ));
        Some(best)
    }

    /// Records a route the caller built rather than chose, so later edges route around it.
    ///
    /// `sides` are the two sides the loop leaves and returns by. Its first and last runs touch
    /// them the way every other route's first and last runs touch its own.
    pub fn reserve(&mut self, node: usize, sides: (Side, Side), corners: &[(Units, Units)]) {
        self.routed.extend(laid(segments(corners), (node, sides.0), (node, sides.1)));
    }

    /// Every route worth scoring: each pair of sides the two shapes can carry, and for the ones
    /// that must turn twice, each channel in the gutter between them.
    fn candidates(&self, from: usize, to: usize, wanted: Sides) -> Vec<Plan> {
        let mut out = Vec::new();
        for leaving in wanted.leaving.map_or(SIDES.to_vec(), |side| vec![side]) {
            for arriving in wanted.arriving.map_or(SIDES.to_vec(), |side| vec![side]) {
                let start = self.side_center(from, leaving);
                let end = self.side_center(to, arriving);
                for channel in self.channels_between(from, to, leaving, arriving, start, end) {
                    out.push(Plan {
                        from: End { side: leaving, at: start },
                        to: End { side: arriving, at: end },
                        channel,
                    });
                }
            }
        }
        out
    }

    fn side_center(&self, node: usize, side: Side) -> (Units, Units) {
        let box2 = self.boxes[node];
        port_on_outline(self.flow, box2, side, Units::ZERO)
    }

    /// The channels a route between these two sides may turn in.
    ///
    /// Where the two sides face different axes the corner is forced and there is nothing to
    /// choose, so this yields a single `None`. Where they face the same axis the route turns
    /// twice, and where it runs between those turns is the router's one degree of freedom.
    fn channels_between(
        &self,
        from: usize,
        to: usize,
        leaving: Side,
        arriving: Side,
        start: (Units, Units),
        end: (Units, Units),
    ) -> Vec<Option<Units>> {
        let out_horizontal = self.flow.side_normal(leaving).0 != 0;
        let in_horizontal = self.flow.side_normal(arriving).0 != 0;
        if out_horizontal != in_horizontal {
            return vec![None];
        }
        if (out_horizontal && start.1 == end.1) || (!out_horizontal && start.0 == end.0) {
            // The two ports already line up along the axis the route runs, so it is straight.
            return vec![None];
        }
        let span = self.gutter_span(from, to, leaving, arriving, out_horizontal);
        self.channels(leaving, span, out_horizontal).into_iter().map(Some).collect()
    }

    /// The two ends of the gutter a route turning twice between these sides may turn in, measured
    /// at the footprints rather than the ports: a slanted outline holds its port inside the cell.
    fn gutter_span(
        &self,
        from: usize,
        to: usize,
        leaving: Side,
        arriving: Side,
        out_horizontal: bool,
    ) -> (Units, Units) {
        (
            self.cell_edge(from, leaving, out_horizontal),
            self.cell_edge(to, arriving, out_horizontal),
        )
    }

    /// The place a footprint's own cell ends on the side it is leaving or arriving by.
    fn cell_edge(&self, node: usize, side: Side, horizontal: bool) -> Units {
        let page = self.boxes[node].page;
        let normal = self.flow.side_normal(side);
        match (horizontal, if horizontal { normal.0 } else { normal.1 }) {
            (true, outward) if outward > 0 => page.right(),
            (true, _) => page.x,
            (false, outward) if outward > 0 => page.bottom(),
            (false, _) => page.y,
        }
    }

    /// The channels a route may turn in, between the two points it runs between.
    ///
    /// Section 4.4 makes a gutter a corridor holding channels at fixed offsets, so these are the
    /// whole-unit positions inside it. A route that has to double back turns outside instead.
    fn channels(&self, leaving: Side, span: (Units, Units), horizontal: bool) -> Vec<Units> {
        let (first, last) = span;
        let (low, high) = if first <= last { (first, last) } else { (last, first) };
        let width = (high - low).get();
        if width <= 1 {
            // There is no room between the two ports to turn in — they double back on one another,
            // or they stand a single unit apart because one of them sits on a slanted outline. So
            // the route turns clear of both footprints instead, in the outer corridor section 8.1
            // step 3 reserves for a back edge. Which way is clear is the way the leaving side
            // faces, so a route out of the low-track side turns short of both rather than a
            // gutter's width inside them.
            //
            // The corridor is a gutter like any other and holds a gutter's worth of channels, so
            // back edges on one side nest instead of being drawn along one line. Offering only
            // the innermost left every one of them the same answer, and a diagram with three
            // back edges drew them as one.
            //
            // Dropping this case leaves the pair of sides with no route at all, and the router
            // then picks the best of what is left — which, for two nodes with a third between
            // them, was a line straight through the third.
            let normal = self.flow.side_normal(leaving);
            let outward = if horizontal { normal.0 } else { normal.1 };
            let inner = if outward < 0 { low - self.grid_gutter } else { high + self.grid_gutter };
            let step = if outward < 0 { -1 } else { 1 };
            // A route needs no more channels than there are runs to keep clear of, so the
            // corridor is offered that many rather than its full width. The width is the
            // author's `gutter`, which a `grid` block sets to any whole number, and reading it
            // as a count made a one-token edit ask for a vector of two billion.
            let depth = self.grid_gutter.get().min(self.routed.len() as i32 + 1);
            return (0..depth).map(|out| inner + Units(step * out)).collect();
        }
        (1..width).map(|offset| low + Units(offset)).collect()
    }

    /// The gutter between two footprints along the flow, across the width the two cover, for an
    /// edge that does not advance the flow. `None` for one that does, which is what that corridor
    /// is for.
    fn corridor(&self, from: usize, to: usize, reads_back: bool) -> Option<PageRect> {
        if advances(self.boxes[to].rank, self.boxes[from].rank, reads_back) {
            return None;
        }
        let (a, b) = (self.boxes[from].page, self.boxes[to].page);
        let on_x = self.flow.side_normal(Side::Trailing).0 != 0;
        let (near, far) = if on_x {
            (a.right().min(b.right()), a.x.max(b.x))
        } else {
            (a.bottom().min(b.bottom()), a.y.max(b.y))
        };
        if far <= near {
            return None;
        }
        let (low, high) = if on_x {
            (a.y.min(b.y), a.bottom().max(b.bottom()))
        } else {
            (a.x.min(b.x), a.right().max(b.right()))
        };
        Some(if on_x {
            PageRect { x: near, y: low, width: far - near, height: high - low }
        } else {
            PageRect { x: low, y: near, width: high - low, height: far - near }
        })
    }

    fn cost(&self, plan: &Plan, from: usize, to: usize, reads_back: bool) -> Cost {
        let runs = plan.segments(self.flow);
        let corridor = self.corridor(from, to, reads_back);
        let mut cuts = 0;
        let mut against = 0;
        let mut crossings = 0;
        let mut shared = 0;
        let mut length = 0;

        let count = runs.len();
        let (leaving, arriving) = ((from, plan.from.side), (to, plan.to.side));
        for (index, run) in runs.iter().enumerate() {
            let touches = Touches::of(index, count, leaving, arriving);
            length += run.length();
            for (at, box2) in self.boxes.iter().take(self.solid).enumerate() {
                if at != from && at != to && run.cuts_through(&box2.page) {
                    cuts += 1;
                }
            }
            if corridor.is_some_and(|rect| run.cuts_through(&rect)) {
                against += 1;
            }
            for done in &self.routed {
                // Two runs touching one node side meet only because `plan` works from the side's
                // center — see `Touches` — so neither meeting is ink, and that holds for a
                // crossing as much as for a shared channel: charging the crossing but not the
                // overlap sent a fan out of the far side of the node it left. That covers the
                // stubs of two edges between one pair of nodes, which leave and arrive on the
                // same two sides; exempting the whole pair instead let their corridor runs take
                // one channel and be drawn as one line.
                if touches.share_a_side(done.touches) {
                    continue;
                }
                match run.meets(&done.run) {
                    Meeting::Clear => {}
                    Meeting::Crossing => crossings += 1,
                    Meeting::Shared(distance) => shared += distance,
                }
            }
        }
        // A corner strictly inside one of this edge's own two boxes means the route left a side
        // and turned back over the shape it just left. Cutting through another box is charged
        // above; this is the same fault against its own, and it cannot be tested the same way
        // because a shape inset from its footprint — a parallelogram, a diamond — carries its
        // port inside that footprint quite legitimately. A corner never belongs there.
        let route = plan.corners(self.flow, plan.from.at, plan.to.at);
        for corner in route.iter().skip(1).take(route.len().saturating_sub(2)).copied() {
            for at in [from, to] {
                let page = self.boxes[at].page;
                if corner.0 > page.x
                    && corner.0 < page.right()
                    && corner.1 > page.y
                    && corner.1 < page.bottom()
                {
                    cuts += 1;
                }
            }
        }
        let advances = advances(self.boxes[to].rank, self.boxes[from].rank, reads_back);
        let inward = |side: Side| i32::from(side == Side::CrossStart);
        // Arriving weighs more than leaving, and by more than the worst a leaving side can cost,
        // so "into the top" outranks every choice at the other end.
        let unconventional = 3 * off_the_shape(plan.to.side, advances, true, reads_back)
            + off_the_shape(plan.from.side, advances, false, reads_back);
        Cost {
            cuts,
            against,
            shared,
            crossings,
            bends: runs.len() as i32 - 1,
            beside_straight: self.beside_straight(plan, from, to),
            unconventional,
            length,
            inward: inward(plan.from.side) + inward(plan.to.side),
            off_center: self.off_center(plan, from, to),
        }
    }

    /// How many of this route's two ends join a side that already carries a straight-through edge.
    /// How many of this route's two ends join a side whose middle a straight-through edge has
    /// already claimed.
    ///
    /// One rule with three ways of not applying, all of them the same thing: it charges only
    /// where the side really uses the centered lattice of section 4.3 and something has already
    /// taken its middle. A route that is straight itself is not pushed anywhere, because I5 holds
    /// it to the track its two nodes share. Two edges between one pair are spread about the
    /// center with neither of them on it, so the first does not push the second away. And a
    /// covering node's long sides carry a slot per track covered rather than that lattice, so
    /// nothing on one crowds anything else.
    fn beside_straight(&self, plan: &Plan, from: usize, to: usize) -> i32 {
        if plan.is_straight() {
            return 0;
        }
        let taken = |node: usize, side: Side| {
            if self.boxes[node].covers && side.runs_across_flow() {
                return 0;
            }
            i32::from(self.straight_sides.iter().any(|&(at, held, ends)| {
                at == node && held == side && ends != (from, to) && ends != (to, from)
            }))
        };
        taken(from, plan.from.side) + taken(to, plan.to.side)
    }

    /// Zero for a route that chose no channel: one that runs straight, or one whose corner the
    /// two sides already forced.
    fn off_center(&self, plan: &Plan, from: usize, to: usize) -> i32 {
        let Some(channel) = plan.channel else {
            return 0;
        };
        let out_horizontal = self.flow.side_normal(plan.from.side).0 != 0;
        let (first, last) =
            self.gutter_span(from, to, plan.from.side, plan.to.side, out_horizontal);
        (2 * channel.get() - first.get() - last.get()).abs()
    }
}

/// The sides of a footprint a port can sit on, which is all four of them.
const SIDES: &[Side] = &
    [Side::Leading, Side::Trailing, Side::CrossStart, Side::CrossEnd];

/// The sides an edge's two ends were told to use, where the author named them (section 5.3).
///
/// An end that names none is left to the router, so the default costs nothing to write and a
/// named side narrows the candidates rather than adding a rule beside them.
#[derive(Clone, Copy, Default)]
pub struct Sides {
    pub leaving: Option<Side>,
    pub arriving: Option<Side>,
}

/// Marks the runs of one route with what a later route weighs them by.
fn laid(runs: Vec<Segment>, leaving: (usize, Side), arriving: (usize, Side)) -> Vec<Laid> {
    let count = runs.len();
    runs.into_iter()
        .enumerate()
        .map(|(index, run)| Laid { touches: Touches::of(index, count, leaving, arriving), run })
        .collect()
}

/// The place a port sits on a footprint: on the drawn outline, offset along the side by `offset`.
///
/// Section 4.3 puts a port on the outline rather than on the cell, and [`Outline`] is the one
/// description of that outline there is, so the port a route ends at and the line a backend draws
/// cannot disagree.
pub fn port_on_outline(flow: Flow, box2: Box2, side: Side, offset: Units) -> (Units, Units) {
    let point = Outline::of(box2.shape, box2.page).port(flow.side_normal(side), offset);
    (point.x, point.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use quad_geom::Direction;

    /// A cell at a page position, on the rank that position puts it on under `flow down`.
    fn boxed(x: i32, y: i32) -> Box2 {
        Box2 {
            page: PageRect { x: Units(x), y: Units(y), width: Units(24), height: Units(8) },
            shape: Shape::Box,
            covers: false,
            rank: y / 12,
        }
    }

    fn down(boxes: &[Box2]) -> Router<'_> {
        Router::new(Flow(Direction::Down), Units(3), boxes, boxes.len())
    }

    /// The corners the plan gives, read at the side centers it was scored at.
    fn corners_of(plan: &Plan, flow: Flow) -> Vec<(Units, Units)> {
        plan.corners(flow, plan.from.at, plan.to.at)
    }

    const DOWN: Flow = Flow(Direction::Down);

    #[test]
    fn a_route_of_one_run_touches_both_of_its_sides() {
        // Reading the two ends as alternatives loses whichever the index did not name, and a
        // straight edge was then charged for the port every edge on that side starts at.
        let one = Touches::of(0, 1, (3, Side::Trailing), (7, Side::Leading));
        assert_eq!(one.leaving, Some((3, Side::Trailing)));
        assert_eq!(one.arriving, Some((7, Side::Leading)));

        let leaves_there = Touches::of(0, 2, (3, Side::Trailing), (9, Side::Leading));
        assert!(one.share_a_side(leaves_there));
        let arrives_there = Touches::of(1, 2, (5, Side::Trailing), (7, Side::Leading));
        assert!(one.share_a_side(arrives_there), "the arriving side counts too");

        let between_two_turns = Touches::of(1, 3, (3, Side::Trailing), (7, Side::Leading));
        assert_eq!(between_two_turns, Touches { leaving: None, arriving: None });
        assert!(!one.share_a_side(between_two_turns));
    }

    #[test]
    fn two_runs_on_different_sides_of_one_node_do_not_share_a_side() {
        let here = Touches::of(0, 2, (3, Side::Trailing), (7, Side::Leading));
        let there = Touches::of(0, 2, (3, Side::CrossEnd), (7, Side::Leading));
        assert!(!here.share_a_side(there), "one node, two sides, and the ink is real");
    }

    #[test]
    fn back_edges_on_one_side_nest_rather_than_stacking_on_one_line() {
        // The corridor holds a gutter's worth of channels. Offering only the innermost gave
        // every back edge out of one side the same answer, and three of them were drawn as one
        // line. The stubs are left out: those meet at the side centers a candidate is scored
        // from, and the lattice parts them afterwards.
        let boxes = [boxed(0, 36), boxed(0, 24), boxed(0, 12), boxed(0, 0)];
        let mut router = down(&boxes);
        let corridor_of = |plan: &Plan| {
            plan.segments(DOWN).into_iter().max_by_key(Segment::length).expect("a route has a run")
        };
        let corridors: Vec<Segment> = [(0usize, 3usize), (1, 3), (2, 3)]
            .into_iter()
            .map(|(from, to)| {
                corridor_of(&router.route(from, to, Sides::default(), false).expect("a route"))
            })
            .collect();
        for (index, first) in corridors.iter().enumerate() {
            for second in &corridors[index + 1..] {
                assert_eq!(
                    first.meets(second),
                    Meeting::Clear,
                    "two back edges took one channel: {first:?} and {second:?}"
                );
            }
        }
    }

    #[test]
    fn a_node_directly_below_is_reached_straight_down() {
        let boxes = [boxed(0, 0), boxed(0, 12)];
        let plan = down(&boxes).route(0, 1, Sides::default(), false).expect("a route");
        assert_eq!(plan.from.side, Side::Trailing);
        assert_eq!(plan.to.side, Side::Leading);
        assert_eq!(corners_of(&plan, DOWN).len(), 2, "straight, so no corner");
    }

    #[test]
    fn a_node_off_to_the_side_is_left_by_that_side() {
        // One bend beats two, so the route leaves sideways rather than dropping into the gutter
        // and doubling back under the node it just left.
        let boxes = [boxed(0, 0), boxed(27, 12)];
        let plan = down(&boxes).route(0, 1, Sides::default(), false).expect("a route");
        assert_eq!(plan.from.side, Side::CrossEnd);
        assert_eq!(plan.to.side, Side::Leading);
        assert_eq!(corners_of(&plan, DOWN).len(), 3, "one bend");
    }

    #[test]
    fn a_node_in_the_way_sends_the_route_the_long_way_round() {
        // Leaving sideways would run straight through the middle box, and a route that cuts
        // through a footprint loses to one that does not however many bends it saves.
        let boxes = [boxed(27, 0), boxed(0, 12), boxed(0, 0)];
        let plan = down(&boxes).route(0, 1, Sides::default(), false).expect("a route");
        assert_eq!(plan.from.side, Side::Trailing, "so it leaves the bottom instead");
        for run in plan.segments(DOWN) {
            assert!(!run.cuts_through(&boxes[2].page), "and nothing cuts the box in the way");
        }
    }

    #[test]
    fn a_second_edge_gives_way_to_the_first() {
        let boxes = [boxed(0, 0), boxed(27, 12), boxed(54, 12)];
        let mut router = down(&boxes);
        let first = router.route(0, 1, Sides::default(), false).expect("a route");
        let second = router.route(0, 2, Sides::default(), false).expect("a route");
        assert_ne!(
            corners_of(&first, DOWN),
            corners_of(&second, DOWN),
            "the second route avoids the first"
        );
    }

    #[test]
    fn a_back_edge_turns_clear_of_both_rather_than_in_the_gutter_between_them() {
        // Straight up the gutter is one segment and no bend, and it still loses: it runs beside
        // the path forward, in the corridor the path forward uses (section 8.1 step 3).
        let boxes = [boxed(0, 12), boxed(0, 0)];
        let plan = down(&boxes).route(0, 1, Sides::default(), false).expect("a route");
        assert!(!plan.from.side.runs_across_flow(), "out of a cross side");
        assert!(!plan.to.side.runs_across_flow(), "and back in by one");
        let corridor = PageRect { x: Units(0), y: Units(8), width: Units(24), height: Units(4) };
        for run in plan.segments(DOWN) {
            assert!(!run.cuts_through(&corridor), "{run:?} runs where the flow does");
        }
    }

    #[test]
    fn a_back_edge_takes_the_outward_side_where_either_would_do() {
        // The two cross sides are mirror images here, so nothing before the last term separates
        // them. Section 4.3 sends a self-loop out of the outward side, and a back edge follows it
        // so that the two read as one gesture.
        let boxes = [boxed(0, 12), boxed(0, 0)];
        let plan = down(&boxes).route(0, 1, Sides::default(), false).expect("a route");
        assert_eq!(plan.from.side, Side::CrossEnd);
        assert_eq!(plan.to.side, Side::CrossEnd);
    }

    #[test]
    fn a_route_that_turns_twice_turns_midway_between_the_two() {
        // Every channel in the gutter gives the same length and the same bends, so the last term
        // is the only one that separates them.
        let boxes = [boxed(0, 0), boxed(30, 12)];
        let wanted = Sides { leaving: Some(Side::CrossEnd), arriving: Some(Side::CrossStart) };
        let plan = down(&boxes).route(0, 1, wanted, false).expect("a route");
        let corners = corners_of(&plan, DOWN);
        assert_eq!(corners.len(), 4, "two turns");
        let middle = Units((boxes[0].page.right().get() + boxes[1].page.x.get()) / 2);
        assert_eq!(corners[1].0, middle);
        assert_eq!(corners[2].0, middle);
    }

    #[test]
    fn a_named_side_is_the_side_the_route_uses() {
        let boxes = [boxed(0, 0), boxed(0, 12)];
        let wanted = Sides { leaving: Some(Side::CrossStart), arriving: Some(Side::CrossStart) };
        let plan = down(&boxes).route(0, 1, wanted, false).expect("a route");
        assert_eq!(plan.from.side, Side::CrossStart);
        assert_eq!(plan.to.side, Side::CrossStart);
    }

    #[test]
    fn naming_one_side_leaves_the_other_to_the_router() {
        let boxes = [boxed(0, 0), boxed(0, 12)];
        let wanted = Sides { leaving: Some(Side::CrossEnd), arriving: None };
        let plan = down(&boxes).route(0, 1, wanted, false).expect("a route");
        assert_eq!(plan.from.side, Side::CrossEnd);
        // Having been sent out sideways it comes back in sideways. Arriving at the leading side
        // would mean turning back over the box it just left, which costs more than going round.
        assert_eq!(plan.to.side, Side::CrossEnd);
    }

    #[test]
    fn a_route_backwards_turns_outside_rather_than_between() {
        let boxes = [boxed(0, 12), boxed(0, 0)];
        let plan = down(&boxes).route(0, 1, Sides::default(), false).expect("a route");
        assert!(corners_of(&plan, DOWN).len() >= 2);
        for run in plan.segments(DOWN) {
            assert!(!run.cuts_through(&boxes[0].page));
            assert!(!run.cuts_through(&boxes[1].page));
        }
    }

    #[test]
    fn a_parallelogram_puts_its_port_where_its_outline_is() {
        // Its slanted sides stand inside the cell halfway along, so the port moves in to meet
        // them rather than the side going unused.
        let slanted = Box2 { shape: Shape::Io, ..boxed(0, 0) };
        let boxes = [slanted, boxed(27, 12)];
        let plan = down(&boxes).route(0, 1, Sides::default(), false).expect("a route");
        assert_eq!(plan.from.side, Side::CrossEnd, "it still leaves by the side facing the target");
        let inset = slanted.page.height.get() / 6;
        assert_eq!(
            plan.from.at.0,
            slanted.page.right() - Units(inset),
            "and the port sits on the outline, not out at the cell edge"
        );
    }

    #[test]
    fn every_shape_puts_an_off_center_port_on_its_own_outline() {
        // A port that drifts along a side has to follow the shape in, or it draws detached.
        let page = boxed(0, 0).page;
        for shape in [Shape::Box, Shape::Choice, Shape::End, Shape::Io, Shape::Mark, Shape::Note] {
            let box2 = Box2 { page, shape, covers: false, rank: 0 };
            let center = port_on_outline(DOWN, box2, Side::Trailing, Units::ZERO);
            let drifted = port_on_outline(DOWN, box2, Side::Trailing, Units(10));
            assert_eq!(center.1, page.bottom(), "{shape:?} meets its cell at the middle");
            assert!(drifted.1 <= center.1, "{shape:?} may only move inward");
            if matches!(shape, Shape::Choice) {
                assert!(drifted.1 < center.1, "a diamond falls away from its vertex");
            }
        }
    }

    #[test]
    fn a_diamond_falls_away_in_a_straight_line() {
        let box2 = Box2 { shape: Shape::Choice, ..boxed(0, 0) };
        let depth = |offset: i32| {
            (box2.page.bottom() - port_on_outline(DOWN, box2, Side::Trailing, Units(offset)).1)
                .get()
        };
        assert_eq!(depth(0), 0, "the vertex sits on the cell");
        assert_eq!(depth(3) * 2, depth(6), "twice along the side is twice the way in");
        assert_eq!(depth(12), box2.page.height.get() / 2, "and the corner is half a cell in");
    }

    #[test]
    fn a_box_puts_its_port_on_the_cell_edge() {
        let boxes = [boxed(0, 0), boxed(27, 12)];
        let plan = down(&boxes).route(0, 1, Sides::default(), false).expect("a route");
        assert_eq!(plan.from.at.0, boxes[0].page.right(), "a box meets its cell everywhere");
    }

    #[test]
    fn every_flow_direction_routes_the_same_shape() {
        for direction in [Direction::Down, Direction::Right, Direction::Up, Direction::Left] {
            let boxes = [boxed(0, 0), boxed(27, 12)];
            let plan = Router::new(Flow(direction), Units(3), &boxes, boxes.len())
                .route(0, 1, Sides::default(), false)
                .unwrap_or_else(|| panic!("{direction:?} found no route"));
            let corners = plan.corners(Flow(direction), plan.from.at, plan.to.at);
            assert!(corners.len() >= 2, "{direction:?}");
            for pair in corners.windows(2) {
                assert!(
                    pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1,
                    "{direction:?} produced a diagonal"
                );
            }
        }
    }

    #[test]
    fn routing_the_same_pair_twice_gives_the_same_route() {
        let boxes = [boxed(0, 0), boxed(27, 12)];
        assert_eq!(down(&boxes).route(0, 1, Sides::default(), false), down(&boxes).route(0, 1, Sides::default(), false));
    }

    #[test]
    fn a_node_cannot_route_to_itself_here() {
        let boxes = [boxed(0, 0)];
        assert!(down(&boxes).route(0, 0, Sides::default(), false).is_none());
    }
}
