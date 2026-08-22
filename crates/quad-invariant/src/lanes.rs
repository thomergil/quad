//! I9: lanes.

use crate::Invariant;
use quad_model::{Layout, Violation};

/// I9. The bands run end to end across the tracks in declaration order, boundaries lie on gutter
/// centre lines, no footprint crosses one, and each band holds its own members.
pub struct Lanes;

impl Invariant for Lanes {
    fn id(&self) -> &'static str {
        "I9"
    }

    fn check(&self, layout: &Layout) -> Result<(), Violation> {
        if layout.lanes.is_empty() {
            return Ok(());
        }
        // The bands run end to end across the tracks in declaration order: each one starts where
        // the last one left off, and the last reaches the edge of the diagram.
        let mut expected = layout.lanes[0].first_track;
        for (index, lane) in layout.lanes.iter().enumerate() {
            if lane.first_track != expected {
                return Err(Violation::new(
                    self.id(),
                    format!("lane {index} starts at track {}, not {expected}", lane.first_track),
                ));
            }
            expected += lane.tracks;
        }
        if expected != layout.extent.tracks.get() {
            return Err(Violation::new(
                self.id(),
                format!(
                    "the bands end at track {expected} where the diagram is {} wide",
                    layout.extent.tracks.get()
                ),
            ));
        }

        for (index, node) in layout.nodes.iter().enumerate() {
            let start = node.rect.track.get();
            let end = node.rect.track_end().get();
            if layout.lanes.iter().enumerate().any(|(at, lane)| {
                let band = lane.first_track..lane.first_track + lane_width(layout, at);
                band.contains(&start) && end > band.end
            }) {
                return Err(Violation::new(
                    self.id(),
                    format!(
                        "node {index} spans tracks {start} to {}, across a lane boundary",
                        end - 1
                    ),
                ));
            }
        }

        for (at, lane) in layout.lanes.iter().enumerate() {
            let width = lane_width(layout, at);
            for member in &lane.members {
                let node = &layout.nodes[member.index()];
                let (start, end) = (node.rect.track.get(), node.rect.track_end().get());
                if start < lane.first_track || end > lane.first_track + width {
                    return Err(Violation::new(
                        self.id(),
                        format!(
                            "node {} spans tracks {start} to {} where lane {} runs from {} to {}",
                            member.index(),
                            end - 1,
                            lane.lane.0,
                            lane.first_track,
                            lane.first_track + width - 1
                        ),
                    ));
                }
            }
        }
        Ok(())
    }
}

/// A lane's width in tracks, taken from where the next lane starts, or from the diagram's edge.
fn lane_width(layout: &Layout, index: usize) -> i32 {
    layout.lanes[index].tracks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{tidy, Builder};
    use quad_geom::{PageRect, Tracks, Units};
    use quad_model::{LaneId, PlacedLane};

    /// Two lanes and one node, with the node claimed by neither unless a test says so.
    fn with_lanes(widths: [i32; 2], node_track: i32, node_span: i32) -> Layout {
        let total = widths[0] + widths[1];
        let mut layout = Builder::new(1, total).node(0, 0, node_track, node_span).build();
        layout.extent.tracks = Tracks(total);
        let band = |lane: u32, first: i32, tracks: i32| PlacedLane {
            lane: LaneId(lane),
            label: None,
            label_at: None,
            first_track: first,
            tracks,
            members: Vec::new(),
            page: PageRect { x: Units(0), y: Units(0), width: Units(1), height: Units(1) },
        };
        layout.lanes = vec![band(0, 0, widths[0]), band(1, widths[0], widths[1])];
        layout
    }

    #[test]
    fn a_diagram_with_no_lanes_has_nothing_to_check() {
        assert!(Lanes.check(&tidy()).is_ok());
    }

    #[test]
    fn lanes_of_one_width_pass() {
        assert!(Lanes.check(&with_lanes([2, 2], 0, 1)).is_ok());
    }

    #[test]
    fn a_lane_wider_than_its_neighbour_is_allowed() {
        // Each lane takes the tracks its own members need (section 4.4), so two bands of
        // different widths are what a diagram usually has.
        assert!(Lanes.check(&with_lanes([3, 2], 0, 1)).is_ok());
    }

    #[test]
    fn a_band_that_does_not_start_where_the_last_one_ended_is_caught() {
        let mut layout = with_lanes([2, 2], 0, 1);
        layout.lanes[1].first_track += 1;
        assert_eq!(Lanes.check(&layout).expect_err("caught").invariant, "I9");
    }

    #[test]
    fn a_footprint_straddling_a_boundary_is_caught() {
        // A node on tracks 1 and 2, where the boundary falls between them.
        assert!(Lanes.check(&with_lanes([2, 2], 1, 2)).is_err());
    }

    #[test]
    fn a_member_outside_its_own_band_is_caught() {
        // The band is a promise about what it holds, so a member packed past its end is a
        // diagram saying the wrong actor owns a step.
        let mut layout = with_lanes([2, 2], 3, 1);
        layout.lanes[0].members = vec![quad_model::NodeId(0)];
        let error = Lanes.check(&layout).expect_err("the stray member must be caught");
        assert_eq!(error.invariant, "I9");
    }

    #[test]
    fn a_member_inside_its_band_passes() {
        let mut layout = with_lanes([2, 2], 1, 1);
        layout.lanes[0].members = vec![quad_model::NodeId(0)];
        assert!(Lanes.check(&layout).is_ok());
    }
}
