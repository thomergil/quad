//! I5: straightness.

use crate::Invariant;
use quad_model::{Attached, Layout, Violation};

/// I5. An edge between two nodes on one track is a single straight segment; every other edge is
/// orthogonal, bending only at channel intersections. Only `~>` and a round self-loop are
/// released from this, and a round loop is held to the circle it says it is drawn on.
pub struct Straightness;

impl Invariant for Straightness {
    fn id(&self) -> &'static str {
        "I5"
    }

    fn check(&self, layout: &Layout) -> Result<(), Violation> {
        for (index, edge) in layout.edges.iter().enumerate() {
            if edge.free {
                continue;
            }
            if edge.points.len() < 2 {
                return Err(Violation::new(self.id(), format!("edge {index} has no route")));
            }
            // A round self-loop is an arc rather than a run of segments, so what holds it to the
            // grid is its circle: every corner is a quarter point, straight out from the center
            // along one axis by exactly the radius. Read off the finished geometry, so a circle
            // that does not pass through the corners drawn for it fails here.
            if let Some(turn) = edge.turn {
                for point in &edge.points {
                    let (dx, dy) =
                        ((point.x - turn.center.x).get().abs(), (point.y - turn.center.y).get().abs());
                    let quarter = (dx == turn.radius.get() && dy == 0)
                        || (dy == turn.radius.get() && dx == 0);
                    if !quarter {
                        return Err(Violation::new(
                            self.id(),
                            format!(
                                "edge {index} is drawn on a circle its corner {point:?} is not on"
                            ),
                        ));
                    }
                }
                continue;
            }
            for pair in edge.points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if a.x != b.x && a.y != b.y {
                    return Err(Violation::new(
                        self.id(),
                        format!("edge {index} runs diagonally from {a:?} to {b:?}"),
                    ));
                }
            }

            // The one-segment rule is about two nodes on one track. An edge naming a group ends
            // on the region, which stands on no track of its own, so the rule does not reach it.
            let (Attached::Node(from), Attached::Node(to)) = (edge.from.on, edge.to.on) else {
                continue;
            };
            let (source, target) = (layout.node(from), layout.node(to));
            // Two edges between one pair cannot both be a single segment, so I5 holds neither of
            // them to it: they take a slot each about the side's center (section 4.3) and turn in
            // a channel like any other edge.
            // Read through a group: an edge to a region and an edge to the box inside it are
            // two lines between the same two boxes, however differently they were written.
            let reaches = |port: &quad_model::Port| match port.on {
                Attached::Node(id) => vec![id],
                Attached::Group(id) => layout.region(id).members.clone(),
            };
            let mine = (reaches(&edge.from), reaches(&edge.to));
            let alone = layout
                .edges
                .iter()
                .filter(|other| {
                    let ends = (reaches(&other.from), reaches(&other.to));
                    ends == mine || (ends.0 == mine.1 && ends.1 == mine.0)
                })
                .count()
                == 1;
            let same_track = source.rect.track == target.rect.track
                && source.rect.track_span == target.rect.track_span;
            // The ports must also face each other along the flow. A shape that cannot carry a
            // port on its trailing side sends the edge out of a cross side, and no arrangement
            // of tracks makes an edge leaving sideways a single segment.
            let facing = edge.from.side.opposite() == edge.to.side
                && edge.from.side.runs_across_flow();
            if same_track && facing && alone && from != to && edge.points.len() != 2
            {
                return Err(Violation::new(
                    self.id(),
                    format!(
                        "edge {index} joins two nodes on one track in {} segments rather than one",
                        edge.points.len() - 1
                    ),
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::tidy;
    use quad_geom::{PagePoint, Units};

    #[test]
    fn a_straight_edge_between_two_nodes_on_one_track_passes() {
        assert!(Straightness.check(&tidy()).is_ok());
    }

    #[test]
    fn a_diagonal_is_caught() {
        let mut layout = tidy();
        layout.edges[0].points[1].x += Units(4);
        assert_eq!(Straightness.check(&layout).expect_err("caught").invariant, "I5");
    }

    #[test]
    fn a_corner_that_is_not_on_the_circle_it_claims_is_caught() {
        let mut layout = tidy();
        // The circle is centered on the route's own first corner, so that corner stands at no
        // distance from the center and is a quarter point of nothing.
        layout.edges[0].turn = Some(quad_model::Turn {
            center: layout.edges[0].points[0],
            radius: Units(2),
            clockwise: false,
        });
        assert_eq!(Straightness.check(&layout).expect_err("caught").invariant, "I5");
    }

    #[test]
    fn a_detour_between_two_nodes_on_one_track_is_caught() {
        let mut layout = tidy();
        let start = layout.edges[0].points[0];
        let end = layout.edges[0].points[1];
        let corner = PagePoint { x: start.x + Units(8), y: start.y };
        layout.edges[0].points =
            vec![start, corner, PagePoint { x: corner.x, y: end.y }, end];
        assert!(Straightness.check(&layout).is_err(), "an orthogonal detour is still a detour");
    }

    #[test]
    fn a_free_edge_is_released_from_the_rule() {
        let mut layout = tidy();
        layout.edges[0].points[1].x += Units(4);
        layout.edges[0].free = true;
        assert!(Straightness.check(&layout).is_ok());
    }
}
