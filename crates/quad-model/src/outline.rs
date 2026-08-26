//! The line a shape is drawn along.
//!
//! One shape, one outline, read by everything that needs it. The router puts a port on it, every
//! backend draws it, and the JSON output carries it so a tool drawing quad's geometry draws the
//! same edge the port was placed on. Stating it twice is what put a port beside a parallelogram
//! rather than on it: two `height / 3`s, one of them rounded to whole units and one of them not.

use quad_syntax::Shape;
use quad_geom::{PagePoint, PageRect, Units};

/// A shape's drawn edge, in whole grid units.
///
/// The three cases are the three things a backend can draw. The case a shape takes is fixed by
/// [`Outline::of`], and the numbers inside it are the only description of that shape there is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outline {
    /// The cell itself: `box`.
    Rect(PageRect),
    /// A rectangle with a semicircular cap at each end of the flow: `end`.
    Stadium { rect: PageRect, radius: Units },
    /// A closed run of corners: the diamond of `choice`, the parallelogram of `io`, the triangle
    /// of `mark` and the folded rectangle of `note`.
    Polygon(Vec<PagePoint>),
}

impl Outline {
    /// The outline of a shape drawn in `rect`.
    pub fn of(shape: Shape, rect: PageRect) -> Outline {
        let point = |x: Units, y: Units| PagePoint { x, y };
        match shape {
            Shape::Box => Outline::Rect(rect),
            // A rectangle with one corner turned back. The fold is drawn over the outline by
            // `creases`, which reads the same corner from the same number.
            Shape::Note => {
                let fold = fold_of(rect);
                Outline::Polygon(vec![
                    point(rect.x, rect.y),
                    point(rect.right() - fold, rect.y),
                    point(rect.right(), rect.y + fold),
                    point(rect.right(), rect.bottom()),
                    point(rect.x, rect.bottom()),
                ])
            }
            Shape::Mark => Outline::Polygon(vec![
                point(rect.center_x(), rect.y),
                point(rect.right(), rect.bottom()),
                point(rect.x, rect.bottom()),
            ]),
            Shape::End => Outline::Stadium { rect, radius: Units(rect.height.get() / 2) },
            Shape::Choice => Outline::Polygon(vec![
                point(rect.center_x(), rect.y),
                point(rect.right(), rect.center_y()),
                point(rect.center_x(), rect.bottom()),
                point(rect.x, rect.center_y()),
            ]),
            Shape::Io => {
                let skew = Units(rect.height.get() / 3);
                Outline::Polygon(vec![
                    point(rect.x + skew, rect.y),
                    point(rect.right(), rect.y),
                    point(rect.right() - skew, rect.bottom()),
                    point(rect.x, rect.bottom()),
                ])
            }
        }
    }

    /// The cell the shape was drawn in.
    pub fn rect(&self) -> PageRect {
        match self {
            Outline::Rect(rect) | Outline::Stadium { rect, .. } => *rect,
            Outline::Polygon(points) => enclosing(points),
        }
    }

    /// The place the outline crosses the side facing `normal`, `offset` along that side.
    ///
    /// This is where a port goes. A box meets its cell everywhere so the answer is the cell's own
    /// edge; every other shape falls away from the cell as the port moves off the middle of a
    /// side, and by how much is read off the outline rather than worked out a second time.
    pub fn port(&self, normal: (i32, i32), offset: Units) -> PagePoint {
        let rect = self.rect();
        let (along, inward) = match normal {
            (0, 1) => (rect.center_x() + offset, Inward::Up),
            (0, -1) => (rect.center_x() + offset, Inward::Down),
            (1, 0) => (rect.center_y() + offset, Inward::Left),
            _ => (rect.center_y() + offset, Inward::Right),
        };
        let across = self.crossing(along, inward);
        match inward {
            Inward::Up | Inward::Down => PagePoint { x: along, y: across },
            Inward::Left | Inward::Right => PagePoint { x: across, y: along },
        }
    }

    /// The outline's own coordinate on the axis `inward` runs along, at `along` on the other.
    ///
    /// Reading from outside the shape and stopping at the first line met is what makes this one
    /// rule for every outline: the answer for a rectangle is its edge, for a polygon it is the
    /// furthest corner-to-corner line in that direction, and for a stadium it is the cap.
    fn crossing(&self, along: Units, inward: Inward) -> Units {
        let rect = self.rect();
        match self {
            Outline::Rect(_) => rect_edge(rect, inward),
            Outline::Stadium { rect, radius } => {
                let flat = (rect.width.get() / 2 - radius.get()).max(0);
                let from_center = match inward {
                    Inward::Up | Inward::Down => (along - rect.center_x()).get().abs(),
                    Inward::Left | Inward::Right => (along - rect.center_y()).get().abs(),
                };
                let inset = match inward {
                    // The caps sit at the two ends of the page's x axis, so a port on the top or
                    // the bottom follows the curve and one on an end sits on the cap's apex.
                    Inward::Up | Inward::Down => {
                        let into_cap = (from_center - flat).clamp(0, radius.get());
                        radius.get() - leg(radius.get(), into_cap)
                    }
                    Inward::Left | Inward::Right => {
                        radius.get() - leg(radius.get(), from_center)
                    }
                };
                match inward {
                    Inward::Up => rect.bottom() - Units(inset),
                    Inward::Down => rect.y + Units(inset),
                    Inward::Left => rect.right() - Units(inset),
                    Inward::Right => rect.x + Units(inset),
                }
            }
            Outline::Polygon(points) => {
                polygon_crossing(points, along, inward).unwrap_or_else(|| rect_edge(rect, inward))
            }
        }
    }

    /// The corners, for a backend that draws the outline as a path.
    ///
    /// A stadium has none, because its caps are curves rather than corners; a backend draws it
    /// from [`Outline::Stadium`]'s own numbers instead.
    pub fn corners(&self) -> Vec<PagePoint> {
        match self {
            Outline::Rect(rect) => vec![
                PagePoint { x: rect.x, y: rect.y },
                PagePoint { x: rect.right(), y: rect.y },
                PagePoint { x: rect.right(), y: rect.bottom() },
                PagePoint { x: rect.x, y: rect.bottom() },
            ],
            Outline::Stadium { .. } => Vec::new(),
            Outline::Polygon(points) => points.clone(),
        }
    }
}

/// The distance a `note`'s corner is turned back.
///
/// One number, read by the outline that cuts the corner and by the crease drawn inside it, so the
/// fold cannot land anywhere but on the corner it belongs to.
fn fold_of(rect: PageRect) -> Units {
    Units(rect.height.get() / 3)
}

/// The lines drawn inside a shape's outline, over the fill.
///
/// Only `note` has any: the two short runs that make its turned corner read as a fold rather than
/// as a cut. They are stated here beside the outline they belong to, so no backend works out
/// where the fold goes.
pub fn creases(shape: Shape, rect: PageRect) -> Vec<Vec<PagePoint>> {
    if shape != Shape::Note {
        return Vec::new();
    }
    let fold = fold_of(rect);
    vec![vec![
        PagePoint { x: rect.right() - fold, y: rect.y },
        PagePoint { x: rect.right() - fold, y: rect.y + fold },
        PagePoint { x: rect.right(), y: rect.y + fold },
    ]]
}

/// The way a reader of the outline is traveling, coming in from outside the shape.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Inward {
    /// From below the shape, so the answer is the largest coordinate on the outline.
    Up,
    Down,
    /// From the right of the shape, so the answer is the largest x on the outline.
    Left,
    Right,
}

impl Inward {
    /// True where this direction reads the page's y axis rather than its x axis.
    fn vertical(self) -> bool {
        matches!(self, Inward::Up | Inward::Down)
    }

    /// True where the outline's coordinate is the largest of the ones met, not the smallest.
    fn takes_the_largest(self) -> bool {
        matches!(self, Inward::Up | Inward::Left)
    }
}

fn rect_edge(rect: PageRect, inward: Inward) -> Units {
    match inward {
        Inward::Up => rect.bottom(),
        Inward::Down => rect.y,
        Inward::Left => rect.right(),
        Inward::Right => rect.x,
    }
}

/// The place the polygon's boundary sits, reading inward at `along`.
///
/// Returns `None` where no edge spans `along`, which happens only for a port past the end of the
/// shape; the caller falls back to the cell.
fn polygon_crossing(points: &[PagePoint], along: Units, inward: Inward) -> Option<Units> {
    let mut found: Option<Units> = None;
    for pair in edges(points) {
        let (from, to) = pair;
        let (a, b) = if inward.vertical() { (from.x, to.x) } else { (from.y, to.y) };
        let (low, high) = if a <= b { (a, b) } else { (b, a) };
        if along < low || along > high {
            continue;
        }
        let (p, q) = if inward.vertical() { (from.y, to.y) } else { (from.x, to.x) };
        let met = if a == b {
            // The edge runs straight at the reader, so both of its ends lie on this line.
            if inward.takes_the_largest() {
                p.max(q)
            } else {
                p.min(q)
            }
        } else {
            // Round toward the shape, so a port sits on the line rather than a unit outside it.
            let step = (q - p).get() * (along - a).get();
            let inset = if inward.takes_the_largest() {
                div_floor(step, (b - a).get())
            } else {
                div_ceil(step, (b - a).get())
            };
            p + Units(inset)
        };
        found = Some(match found {
            Some(best) if inward.takes_the_largest() => best.max(met),
            Some(best) => best.min(met),
            None => met,
        });
    }
    found
}

/// The polygon's edges, closing the last corner back onto the first.
fn edges(points: &[PagePoint]) -> impl Iterator<Item = (PagePoint, PagePoint)> + '_ {
    points
        .iter()
        .copied()
        .zip(points.iter().copied().cycle().skip(1))
        .take(points.len())
}

/// The smallest upright rectangle holding these points.
pub(crate) fn enclosing(points: &[PagePoint]) -> PageRect {
    let x = points.iter().map(|p| p.x).min().unwrap_or(Units::ZERO);
    let y = points.iter().map(|p| p.y).min().unwrap_or(Units::ZERO);
    let right = points.iter().map(|p| p.x).max().unwrap_or(Units::ZERO);
    let bottom = points.iter().map(|p| p.y).max().unwrap_or(Units::ZERO);
    PageRect { x, y, width: right - x, height: bottom - y }
}

fn div_floor(numerator: i32, denominator: i32) -> i32 {
    let (q, r) = (numerator / denominator, numerator % denominator);
    if (r != 0) && ((r < 0) != (denominator < 0)) {
        q - 1
    } else {
        q
    }
}

/// The third side of a right angle: the whole part of √(`hypotenuse`² − `other`²).
///
/// The squaring is done here rather than by the caller, because a cell tall enough makes a
/// radius squared leave `i32` while its root still fits one. An `other` past the hypotenuse
/// gives nothing back, which is [`quad_geom::isqrt`] flooring a negative square at zero.
fn leg(hypotenuse: i32, other: i32) -> i32 {
    let square =
        i64::from(hypotenuse) * i64::from(hypotenuse) - i64::from(other) * i64::from(other);
    quad_geom::isqrt(square) as i32
}

fn div_ceil(numerator: i32, denominator: i32) -> i32 {
    -div_floor(-numerator, denominator)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell() -> PageRect {
        PageRect { x: Units(10), y: Units(20), width: Units(24), height: Units(8) }
    }

    const NORMALS: [(i32, i32); 4] = [(0, 1), (0, -1), (1, 0), (-1, 0)];
    const SHAPES: &[Shape] = &
        [Shape::Box, Shape::Note, Shape::End, Shape::Choice, Shape::Io, Shape::Mark];

    /// True where the point sits on one of the outline's own lines.
    fn on_the_outline(outline: &Outline, point: PagePoint) -> bool {
        match outline {
            Outline::Rect(rect) => {
                let on_x = point.x == rect.x || point.x == rect.right();
                let on_y = point.y == rect.y || point.y == rect.bottom();
                (on_x && point.y >= rect.y && point.y <= rect.bottom())
                    || (on_y && point.x >= rect.x && point.x <= rect.right())
            }
            Outline::Stadium { rect, radius } => {
                // Either on a flat run between the caps, or within a unit of a cap's circle.
                let flat = point.y == rect.y || point.y == rect.bottom();
                if flat {
                    return point.x >= rect.x && point.x <= rect.right();
                }
                let center_x = if point.x < rect.center_x() {
                    rect.x + *radius
                } else {
                    rect.right() - *radius
                };
                let dx = (point.x - center_x).get();
                let dy = (point.y - rect.center_y()).get();
                let square = i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy);
                let distance = quad_geom::isqrt(square) as i32;
                (distance - radius.get()).abs() <= 1
            }
            Outline::Polygon(points) => edges(points).any(|(from, to)| {
                let cross = (to.x - from.x).get() * (point.y - from.y).get()
                    - (to.y - from.y).get() * (point.x - from.x).get();
                let span = (to.x - from.x).get().abs().max((to.y - from.y).get().abs()).max(1);
                cross.abs() <= span
                    && point.x >= from.x.min(to.x)
                    && point.x <= from.x.max(to.x)
                    && point.y >= from.y.min(to.y)
                    && point.y <= from.y.max(to.y)
            }),
        }
    }

    /// A cell tall enough to put a squared radius past `i32` still places a port on the curve.
    ///
    /// A stadium's radius is half the cell height, and a theme names a cell in whole units with
    /// no ceiling, so squaring the radius in `i32` wraps from a height of 92_682 up. Wrapped, the
    /// inset came out as the whole radius and every port landed at the middle of the shape.
    #[test]
    fn a_stadium_too_large_to_square_still_puts_its_ports_on_its_outline() {
        let tall = PageRect { x: Units(0), y: Units(0), width: Units(24), height: Units(200_000) };
        let outline = Outline::of(Shape::End, tall);
        assert_eq!(outline.port((0, 1), Units::ZERO).y, tall.bottom(), "the apex is the cell edge");
        assert!(outline.port((0, 1), Units(12)).y < tall.bottom(), "and the cap falls away");

        let wide =
            PageRect { x: Units(0), y: Units(0), width: Units(200_000), height: Units(200_000) };
        let outline = Outline::of(Shape::End, wide);
        assert_eq!(outline.port((1, 0), Units::ZERO).x, wide.right(), "the apex is the cell edge");
        assert!(outline.port((1, 0), Units(50_000)).x < wide.right(), "and the cap falls away");
    }

    #[test]
    fn every_port_lands_on_the_line_the_shape_is_drawn_along() {
        // The check the compiler was missing: a port worked out one way and an outline drawn
        // another agreed for a box and drifted for everything else.
        for &shape in SHAPES {
            let outline = Outline::of(shape, cell());
            for normal in NORMALS {
                let side = if normal.0 == 0 { cell().width } else { cell().height };
                for offset in -(side.get() / 2)..=(side.get() / 2) {
                    let port = outline.port(normal, Units(offset));
                    assert!(
                        on_the_outline(&outline, port),
                        "{shape:?} {normal:?} {offset}: {port:?} is off the outline"
                    );
                }
            }
        }
    }

    #[test]
    fn a_box_meets_its_cell_on_every_side() {
        let outline = Outline::of(Shape::Box, cell());
        assert_eq!(outline.port((0, 1), Units::ZERO).y, cell().bottom());
        assert_eq!(outline.port((0, -1), Units::ZERO).y, cell().y);
        assert_eq!(outline.port((1, 0), Units::ZERO).x, cell().right());
        assert_eq!(outline.port((-1, 0), Units::ZERO).x, cell().x);
    }

    #[test]
    fn a_diamond_touches_its_cell_at_the_four_side_centers() {
        let outline = Outline::of(Shape::Choice, cell());
        assert_eq!(outline.port((0, 1), Units::ZERO).y, cell().bottom());
        assert_eq!(outline.port((1, 0), Units::ZERO).x, cell().right());
    }

    #[test]
    fn a_diamond_falls_away_from_the_corners() {
        let outline = Outline::of(Shape::Choice, cell());
        let center = outline.port((0, 1), Units::ZERO).y;
        let out = outline.port((0, 1), Units(6)).y;
        assert!(out < center, "the lower edge rises toward the corner");
    }

    #[test]
    fn a_parallelogram_leans_the_same_way_on_both_slanted_sides() {
        let outline = Outline::of(Shape::Io, cell());
        let right = outline.port((1, 0), Units::ZERO).x;
        let left = outline.port((-1, 0), Units::ZERO).x;
        assert_eq!(cell().right() - right, left - cell().x, "one lean, mirrored");
        assert!(right < cell().right(), "the slant stands inside the cell at mid-height");
    }

    #[test]
    fn every_shape_is_drawn_differently_from_every_other() {
        let drawn: Vec<Outline> = SHAPES.iter().map(|shape| Outline::of(*shape, cell())).collect();
        for (at, one) in drawn.iter().enumerate() {
            for other in &drawn[at + 1..] {
                assert_ne!(one, other, "two kinds a reader cannot tell apart are one kind");
            }
        }
    }

    #[test]
    fn a_note_turns_one_corner_back_and_creases_it_there() {
        let rect = cell();
        let Outline::Polygon(points) = Outline::of(Shape::Note, rect) else {
            panic!("a note is a polygon")
        };
        assert_eq!(points.len(), 5, "a rectangle with one corner cut off");
        let fold = rect.right() - points[1].x;
        assert!(fold > Units::ZERO, "the corner is turned back by something");
        assert_eq!(points[2].y - rect.y, fold, "by as much down as across");
        let crease = &creases(Shape::Note, rect)[0];
        assert_eq!(crease[0], points[1], "the fold starts where the outline turned");
        assert_eq!(crease[2], points[2], "and ends where it came back");
    }

    #[test]
    fn only_a_note_is_creased() {
        for shape in SHAPES.iter().filter(|shape| **shape != Shape::Note) {
            assert!(creases(*shape, cell()).is_empty(), "{shape:?}");
        }
    }

    #[test]
    fn a_mark_is_a_triangle_on_the_cell_it_was_given() {
        let rect = cell();
        let Outline::Polygon(points) = Outline::of(Shape::Mark, rect) else {
            panic!("a mark is a polygon")
        };
        assert_eq!(points.len(), 3);
        assert_eq!(points[0], PagePoint { x: rect.center_x(), y: rect.y }, "apex over the middle");
        assert_eq!(points[1].y, rect.bottom(), "on a base along the whole cell");
        assert_eq!(points[2].y, rect.bottom());
    }

    #[test]
    fn a_stadium_meets_its_caps_at_the_apex() {
        let outline = Outline::of(Shape::End, cell());
        assert_eq!(outline.port((1, 0), Units::ZERO).x, cell().right());
        assert_eq!(outline.port((-1, 0), Units::ZERO).x, cell().x);
    }

    #[test]
    fn the_corners_of_a_polygon_are_the_ones_it_was_built_from() {
        let Outline::Polygon(points) = Outline::of(Shape::Choice, cell()) else {
            panic!("a diamond is a polygon");
        };
        assert_eq!(points.len(), 4);
        assert_eq!(Outline::of(Shape::Choice, cell()).corners(), points);
    }

    #[test]
    fn an_outline_remembers_the_cell_it_was_drawn_in() {
        for &shape in SHAPES {
            assert_eq!(Outline::of(shape, cell()).rect(), cell(), "{shape:?}");
        }
    }
}
