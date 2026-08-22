//! The circle a self-loop is drawn on.
//!
//! A loop leaves one side of a node and arrives on a perpendicular one, so the route turns
//! through three right angles between its two ends. Drawn square that is three corners; drawn
//! round it is three quarters of one circle, and the circle is stated here once — centre, radius
//! and which way round — rather than worked out again by each backend from the corners.
//!
//! Only the centre and the radius carry a length, and both are whole units, so a loop drawn this
//! way sits on the grid like everything else. The curve between two of its quarter points leaves
//! the grid, in the same way the round end of a stadium does.

use quad_geom::{PagePoint, PageRect, Units};

/// A circular arc, given as the circle it belongs to and the sense it is travelled in.
///
/// The two ends are the route's own first and last points, so they are not repeated here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Turn {
    pub centre: PagePoint,
    pub radius: Units,
    /// Which way round the circle the route runs, on a page whose `y` grows downward.
    pub clockwise: bool,
}

impl Turn {
    /// The direction the route travels at a point on the circle, as one of the four unit
    /// directions.
    ///
    /// A quarter point lies straight out from the centre along one axis, so the tangent there is
    /// the other axis and stays whole. This is what a head at the end of the route points along:
    /// the last two corners of a curved route are a quarter turn apart and would give a diagonal.
    pub fn tangent_at(self, at: PagePoint) -> (i32, i32) {
        let (dx, dy) =
            ((at.x - self.centre.x).get().signum(), (at.y - self.centre.y).get().signum());
        if self.clockwise {
            (-dy, dx)
        } else {
            (dy, -dx)
        }
    }

    /// The axis-parallel path that holds the arc, given the quarter points it runs through.
    ///
    /// The circle is inscribed in the square its quarter points bound, touching each side at the
    /// middle, so the sides of that square between the two ends hold the whole arc and nothing
    /// else. This is what a reservation, a crossing count and a backend with no curve all use, so
    /// none of them has to know a curve was drawn.
    pub fn hull(self, points: &[PagePoint]) -> Vec<PagePoint> {
        let corner = |a: &PagePoint, b: &PagePoint| PagePoint {
            x: a.x + b.x - self.centre.x,
            y: a.y + b.y - self.centre.y,
        };
        let mut path = Vec::with_capacity(points.len() * 2);
        for pair in points.windows(2) {
            path.push(pair[0]);
            path.push(corner(&pair[0], &pair[1]));
        }
        path.extend(points.last().copied());
        path
    }

    /// The square the circle is inscribed in.
    pub fn bounds(self) -> PageRect {
        PageRect {
            x: self.centre.x - self.radius,
            y: self.centre.y - self.radius,
            width: self.radius * 2,
            height: self.radius * 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TURN: Turn =
        Turn { centre: PagePoint { x: Units(30), y: Units(7) }, radius: Units(4), clockwise: false };

    fn at(x: i32, y: i32) -> PagePoint {
        PagePoint { x: Units(x), y: Units(y) }
    }

    #[test]
    fn the_tangent_at_a_quarter_point_is_a_whole_direction() {
        // Anticlockwise on a page whose y grows downward runs south, east, north, west.
        assert_eq!(TURN.tangent_at(at(30, 11)), (1, 0), "leaving the south point rightward");
        assert_eq!(TURN.tangent_at(at(34, 7)), (0, -1), "the east point upward");
        assert_eq!(TURN.tangent_at(at(30, 3)), (-1, 0), "the north point leftward");
        assert_eq!(TURN.tangent_at(at(26, 7)), (0, 1), "and arriving at the west point downward");
    }

    #[test]
    fn turning_the_other_way_reverses_every_tangent() {
        let other = Turn { clockwise: true, ..TURN };
        for point in [at(30, 11), at(34, 7), at(30, 3), at(26, 7)] {
            let (dx, dy) = TURN.tangent_at(point);
            assert_eq!(other.tangent_at(point), (-dx, -dy));
        }
    }

    #[test]
    fn the_hull_runs_round_the_outside_of_the_arc() {
        let quarters = [at(30, 11), at(34, 7), at(30, 3), at(26, 7)];
        assert_eq!(
            TURN.hull(&quarters),
            [at(30, 11), at(34, 11), at(34, 7), at(34, 3), at(30, 3), at(26, 3), at(26, 7)],
        );
    }

    #[test]
    fn the_circle_is_bounded_by_its_own_quarter_points() {
        let bounds = TURN.bounds();
        assert_eq!((bounds.x, bounds.y), (Units(26), Units(3)));
        assert_eq!((bounds.right(), bounds.bottom()), (Units(34), Units(11)));
    }
}
