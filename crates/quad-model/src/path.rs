//! The line a route is drawn along.
//!
//! One route, one path: every backend draws it, the JSON output carries it, and label placement
//! reads the room each curve takes. One parallelogram stated in two places, differing by where a
//! division rounded, once put a port beside a shape rather than on it.
//!
//! A route turns a right angle at each of its corners. A theme may ease those corners instead,
//! and the curve that eases one is a quadratic given by three points: the two ends, standing back
//! along the runs the corner joins, and the corner itself as the control point. All three are
//! whole grid units, so an eased route sits on the grid the way a round self-loop does. The curve
//! between them leaves the grid, in the same way the round end of a stadium does.
//!
//! This is a quadratic rather than a circular arc because a circle has one radius and so eats the
//! same length off both runs it joins. Two runs of different lengths would then keep a
//! straight remainder on the longer one however tight the theme asked for, and a theme asking for
//! no straight part at all would not get one.

use quad_geom::{Grid, PagePoint, PageRect, Points, Units};
use quad_theme::Tightness;

/// The line a route is drawn along: where it starts, and each step from there to its end.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Path {
    pub start: PagePoint,
    pub steps: Vec<Step>,
    /// The corners the route turns at, kept rather than read back out of the steps.
    ///
    /// A square corner and the trimmed end of a run beside a curve are both a [`Step::Line`], so
    /// the steps cannot say which a point was, and a reading that guesses drops a corner from a
    /// route whose corners are not all eased alike.
    route: Vec<PagePoint>,
}

/// One step of a path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// A straight run to this point.
    Line(PagePoint),
    /// A curve to `to`, easing the corner at `at`.
    ///
    /// It meets the run before it and the run after it along their own directions, so a route
    /// drawn with these turns without a kink at either end of the curve.
    Curve { at: PagePoint, to: PagePoint },
}

impl Path {
    /// The path a route with these corners is drawn along, with each corner eased by `tightness`.
    ///
    /// Every run is halved at a grid point and no corner reaches past that point, so the two
    /// curves on one run never overlap and at full reach they meet on it exactly. A run ending
    /// on a node has a corner at one end only, so it gives its whole length to that one: the
    /// route then leaves and arrives already curving, along the side it stands on.
    ///
    /// A run meeting a corner is eased only where it runs on one axis: `toward` steps each axis
    /// by the reach, so a curve eased into a diagonal would leave the route. A route with no
    /// corner is copied through, which is how a free `~>` edge is drawn.
    pub fn of(corners: &[PagePoint], tightness: Tightness) -> Path {
        let Some((&start, rest)) = corners.split_first() else {
            return Path { start: PagePoint::ORIGIN, steps: Vec::new(), route: Vec::new() };
        };
        let mut steps = Vec::with_capacity(rest.len());
        let mut at = start;
        for (index, &corner) in rest.iter().enumerate() {
            let Some(&next) = rest.get(index + 1) else { break };
            // A curve is drawn only where the route turns and has room on both sides to turn
            // in. With the three points in a line the control point lands on one of the curve's
            // own ends, so it would draw the corner anyway while `eased` and `curved` reported a
            // turn the drawing does not have. A diagonal run is not a route this eases either:
            // `toward` steps each axis by the reach, so a curve there would leave the route.
            // Both are held here rather than by an assertion alone, because I5 promises them of
            // a release, where an assertion is gone.
            let straight = (at.x == corner.x || at.y == corner.y)
                && (corner.x == next.x || corner.y == next.y);
            let back = tightness.reach(room(corners, index + 1, Reach::Back));
            let forward = tightness.reach(room(corners, index + 1, Reach::Forward));
            let (from, to) = (toward(corner, at, back), toward(corner, next, forward));
            if !straight || in_line(from, corner, to) {
                steps.push(Step::Line(corner));
                at = corner;
                continue;
            }
            if from != at {
                steps.push(Step::Line(from));
            }
            steps.push(Step::Curve { at: corner, to });
            at = to;
        }
        if let Some(&end) = corners.last() {
            if at != end {
                steps.push(Step::Line(end));
            }
        }
        Path { start, steps, route: corners.to_vec() }
    }

    /// The corners the route turns at, which a backend with no curve of its own draws.
    ///
    /// The same points at every tightness, so a coarser grid draws one shape whatever a theme
    /// asked for.
    pub fn corners(&self) -> &[PagePoint] {
        &self.route
    }

    /// A path of straight runs, for a line no theme eases: a note's crease, and the fallback a
    /// backend with no curve of its own draws an arc with.
    pub fn straight(corners: &[PagePoint]) -> Path {
        Path::of(corners, Tightness::SQUARE)
    }

    /// True where any corner is drawn as a curve, so a backend can write the straight case the
    /// way it always has.
    pub fn eased(&self) -> bool {
        self.steps.iter().any(|step| matches!(step, Step::Curve { .. }))
    }

    /// The room each curve of this path takes, as the rectangle holding it.
    ///
    /// A curve lies inside the triangle its three points bound, so the upright rectangle around
    /// those three holds it. A label a unit clear of the runs either side can still land on the
    /// curve between them, so that rectangle is what a label keeps out of.
    pub fn curved(&self) -> impl Iterator<Item = PageRect> + '_ {
        let mut from = self.start;
        self.steps.iter().filter_map(move |step| match *step {
            Step::Line(to) => {
                from = to;
                None
            }
            Step::Curve { at, to } => {
                let held = crate::outline::enclosing(&[from, at, to]);
                from = to;
                Some(held)
            }
        })
    }
}

impl Step {
    /// The two control points of the cubic that draws a curve, for a backend with no quadratic
    /// of its own.
    ///
    /// A cubic can draw a quadratic exactly, with each control point two thirds of the way from
    /// one end of the curve to the corner it eases. They are in page points, the way an
    /// arrowhead's corners are, so a backend flips them onto its own axis the way it flips those,
    /// and the thirds are taken there rather than in units so a curve stays where the grid put it.
    pub fn cubic(grid: &Grid, from: PagePoint, at: PagePoint, to: PagePoint) -> [(Points, Points); 2] {
        // Worked out wide: the two thirds double the span between the curve's end and its corner
        // before dividing, and that product is the one here that leaves i32.
        let toward = |end: Points, corner: Points| {
            let reach = (i64::from(corner.get()) - i64::from(end.get())) * 2 / 3;
            Points((i64::from(end.get()) + reach).clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                as i32)
        };
        let control = |end: PagePoint| {
            (
                toward(grid.to_points(end.x), grid.to_points(at.x)),
                toward(grid.to_points(end.y), grid.to_points(at.y)),
            )
        };
        [control(from), control(to)]
    }
}

/// The run a corner reaches into.
enum Reach {
    /// Into the run that arrives at it.
    Back,
    /// Into the run that leaves it.
    Forward,
}

/// The room the corner at `index` has in the run on one side of it, in whole units.
///
/// Every run is halved at a grid point that neither of its two corners may reach past, so the two
/// together take the run and no more. A run with a corner at one end only — the first and the
/// last, which stand on a node — gives its whole length to that corner.
fn room(corners: &[PagePoint], index: usize, reach: Reach) -> Units {
    let last = corners.len() - 1;
    let (run, alone) = match reach {
        Reach::Back => (index - 1, index - 1 == 0),
        Reach::Forward => (index, index + 1 == last),
    };
    let length = span(corners[run], corners[run + 1]);
    if alone {
        return length;
    }
    // The half point is measured from the run's own start, so both its corners find the same
    // point and the unit an odd run cannot halve falls to the later of the two.
    let half = Units(length.get() / 2);
    match reach {
        Reach::Back => length - half,
        Reach::Forward => half,
    }
}

/// True where three points of a route stand in one line, so the corner between them turns
/// through nothing and a curve easing it would be that line drawn again.
fn in_line(from: PagePoint, at: PagePoint, to: PagePoint) -> bool {
    (from.x == at.x && at.x == to.x) || (from.y == at.y && at.y == to.y)
}

/// The point `by` units from `at` along the run toward `other`.
fn toward(at: PagePoint, other: PagePoint, by: Units) -> PagePoint {
    let step = |from: Units, to: Units| from + Units((to - from).get().signum()) * by.get();
    PagePoint { x: step(at.x, other.x), y: step(at.y, other.y) }
}

/// A run's length, on whichever axis it travels.
pub fn span(from: PagePoint, to: PagePoint) -> Units {
    Units((to.x - from.x).get().abs() + (to.y - from.y).get().abs())
}


#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32) -> PagePoint {
        PagePoint { x: Units(x), y: Units(y) }
    }

    fn share(value: i64) -> Tightness {
        Tightness::from_share(value).expect("a share between 0 and 100")
    }

    /// An L with runs of 10 and 6, both ending on a node.
    const ELL: [PagePoint; 3] =
        [PagePoint { x: Units(0), y: Units(0) }, PagePoint { x: Units(0), y: Units(10) },
         PagePoint { x: Units(6), y: Units(10) }];

    #[test]
    fn a_square_corner_is_the_polyline_it_always_was() {
        let path = Path::of(&ELL, Tightness::SQUARE);
        assert_eq!(path.start, at(0, 0));
        assert_eq!(path.steps, [Step::Line(at(0, 10)), Step::Line(at(6, 10))]);
        assert!(!path.eased());
        assert_eq!(path.corners(), &ELL[..]);
    }

    #[test]
    fn a_route_with_no_corner_is_never_eased() {
        let straight = [at(0, 0), at(0, 10)];
        for share in [share(0), share(50), Tightness::SQUARE] {
            let path = Path::of(&straight, share);
            assert_eq!(path.steps, [Step::Line(at(0, 10))], "a straight route stays one run");
            assert!(!path.eased());
        }
    }

    #[test]
    fn the_tightest_curve_leaves_no_run_straight() {
        // Both runs end on a node, so the one corner takes each of them whole.
        let path = Path::of(&ELL, share(0));
        assert_eq!(path.start, at(0, 0));
        assert_eq!(path.steps, [Step::Curve { at: at(0, 10), to: at(6, 10) }]);
        assert!(path.eased());
    }

    #[test]
    fn a_corner_halfway_reaches_half_of_what_it_could() {
        let path = Path::of(&ELL, share(50));
        assert_eq!(
            path.steps,
            [
                Step::Line(at(0, 5)),
                Step::Curve { at: at(0, 10), to: at(3, 10) },
                Step::Line(at(6, 10)),
            ]
        );
    }

    #[test]
    fn two_corners_share_the_run_between_them_and_take_all_of_it() {
        // A zigzag: 4 down, 7 across, 4 down. The middle run has a corner at each end.
        let corners = [at(0, 0), at(0, 4), at(7, 4), at(7, 8)];
        let path = Path::of(&corners, share(0));
        // The odd unit of the middle run falls to the later corner, so the two meet at 3.
        assert_eq!(
            path.steps,
            [
                Step::Curve { at: at(0, 4), to: at(3, 4) },
                Step::Curve { at: at(7, 4), to: at(7, 8) },
            ]
        );
        assert!(path.eased(), "nothing between the two curves is left straight");
    }

    #[test]
    fn a_curve_never_reaches_past_the_corner_it_eases() {
        let path = Path::of(&ELL, share(0));
        let held: Vec<PageRect> = path.curved().collect();
        assert_eq!(held.len(), 1);
        assert_eq!((held[0].x, held[0].y), (Units(0), Units(0)));
        assert_eq!((held[0].right(), held[0].bottom()), (Units(6), Units(10)));
    }

    #[test]
    fn a_square_corner_takes_no_room_at_all() {
        assert_eq!(Path::of(&ELL, Tightness::SQUARE).curved().count(), 0);
    }

    /// A corner with less than a unit of room to give is drawn square, rather than as a curve
    /// between two points a rounding put on top of each other.
    #[test]
    fn a_corner_with_no_room_to_spare_stays_square() {
        let path = Path::of(&ELL, share(99));
        assert!(!path.eased());
        assert_eq!(path.corners(), &ELL[..]);
    }

    /// A share that leaves one side of a corner a whole unit and the other none of one draws the
    /// square corner: a quadratic whose control point is one of its own ends eases nothing, and
    /// writing it as a curve would have `eased` and `curved` report a turn the drawing lacks.
    #[test]
    fn a_corner_with_room_on_one_side_only_stays_square() {
        // ELL's runs are 10 and 6, so at 90 the long one gives a unit and the short one none.
        let path = Path::of(&ELL, share(90));
        assert!(!path.eased(), "{:?}", path.steps);
        assert_eq!(path.steps, [Step::Line(at(0, 10)), Step::Line(at(6, 10))]);
        assert_eq!(path.curved().count(), 0, "a square corner takes no room");
    }

    #[test]
    fn a_corner_whose_arriving_run_has_no_room_stays_square() {
        let path = Path::of(&[at(0, 0), at(0, 1), at(20, 1)], share(50));
        assert!(!path.eased(), "{:?}", path.steps);
        assert_eq!(path.curved().count(), 0);
    }

    /// Three points in a line are no corner, so nothing is eased between them however tight the
    /// share: a curve there would draw the run again and take room from a label for nothing.
    /// A diagonal run is drawn as it stands. `toward` steps each axis by the reach, so a curve
    /// eased into one would start and end off the route — and I5 promises against that in a
    /// release, where an assertion is not there to catch it.
    #[test]
    fn a_corner_between_diagonal_runs_is_drawn_as_it_stands() {
        let slanted = [at(0, 0), at(4, 4), at(8, 0)];
        let path = Path::of(&slanted, share(0));
        assert!(!path.eased(), "{:?}", path.steps);
        assert_eq!(path.corners(), &slanted[..]);
        assert_eq!(path.curved().count(), 0);
    }

    #[test]
    fn three_points_in_a_line_are_no_corner_to_ease() {
        let straight_on = [at(0, 0), at(0, 5), at(0, 10)];
        let path = Path::of(&straight_on, share(0));
        assert!(!path.eased(), "{:?}", path.steps);
        assert_eq!(path.corners(), &straight_on[..]);
    }

    /// A route that never left the point it started on is still two corners, and a coarser grid
    /// draws both. `route` emits one where it could find no route at all.
    #[test]
    fn a_route_that_stands_still_keeps_the_run_it_was_given() {
        let still = [at(7, 3), at(7, 3)];
        assert_eq!(Path::of(&still, Tightness::SQUARE).corners(), &still[..]);
        assert_eq!(Path::of(&still, share(0)).corners(), &still[..]);
    }

    /// Every point a backend is handed is one the route already stood on, which is I1 holding
    /// through the easing rather than being restored after it.
    #[test]
    fn every_point_of_a_path_stands_on_the_route_it_eases() {
        let corners = [at(0, 0), at(0, 9), at(7, 9), at(7, 15)];
        let on_a_run = |p: PagePoint| {
            corners.windows(2).any(|run| {
                let (a, b) = (run[0], run[1]);
                (a.x.min(b.x)..=a.x.max(b.x)).contains(&p.x)
                    && (a.y.min(b.y)..=a.y.max(b.y)).contains(&p.y)
            })
        };
        for share in [share(0), share(20), share(50), share(80)] {
            let path = Path::of(&corners, share);
            let mut points = vec![path.start];
            for step in &path.steps {
                match *step {
                    Step::Line(to) => points.push(to),
                    Step::Curve { at, to } => points.extend([at, to]),
                }
            }
            for point in points {
                assert!(on_a_run(point), "at {share:?}: {point:?} stands off the route");
            }
        }
    }

    /// The cubic these controls draw is the quadratic itself, so PDF and TikZ draw the curve SVG
    /// writes and the JSON carries.
    #[test]
    fn a_cubic_control_stands_two_thirds_of_the_way_to_the_corner() {
        let grid = Grid::default();
        let points = |units: i32| grid.to_points(Units(units));
        assert_eq!(
            Step::cubic(&grid, at(0, 0), at(0, 3), at(3, 3)),
            [(points(0), points(2)), (points(1), points(3))]
        );
    }

    #[test]
    fn the_corners_of_an_eased_path_are_the_ones_it_was_built_from() {
        let corners = [at(0, 0), at(0, 4), at(7, 4), at(7, 8)];
        for share in [share(0), share(37), share(50), Tightness::SQUARE] {
            assert_eq!(Path::of(&corners, share).corners(), &corners[..], "at {share:?}");
        }
    }
}
