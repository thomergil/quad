//! The port lattice of section 4.3.
//!
//! The router chooses which side each edge uses; this decides where on that side it sits. The
//! two are kept apart because a slot moves a port *along* its own side, which changes no
//! crossing the router weighed: the route still leaves by the same side, in the same direction.

use crate::route::plan::{port_on_outline, Box2};
use indexmap::IndexMap;
use quad_geom::{slot_offsets, Flow, PageRect, Side, Units};

/// The end of an edge an endpoint stands for. The two are ordered differently on a side, because an
/// edge leaving runs *after* its port and an edge arriving runs *before* it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum WhichEnd {
    Leaving,
    Arriving,
}

/// One endpoint, once its slot is known.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slot {
    pub side: Side,
    pub index: usize,
    /// The number sharing the side, the `n` of section 4.3's spacing.
    pub of: usize,
    pub at: (Units, Units),
}

/// Assigns every endpoint on every side its slot, given the routes already chosen.
///
/// Returns the slot for each `(edge, end)`, keyed the way the caller asks for them.
pub struct Lattice {
    slots: IndexMap<(usize, WhichEnd), Slot>,
}

impl Lattice {
    pub fn of(&self, edge: usize, end: WhichEnd) -> Option<Slot> {
        self.slots.get(&(edge, end)).copied()
    }
}

/// One endpoint waiting for a slot.
///
/// Every end of every edge arrives here, a self-loop's two included: section 4.3 counts a loop
/// on each side it touches like any other edge, so a side that carries one and an ordinary edge
/// has to lay both out on the one lattice.
#[derive(Clone, Copy)]
pub struct Endpoint {
    pub edge: usize,
    pub end: WhichEnd,
    pub node: usize,
    pub side: Side,
    /// The distance along the side the route has moved by the time it is clear of the node. This
    /// orders a fan on a side that runs across the flow, where the slots and the routes spread
    /// on the same axis.
    pub along: Units,
    /// The distance from the side the route runs before it turns. This orders the endpoints on a
    /// cross side, where the slots spread on one axis and the routes on the other, so position
    /// says nothing and only reach keeps them from crossing.
    pub reach: Units,
    /// True where this edge joins two footprints facing each other, so I5 holds it straight and
    /// section 4.3 gives it the center slot.
    pub straight: bool,
}

/// Works out where every port sits.
///
/// `covers_span` is the track span of a node whose extent a `covers` statement set, and `None`
/// for every other node: those nodes carry their slots on the ranks they cover instead.
pub fn assign(
    flow: Flow,
    boxes: &[Box2],
    covers_span: &[Option<i32>],
    across_pitch: Units,
    endpoints: &[Endpoint],
) -> Lattice {
    let mut by_side: IndexMap<(usize, Side), Vec<Endpoint>> = IndexMap::new();
    for endpoint in endpoints {
        by_side.entry((endpoint.node, endpoint.side)).or_default().push(*endpoint);
    }

    let mut slots = IndexMap::new();
    for ((node, side), mut here) in by_side {
        order(&mut here, flow, side, boxes[node].page);
        let (of, base) = layout(&here);
        for (index, endpoint) in here.iter().enumerate() {
            let offset = match covers_span[node] {
                // `covers` widens a node across the flow, so its long side is the one that runs
                // across the flow — `Leading` or `Trailing`. Those are the sides whose slots go
                // on track centers. Reading this the other way round put the port off the shape
                // and sent the route back through the node it had just left.
                Some(span) if side.runs_across_flow() => {
                    track_center(across_pitch, span, index, here.len())
                }
                _ => {
                    let length = flow.side_length(boxes[node].page, side);
                    slot_offsets(length, of).get(base + index).copied().unwrap_or(Units::ZERO)
                }
            };
            slots.insert(
                (endpoint.edge, endpoint.end),
                Slot {
                    side,
                    index: base + index,
                    of,
                    at: port_on_outline(flow, boxes[node], side, offset),
                },
            );
        }
    }
    Lattice { slots }
}

/// Puts the endpoints on one side in the order their routes run.
///
/// That order depends on the side. A side running across the flow spreads its slots on the same
/// axis the routes fan out along, so the fan reads in the order its far ends sit, which is what
/// `along` carries. A cross side spreads its slots on one axis while its routes run on the
/// other, so position says nothing: what keeps two of them from crossing is reach, and the one
/// running furthest before it turns belongs nearest the front. A route that turns further out
/// has to cross every route that turns short of it to reach any slot but the outermost.
///
/// Reach reverses between the two ends of an edge: one leaving runs away from its port *after*
/// it, so the longest run wants the front; one arriving has already run *before* it, so the
/// longest run wants the back.
///
/// Two routes that turn the same distance out take one channel, and the reversal puts them on
/// either side of the whole fan rather than beside each other, which is the one place it is
/// wrong: what orders two routes sharing a channel is where each runs along it. So a second pass
/// puts such a pair in the order their far ends sit. Reading the whole side by `along` instead
/// put a route that turns further out on an inner slot, where its run home crossed the route it
/// should have nested outside.
fn order(here: &mut [Endpoint], flow: Flow, side: Side, page: PageRect) {
    let center = flow.side_center(page, side);
    here.sort_by_key(|endpoint| {
        let along = (endpoint.along - center).get();
        if side.runs_across_flow() {
            return (0, along, 0, endpoint.edge);
        }
        // Which side of the node the route comes from, along the side's own axis. Routes that
        // approach from one side occupy the strip between their port and their far end, so the
        // one turning furthest out has to take the port furthest from where they all came: any
        // nearer port would put its run home across every rail it turned outside of.
        let approach = along.signum();
        if approach == 0 {
            // Level with the side, so there is no direction to read. Which end of the edge this
            // is says which way its run goes instead: one leaving runs away after its port, so
            // the longest wants the front; one arriving has already run, so the longest wants
            // the back.
            let reach = match endpoint.end {
                WhichEnd::Leaving => -endpoint.reach.get(),
                WhichEnd::Arriving => endpoint.reach.get(),
            };
            return (0, reach, along, endpoint.edge);
        }
        (approach, -approach * endpoint.reach.get(), along, endpoint.edge)
    });
    if side.runs_across_flow() {
        return;
    }
    // The reversal separated the two ends of the side, so a pair sharing a channel lands
    // adjacent only after the sort: one swap each is the whole correction, and it cannot disturb
    // any pair the reversal ordered rightly, which all differ in reach.
    for at in 1..here.len() {
        let (earlier, later) = (here[at - 1], here[at]);
        let shares_a_channel = earlier.reach == later.reach && earlier.end != later.end;
        if shares_a_channel && later.along < earlier.along {
            here.swap(at - 1, at);
        }
    }
}

/// The number of slots the side is laid out for, and which one the first endpoint takes.
///
/// One straight edge on a side has to sit on the center slot, and the rest have to stay in the
/// order above. Both hold at once by laying the side out as though it reached as far the other
/// way as it does this way: the far slots go unused and the gaps between the ones in use stay
/// equal.
///
/// Two straight edges cannot both have the center, so neither takes it and the side is laid out
/// evenly, which is what I6 asks for. They stay straight all the same: the side at the far end
/// holds the same endpoints in the same order and hands them the same offsets, so each edge finds
/// its own port and its partner's on one line. Reserving the center for whichever came first
/// instead put one parallel edge dead center and the other beside it, which is the arrangement
/// this reads as a mistake.
fn layout(here: &[Endpoint]) -> (usize, usize) {
    let straight: Vec<usize> = here
        .iter()
        .enumerate()
        .filter(|(_, endpoint)| endpoint.straight)
        .map(|(at, _)| at)
        .collect();
    match straight.as_slice() {
        &[at] => {
            let reach = at.max(here.len() - 1 - at);
            (2 * reach + 1, reach - at)
        }
        _ => (here.len(), 0),
    }
}

/// Slots on the long side of a covering node sit on the centers of the tracks it covers, which
/// are equidistant because tracks are evenly pitched (section 4.3).
fn track_center(across_pitch: Units, span: i32, index: usize, count: usize) -> Units {
    let steps = (count as i32).min(span).max(1);
    let position = (index as i32).min(steps - 1);
    Units(across_pitch.get() * position) - Units(across_pitch.get() * (span - 1) / 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use quad_geom::Direction;

    fn page(x: i32, y: i32) -> PageRect {
        PageRect { x: Units(x), y: Units(y), width: Units(24), height: Units(8) }
    }

    fn boxed(page: PageRect) -> Box2 {
        Box2 { page, shape: quad_model::Shape::Box, covers: false, rank: 0 }
    }

    fn endpoint(edge: usize, side: Side, along: i32, reach: i32) -> Endpoint {
        Endpoint {
            edge,
            end: WhichEnd::Leaving,
            node: 0,
            side,
            along: Units(along),
            reach: Units(reach),
            straight: false,
        }
    }

    fn placed(pages: &[PageRect], endpoints: &[Endpoint]) -> Lattice {
        let boxes: Vec<Box2> = pages.iter().copied().map(boxed).collect();
        let covers: Vec<Option<i32>> = pages.iter().map(|_| None).collect();
        assign(Flow(Direction::Down), &boxes, &covers, Units(27), endpoints)
    }

    #[test]
    fn two_routes_turning_the_same_distance_out_read_by_their_far_ends() {
        // Equal reach, so the two share a channel; only the order of their far ends keeps one
        // from running back over the other along it. Ordering by reach alone left that to which
        // end of an edge each port was.
        let lattice = placed(
            &[page(0, 0)],
            &[endpoint(0, Side::CrossEnd, 40, 16), endpoint(1, Side::CrossEnd, 4, 16)],
        );
        let further = lattice.of(0, WhichEnd::Leaving).expect("a slot");
        let nearer = lattice.of(1, WhichEnd::Leaving).expect("a slot");
        assert!(nearer.index < further.index, "the nearer far end takes the nearer slot");
    }

    #[test]
    fn two_edges_on_one_side_take_different_slots() {
        let lattice = placed(
            &[page(0, 0)],
            &[
                endpoint(0, Side::Trailing, 4, 2),
                endpoint(1, Side::Trailing, 40, 2),
            ],
        );
        let first = lattice.of(0, WhichEnd::Leaving).expect("a slot");
        let second = lattice.of(1, WhichEnd::Leaving).expect("a slot");
        assert_ne!(first.index, second.index);
        assert_eq!(first.of, second.of, "both read the same lattice");
        assert_ne!(first.at, second.at);
    }

    #[test]
    fn a_fan_on_an_along_flow_side_reads_in_the_order_its_ends_sit() {
        // The slots and the routes spread on the same axis here, so the one heading further
        // along the side leaves further along it.
        let lattice = placed(
            &[page(0, 0)],
            &[
                endpoint(0, Side::Trailing, 40, 2),
                endpoint(1, Side::Trailing, 4, 2),
            ],
        );
        let further = lattice.of(0, WhichEnd::Leaving).expect("a slot");
        let nearer = lattice.of(1, WhichEnd::Leaving).expect("a slot");
        assert!(nearer.index < further.index);
    }

    #[test]
    fn on_a_cross_side_the_longest_run_leaves_nearest_the_front() {
        // Here the slots spread on one axis and the routes on the other, so position says
        // nothing: without this the nearer edge's turn would drop through the further one's run.
        let lattice = placed(
            &[page(0, 0)],
            &[
                endpoint(0, Side::CrossEnd, 4, 16),
                endpoint(1, Side::CrossEnd, 4, 66),
            ],
        );
        let near = lattice.of(0, WhichEnd::Leaving).expect("a slot");
        let far = lattice.of(1, WhichEnd::Leaving).expect("a slot");
        assert!(far.index < near.index);
    }

    #[test]
    fn an_arriving_edge_nests_the_other_way() {
        // It has already run before it reaches its port, so the one coming furthest belongs at
        // the back rather than the front.
        let arriving = |edge: usize, reach: i32| Endpoint {
            end: WhichEnd::Arriving,
            ..endpoint(edge, Side::CrossEnd, 4, reach)
        };
        let lattice = placed(&[page(0, 0)], &[arriving(0, 16), arriving(1, 66)]);
        let near = lattice.of(0, WhichEnd::Arriving).expect("a slot");
        let far = lattice.of(1, WhichEnd::Arriving).expect("a slot");
        assert!(near.index < far.index);
    }

    #[test]
    fn a_straight_edge_takes_the_center_of_its_side() {
        let straight = Endpoint { straight: true, ..endpoint(0, Side::Trailing, 12, 4) };
        let lattice = placed(&[page(0, 0)], &[straight, endpoint(1, Side::Trailing, 60, 4)]);
        let slot = lattice.of(0, WhichEnd::Leaving).expect("a slot");
        assert_eq!(slot.index, slot.of / 2, "the center slot");
        assert_eq!(slot.at.0, page(0, 0).center_x(), "so the edge can be straight");
    }

    #[test]
    fn two_straight_edges_share_a_side_evenly_rather_than_one_taking_the_center() {
        // Parallel edges between two facing sides are both straight, so neither can have the
        // center. Giving it to whichever came first put one dead center and the other beside it.
        let straight = |edge: usize| Endpoint { straight: true, ..endpoint(edge, Side::Trailing, 12, 4) };
        let lattice = placed(&[page(0, 0)], &[straight(0), straight(1)]);
        let first = lattice.of(0, WhichEnd::Leaving).expect("a slot");
        let second = lattice.of(1, WhichEnd::Leaving).expect("a slot");
        assert_eq!((first.of, second.of), (2, 2), "no slot is held back");
        let center = page(0, 0).center_x();
        assert_eq!(center - first.at.0, second.at.0 - center, "and the pair is symmetric");
    }

    #[test]
    fn one_edge_on_a_side_sits_at_its_center() {
        let lattice = placed(&[page(0, 0)], &[endpoint(0, Side::Trailing, 12, 4)]);
        let slot = lattice.of(0, WhichEnd::Leaving).expect("a slot");
        assert_eq!((slot.index, slot.of), (0, 1));
        assert_eq!(slot.at.0, page(0, 0).center_x());
    }

    #[test]
    fn an_endpoint_nobody_asked_about_has_no_slot() {
        let lattice = placed(&[page(0, 0)], &[endpoint(0, Side::Trailing, 12, 4)]);
        assert!(lattice.of(0, WhichEnd::Arriving).is_none());
    }

    /// `covers` widens a node across the flow, so under `flow down` it is wide and the side its
    /// successors leave by is the long one. That side is `Trailing`, and `Trailing` is a side
    /// that runs across the flow — which is what decides whether the slots sit on track centers.
    #[test]
    fn a_covering_node_carries_its_slots_on_the_tracks_it_covers() {
        let wide = PageRect { x: Units(0), y: Units(0), width: Units(78), height: Units(24) };
        let lattice = assign(
            Flow(Direction::Down),
            &[boxed(wide)],
            &[Some(3)],
            Units(27),
            &[
                endpoint(0, Side::Trailing, 12, 36),
                endpoint(1, Side::Trailing, 39, 36),
            ],
        );
        let first = lattice.of(0, WhichEnd::Leaving).expect("a slot");
        let second = lattice.of(1, WhichEnd::Leaving).expect("a slot");
        assert_eq!((second.at.0 - first.at.0).get().abs(), 27, "one track pitch apart");
    }

    /// Every port a covering node carries is on its own outline. A slot worked out from the
    /// tracks it covers and then applied to the wrong side put the port off the shape entirely,
    /// and the route from it ran back through the box it had just left.
    #[test]
    fn every_slot_on_a_covering_node_sits_on_that_node() {
        let wide = PageRect { x: Units(0), y: Units(0), width: Units(78), height: Units(24) };
        let lattice = assign(
            Flow(Direction::Down),
            &[boxed(wide)],
            &[Some(3)],
            Units(27),
            &[
                endpoint(0, Side::Trailing, 12, 36),
                endpoint(1, Side::Trailing, 39, 36),
                endpoint(2, Side::Trailing, 66, 36),
            ],
        );
        for edge in 0..3 {
            let (x, y) = lattice.of(edge, WhichEnd::Leaving).expect("a slot").at;
            assert!(
                (wide.x..=wide.right()).contains(&x) && (wide.y..=wide.bottom()).contains(&y),
                "edge {edge} leaves from {x:?},{y:?}, which is not on the node"
            );
        }
    }
}
