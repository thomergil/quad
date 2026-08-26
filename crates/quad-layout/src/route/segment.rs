//! The way one axis-parallel segment meets another, and a footprint.
//!
//! Every route is a run of these, so the questions the router asks about a candidate — does it
//! cut through a node, does it cross something already routed, does it share a channel — are all
//! answered here rather than in the scoring, which only counts what these return.

use quad_geom::{PageRect, Units};

/// A run between two points, always axis-parallel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Segment {
    pub from: (Units, Units),
    pub to: (Units, Units),
}

impl Segment {
    pub fn new(from: (Units, Units), to: (Units, Units)) -> Self {
        debug_assert!(from.0 == to.0 || from.1 == to.1, "a route runs on one axis at a time");
        Self { from, to }
    }

    pub fn is_horizontal(&self) -> bool {
        self.from.1 == self.to.1
    }

    pub fn length(&self) -> i32 {
        (self.to.0 - self.from.0).get().abs() + (self.to.1 - self.from.1).get().abs()
    }

    fn x_range(&self) -> (Units, Units) {
        ordered(self.from.0, self.to.0)
    }

    fn y_range(&self) -> (Units, Units) {
        ordered(self.from.1, self.to.1)
    }

    /// True where this segment passes through a footprint rather than along its edge.
    ///
    /// Touching an edge is how every route starts and ends, so only the interior counts.
    pub fn cuts_through(&self, rect: &PageRect) -> bool {
        let (left, right) = (rect.x, rect.right());
        let (top, bottom) = (rect.y, rect.bottom());
        let (x0, x1) = self.x_range();
        let (y0, y1) = self.y_range();
        x0 < right && left < x1 && y0 < bottom && top < y1
    }

    /// The way this run meets another, which is the one question the router and `quadc lint`
    /// both ask about a pair of runs.
    ///
    /// Two runs on different axes can only meet at a point; two on the same axis can only run
    /// along one another. So the three answers are exhaustive, and asking with two independent
    /// predicates instead let each of them be wrong in its own way.
    pub fn meets(&self, other: &Segment) -> Meeting {
        if self.is_horizontal() == other.is_horizontal() {
            return match self.shared_length(other) {
                0 => Meeting::Clear,
                shared => Meeting::Shared(shared),
            };
        }
        let (flat, upright) = if self.is_horizontal() { (self, other) } else { (other, self) };
        let (x0, x1) = flat.x_range();
        let (y0, y1) = upright.y_range();
        let (x, y) = (upright.from.0, flat.from.1);
        // Crossing is the point interior to both. A route that merely ends where another passes
        // has turned against it rather than through it, and the two are not the same thing: at
        // the side centers `plan` weighs a candidate from, every route out of one side ends where
        // its neighbours pass, and the lattice moves all of them apart afterwards. So a turn
        // against a run is not counted, here or in what `quadc lint` calls a crossing.
        if strictly_between(x, x0, x1) && strictly_between(y, y0, y1) {
            Meeting::Crossing
        } else {
            Meeting::Clear
        }
    }

    /// The distance the two segments run along one another on the same line.
    fn shared_length(&self, other: &Segment) -> i32 {
        if self.is_horizontal() {
            if self.from.1 != other.from.1 {
                return 0;
            }
            overlap(self.x_range(), other.x_range())
        } else {
            if self.from.0 != other.from.0 {
                return 0;
            }
            overlap(self.y_range(), other.y_range())
        }
    }
}

/// The ways one run of a route can meet another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Meeting {
    Clear,
    /// They cross at a point.
    Crossing,
    /// They lie on one line for this distance, so the drawing shows one run where there are two.
    Shared(i32),
}

/// The corners of a route, as the segments between them.
pub fn segments(points: &[(Units, Units)]) -> Vec<Segment> {
    points
        .windows(2)
        .filter(|pair| pair[0] != pair[1])
        .map(|pair| Segment::new(pair[0], pair[1]))
        .collect()
}

fn ordered(a: Units, b: Units) -> (Units, Units) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

fn strictly_between(value: Units, low: Units, high: Units) -> bool {
    value > low && value < high
}

fn overlap((a0, a1): (Units, Units), (b0, b1): (Units, Units)) -> i32 {
    (a1.min(b1).get() - a0.max(b0).get()).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn horizontal(y: i32, x0: i32, x1: i32) -> Segment {
        Segment::new((Units(x0), Units(y)), (Units(x1), Units(y)))
    }

    fn vertical(x: i32, y0: i32, y1: i32) -> Segment {
        Segment::new((Units(x), Units(y0)), (Units(x), Units(y1)))
    }

    fn rect(x: i32, y: i32, w: i32, h: i32) -> PageRect {
        PageRect { x: Units(x), y: Units(y), width: Units(w), height: Units(h) }
    }

    #[test]
    fn a_segment_knows_which_way_it_runs() {
        assert!(horizontal(5, 0, 10).is_horizontal());
        assert!(!vertical(5, 0, 10).is_horizontal());
        assert_eq!(horizontal(5, 0, 10).length(), 10);
    }

    #[test]
    fn a_run_through_a_footprint_is_a_cut() {
        assert!(horizontal(5, 0, 20).cuts_through(&rect(4, 0, 8, 10)));
        assert!(vertical(6, 0, 20).cuts_through(&rect(4, 4, 8, 10)));
    }

    #[test]
    fn a_run_along_an_edge_is_not_a_cut() {
        // Every route starts and ends on an edge, so touching one may not count against it.
        assert!(!horizontal(0, 0, 20).cuts_through(&rect(4, 0, 8, 10)));
        assert!(!horizontal(10, 0, 20).cuts_through(&rect(4, 0, 8, 10)));
        assert!(!vertical(4, 0, 20).cuts_through(&rect(4, 0, 8, 10)));
    }

    #[test]
    fn a_run_clear_of_a_footprint_is_not_a_cut() {
        assert!(!horizontal(30, 0, 20).cuts_through(&rect(4, 0, 8, 10)));
        assert!(!vertical(60, 0, 20).cuts_through(&rect(4, 0, 8, 10)));
    }

    #[test]
    fn segments_that_meet_inside_both_cross() {
        assert_eq!(horizontal(5, 0, 10).meets(&vertical(5, 0, 10)), Meeting::Crossing);
        assert_eq!(vertical(5, 0, 10).meets(&horizontal(5, 0, 10)), Meeting::Crossing);
    }

    #[test]
    fn segments_meeting_at_an_end_of_both_do_not_cross() {
        // Two edges leaving one port share that point; the diagram has no crossing there.
        assert_eq!(horizontal(5, 0, 10).meets(&vertical(0, 5, 20)), Meeting::Clear);
        assert_eq!(horizontal(5, 0, 10).meets(&vertical(10, 5, 20)), Meeting::Clear);
    }

    #[test]
    fn a_corner_landing_on_a_run_is_not_a_crossing() {
        // The route turned against the other rather than through it. Every route leaving a side
        // ends where its neighbours pass, at the centers the router weighs them from, so
        // counting this would charge every fan for a meeting the port lattice then removes.
        assert_eq!(horizontal(5, 0, 10).meets(&vertical(10, 0, 20)), Meeting::Clear);
        assert_eq!(vertical(10, 0, 20).meets(&horizontal(5, 0, 10)), Meeting::Clear);
    }

    #[test]
    fn segments_that_do_not_reach_each_other_are_clear() {
        assert_eq!(horizontal(5, 0, 10).meets(&vertical(30, 0, 20)), Meeting::Clear);
        assert_eq!(horizontal(5, 0, 10).meets(&vertical(5, 40, 60)), Meeting::Clear);
    }

    #[test]
    fn two_runs_in_one_channel_run_along_one_another() {
        assert_eq!(horizontal(5, 0, 10).meets(&horizontal(5, 4, 20)), Meeting::Shared(6));
        assert_eq!(horizontal(5, 0, 10).meets(&horizontal(6, 0, 10)), Meeting::Clear);
        assert_eq!(horizontal(5, 0, 10).meets(&horizontal(5, 10, 20)), Meeting::Clear);
    }

    #[test]
    fn corners_become_the_runs_between_them() {
        let points = [(Units(0), Units(0)), (Units(0), Units(5)), (Units(9), Units(5))];
        let runs = segments(&points);
        assert_eq!(runs.len(), 2);
        assert!(!runs[0].is_horizontal());
        assert!(runs[1].is_horizontal());
    }

    #[test]
    fn a_corner_that_goes_nowhere_is_not_a_run() {
        let points = [(Units(0), Units(0)), (Units(0), Units(0)), (Units(0), Units(5))];
        assert_eq!(segments(&points).len(), 1);
    }
}
