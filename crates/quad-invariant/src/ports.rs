//! I6: the port lattice.

use crate::Invariant;
use indexmap::IndexMap;
use quad_geom::{Side, Units};
use quad_model::{Attached, Layout, NodeId, Placement, Port, Violation};

/// I6. Ports on one side sit on one evenly spaced, centered lattice at whole-unit offsets.
///
/// Slots are recomputed from the side's length and the number of endpoints on it, rather than
/// trusted from the port that claims them, so a hand-placed port is caught.
pub struct Ports;

impl Invariant for Ports {
    fn id(&self) -> &'static str {
        "I6"
    }

    fn check(&self, layout: &Layout) -> Result<(), Violation> {
        let mut by_side: IndexMap<(Attached, Side), Vec<Port>> = IndexMap::new();
        for edge in &layout.edges {
            for port in [edge.from, edge.to] {
                // A port the curve placed stands where the circle meets the side, which I5 holds
                // it to. It is on no lattice, so it neither claims a slot nor makes one for
                // anything else.
                if port.placed == Placement::OnACurve {
                    if !on_the_side(layout, &port) {
                        return Err(Violation::new(
                            self.id(),
                            format!("a port on {:?} sits off the side it names", port.on),
                        ));
                    }
                    continue;
                }
                by_side.entry((port.on, port.side)).or_default().push(port);
            }
        }

        for ((attached, side), ports) in by_side {
            // A region's rule carries a lattice of its own: an edge naming a group ends on the
            // region rather than on a member, and the slots on that side are spaced like any
            // other side's. `covers` widens a node, so the exception below is a node's alone.
            let page: quad_geom::PageRect = match attached {
                Attached::Node(id) => layout.node(id).page,
                Attached::Group(id) => layout.region(id).page,
            };
            if let Attached::Node(node_id) = attached {
                let node = layout.node(node_id);
                if node.covers.is_some() && side.runs_across_flow() {
                // Section 4.3: a covering node's long sides carry slots on the centers of the
                // tracks it covers, which are equidistant because tracks are evenly pitched.
                // `covers` widens a node across the flow, so those long sides are exactly the
                // ones running across it.
                    check_equidistant(self.id(), &ports, layout, side, node_id)?;
                    continue;
                }
            }

            let count = ports.first().map_or(0, |p| p.shares());
            if ports.iter().any(|p| p.shares() != count) {
                return Err(Violation::new(
                    self.id(),
                    format!("ports on one side of {attached:?} disagree about how many share it"),
                ));
            }

            let span = layout.flow.side_length(page, side);
            let expected = quad_geom::slot_offsets(span, count);
            let center = layout.flow.side_center(page, side);
            for port in &ports {
                let Some(&offset) = expected.get(port.index()) else {
                    return Err(Violation::new(
                        self.id(),
                        format!(
                            "a port claims slot {} of {count} on {attached:?}",
                            port.index()
                        ),
                    ));
                };
                let along = if layout.flow.slots_run_along_x(side) { port.at.x } else { port.at.y };
                if along != center + offset {
                    return Err(Violation::new(
                        self.id(),
                        format!(
                            "a port on {attached:?} sits at {along:?}, where its slot puts it \
                             at {:?}",
                            center + offset
                        ),
                    ));
                }
            }
        }
        Ok(())
    }
}

/// True where a port stands on the side of its own node that it names.
fn on_the_side(layout: &Layout, port: &Port) -> bool {
    let page = layout.under(port);
    match layout.flow.side_normal(port.side) {
        (0, -1) => port.at.y == page.y && port.at.x >= page.x && port.at.x <= page.right(),
        (0, _) => port.at.y == page.bottom() && port.at.x >= page.x && port.at.x <= page.right(),
        (-1, _) => port.at.x == page.x && port.at.y >= page.y && port.at.y <= page.bottom(),
        _ => port.at.x == page.right() && port.at.y >= page.y && port.at.y <= page.bottom(),
    }
}

fn check_equidistant(
    id: &'static str,
    ports: &[Port],
    layout: &Layout,
    side: Side,
    node: NodeId,
) -> Result<(), Violation> {
    // Which axis a side's slots spread along is a fact about the flow as well as the side, so it
    // is asked rather than inferred: under `flow right` a trailing side spreads along y.
    let mut along: Vec<Units> = ports
        .iter()
        .map(|p| if layout.flow.slots_run_along_x(side) { p.at.x } else { p.at.y })
        .collect();
    along.sort_unstable();
    along.dedup();
    let gaps: Vec<i32> = along.windows(2).map(|w| (w[1] - w[0]).get()).collect();
    if gaps.windows(2).any(|w| w[0] != w[1]) {
        return Err(Violation::new(
            id,
            format!("the slots on the long side of covering node {node:?} are not equidistant"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{tidy, Builder};
    use quad_geom::{PagePoint, Side};
    use quad_model::{Port, RoutedEdge};

    #[test]
    fn a_single_centerd_port_passes() {
        assert!(Ports.check(&tidy()).is_ok());
    }

    #[test]
    fn a_port_off_its_slot_is_caught() {
        let mut layout = tidy();
        layout.edges[0].from.at.x += Units(1);
        layout.edges[0].points[0].x += Units(1);
        assert_eq!(Ports.check(&layout).expect_err("caught").invariant, "I6");
    }

    #[test]
    fn a_fan_of_two_sits_on_the_lattice_and_an_uneven_one_does_not() {
        let mut layout = Builder::new(2, 2).node(0, 0, 0, 1).node(0, 1, 0, 1).node(0, 1, 1, 1).build();
        let source = layout.nodes[0].page;
        let offsets = quad_geom::slot_offsets(source.width, 2);
        for (slot, target) in [1usize, 2].into_iter().enumerate() {
            let at = PagePoint { x: source.center_x() + offsets[slot], y: source.bottom() };
            let target_page = layout.nodes[target].page;
            let end = PagePoint { x: target_page.center_x(), y: target_page.y };
            layout.edges.push(RoutedEdge {
                points: vec![at, PagePoint { x: at.x, y: end.y }, end],
                turn: None,
                from: Port {
                    on: Attached::Node(NodeId(0)),
                    side: Side::Trailing,
                    placed: Placement::Slot { at: slot, of: 2 },
                    at,
                },
                to: Port {
                    on: Attached::Node(NodeId(target as u32)),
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
        }
        assert!(Ports.check(&layout).is_ok(), "an even fan is what the lattice produces");

        layout.edges[0].from.at.x -= Units(2);
        assert!(Ports.check(&layout).is_err(), "an uneven fan must be caught");
    }
}
