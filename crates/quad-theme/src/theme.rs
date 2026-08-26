//! The house typography and role map a diagram is compiled against.

use crate::color::Color;
use quad_geom::{Grid, Points, Units};

/// The way one role is drawn.
///
/// A role carries ink and nothing that could move a box: there is no width, no span and no
/// position here, so I10 is held by the shape of the type rather than by a rule to remember.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ink {
    pub stroke: Color,
    pub fill: Color,
    pub text: Color,
    /// Stroke width in thousandths of a point.
    pub stroke_width: i32,
    /// The length of one dash, and of the gap after it, in thousandths of a point.
    pub dash: i32,
    /// An arrowhead's length, in thousandths of a point.
    ///
    /// A head is ink rather than geometry: it marks which way a line runs and carries no meaning
    /// a reader measures, so it is set in points beside the stroke rather than in grid units,
    /// where the smallest head the grid could express would be as wide as a line of type.
    pub head_length: i32,
    /// Whether what this ink draws is dashed — a route, and the outline of a shape alike. A role
    /// that means "not quite part of this" says so wherever it is drawn rather than on the edges
    /// only.
    pub dashed: bool,
}

impl Default for Ink {
    fn default() -> Self {
        Self {
            stroke: Color::new(0x1c, 0x1e, 0x22),
            fill: Color::new(0xff, 0xff, 0xff),
            text: Color::new(0x1c, 0x1e, 0x22),
            stroke_width: 1000,
            dash: 4000,
            head_length: 6000,
            dashed: false,
        }
    }
}

/// How the diagram is drawn, apart from the ink a role decides.
///
/// Two things live here. The bands and rules every diagram gets, which no role names, so their
/// ink is the house's rather than any one thing's — kept here so a backend never holds a color of
/// its own, four of them each naming the same gray being four places for it to drift. And the
/// shape a route's turns take, which is one answer for the whole project the way the grid is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    /// The shaded lane band. Bands alternate between this and the page.
    pub lane: Color,
    /// The page itself, which is also what an edge label is set on.
    pub page: Color,
    /// The rule drawn round a group.
    pub group: Color,
    /// That rule's width, and the length of each of its dashes, in thousandths of a point.
    pub rule_width: i32,
    pub rule_dash: i32,
    /// The way a self-loop is drawn.
    pub loops: LoopStyle,
    /// The share of each corner a route keeps.
    pub corners: Tightness,
}

/// The two ways a self-loop turns through its three right angles.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LoopStyle {
    /// Three corners, like every other route on the page.
    #[default]
    Square,
    /// Three quarters of one circle, which is how a state machine is usually drawn.
    Round,
}

impl LoopStyle {
    /// Reads what a theme wrote, and refuses anything else rather than guessing at it.
    pub fn from_name(written: &str) -> Option<LoopStyle> {
        match written {
            "square" => Some(LoopStyle::Square),
            "round" => Some(LoopStyle::Round),
            _ => None,
        }
    }
}

/// The share of a corner a route keeps, which is how tightly it turns.
///
/// At [`Tightness::SQUARE`] a route keeps the whole corner and turns through a right angle, which
/// is what the house theme draws. Below it the corner is eased into a curve reaching back along
/// the two runs it joins. At zero the curve reaches as far as it can: consecutive curves meet at
/// the half point of the run between them, a run ending on a node is eaten whole, and nothing of
/// the route is left straight.
///
/// The value is a share rather than a length, so it says the same thing on every grid.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tightness(i32);

impl Tightness {
    /// A right-angled corner, and the house value.
    pub const SQUARE: Tightness = Tightness(100);

    /// None of a corner kept, so a route that turns has no straight part left.
    pub const BARE: Tightness = Tightness(0);

    /// Reads a share a theme wrote, and refuses one outside 0 to 100 rather than clamping it.
    ///
    /// A theme is edited by a person, and a `120` silently read as `100` is a value that does not
    /// mean what it says.
    pub fn from_share(share: i64) -> Option<Tightness> {
        (0..=i64::from(Tightness::SQUARE.0)).contains(&share).then_some(Tightness(share as i32))
    }

    /// The share as the whole number a theme writes.
    pub fn get(self) -> i32 {
        self.0
    }

    /// The distance a corner reaches into a run with `room` units to give it.
    ///
    /// The whole of the room at zero and none of it at [`Tightness::SQUARE`], in whole units, so
    /// a curve's ends stand on the grid like the corner they ease.
    pub fn reach(self, room: Units) -> Units {
        // Rounded down, so a reach never claims a unit of the run it was not given and the two
        // reaches on one run still sum to no more than the run. Worked out wide: a run is a whole
        // page across at most, but the share multiplies it by up to a hundred before the divide,
        // which is the one product here that leaves i32.
        let kept = i64::from(room.get()) * i64::from(Tightness::SQUARE.0 - self.0)
            / i64::from(Tightness::SQUARE.0);
        Units(kept.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
    }
}

impl Default for Tightness {
    fn default() -> Self {
        Tightness::SQUARE
    }
}

impl Default for Style {
    fn default() -> Self {
        Self {
            lane: Color::new(0xf4, 0xf5, 0xf7),
            page: Color::new(0xff, 0xff, 0xff),
            group: Color::new(0x71, 0x75, 0x7c),
            rule_width: 700,
            rule_dash: 3000,
            loops: LoopStyle::Square,
            corners: Tightness::SQUARE,
        }
    }
}

/// The grid, the face and the role map, shared across every diagram in a project.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Theme {
    pub grid: Grid,
    pub face_family: String,
    pub face_size: Points,
    /// The distance between the baselines of two lines of one label.
    pub leading: Points,
    /// The size an edge label is set at, smaller than a node's so it reads as an annotation on
    /// the line rather than as another node.
    pub label_size: Points,
    /// The size the diagram's own name is set at, larger than a node's so it reads as the name
    /// of the drawing rather than as another box's label.
    pub title_size: Points,
    pub default_ink: Ink,
    pub style: Style,
    /// Role name to ink, in declaration order.
    pub roles: Vec<(String, Ink)>,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            grid: Grid::default(),
            face_family: "DejaVu Sans".into(),
            face_size: Points::from_pt(9),
            leading: Points(11_250),
            label_size: Points(7_200),
            title_size: Points(13_500),
            default_ink: Ink::default(),
            style: Style::default(),
            roles: vec![
                (
                    "error".into(),
                    Ink {
                        stroke: Color::new(0xb8, 0x2e, 0x24),
                        fill: Color::new(0xfb, 0xf1, 0xf0),
                        text: Color::new(0xb8, 0x2e, 0x24),
                        stroke_width: 1400,
                        dash: 4000,
                        head_length: 6000,
                        dashed: false,
                    },
                ),
                (
                    "external".into(),
                    Ink {
                        stroke: Color::new(0x4a, 0x55, 0x68),
                        fill: Color::new(0xf7, 0xf8, 0xfa),
                        text: Color::new(0x4a, 0x55, 0x68),
                        stroke_width: 1000,
                        dash: 4000,
                        head_length: 6000,
                        dashed: true,
                    },
                ),
                (
                    "muted".into(),
                    Ink {
                        stroke: Color::new(0x9a, 0xa0, 0xa8),
                        fill: Color::new(0xff, 0xff, 0xff),
                        text: Color::new(0x9a, 0xa0, 0xa8),
                        stroke_width: 1000,
                        dash: 4000,
                        head_length: 6000,
                        dashed: false,
                    },
                ),
            ],
        }
    }
}

impl Theme {
    /// The ink for a role, or the default where the theme names no such role.
    ///
    /// An unknown role is not an error: the source says what a thing *is*, and a theme with
    /// nothing to say about that role draws it like everything else.
    pub fn ink(&self, role: &str) -> &Ink {
        self.roles.iter().find(|(name, _)| name == role).map_or(&self.default_ink, |(_, ink)| ink)
    }

    /// The height of a line set at the title size, which is what sizes the band at the head of
    /// the page.
    ///
    /// The title's leading holds the same ratio to its size that the body's does to the face, so
    /// a theme that raises `leading` grows the head band with it.
    ///
    /// A line is never shorter than the type set on it: a theme whose leading is tighter than its
    /// face would otherwise size the band under its own name. The arithmetic is widened because
    /// both operands scale with the face size and their product does not fit a point count, and
    /// the result is a length like any other, so it obeys [`Points::LONGEST`].
    pub fn title_leading(&self) -> Points {
        let ratio = i64::from(self.title_size.get()) * i64::from(self.leading.get())
            / i64::from(self.face_size.get().max(1));
        let leading = ratio.clamp(0, i64::from(Points::LONGEST.get())) as i32;
        Points(leading.max(self.title_size.get()))
    }

    /// Applies what a `grid` block overrode, leaving the rest of the theme alone.
    pub fn with_grid_overrides(
        mut self,
        unit: Option<i32>,
        cell: Option<(i32, i32)>,
        gutter: Option<i32>,
        rhythm: Option<i32>,
        face: Option<(String, i32)>,
    ) -> Self {
        if let Some(unit) = unit {
            self.grid.unit = Points(unit);
        }
        if let Some((width, height)) = cell {
            self.grid.cell_width = Units(width);
            self.grid.cell_height = Units(height);
        }
        if let Some(gutter) = gutter {
            self.grid.gutter = Units(gutter);
        }
        if let Some(rhythm) = rhythm {
            self.grid.rhythm = Units(rhythm);
        }
        if let Some((family, size)) = face {
            self.face_family = family;
            // The leading, the size an edge label is set at and the size the diagram's name is
            // set at follow the type size, so a source that asks for larger type does not get it
            // set on the house's leading.
            let scale = |length: Points| {
                Points(length.get() * size / self.face_size.get().max(1))
            };
            self.leading = scale(self.leading);
            self.label_size = scale(self.label_size);
            self.title_size = scale(self.title_size);
            self.face_size = Points(size);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_square_corner_reaches_into_no_run_and_a_bare_one_reaches_the_whole_of_it() {
        use super::Tightness;
        use quad_geom::Units;
        let room = Units(9);
        assert_eq!(Tightness::SQUARE.reach(room), Units::ZERO);
        assert_eq!(Tightness::BARE.reach(room), room);
        assert_eq!(Tightness::from_share(50).expect("a share").reach(Units(10)), Units(5));
    }

    /// A run long enough that the share's hundredfold leaves i32 is still a reach on the run,
    /// rather than a wrapped one that puts a curve somewhere the route never went.
    #[test]
    fn a_run_too_long_for_the_share_to_multiply_still_reaches_no_further_than_the_run() {
        use super::Tightness;
        use quad_geom::Units;
        let room = Units(i32::MAX);
        assert_eq!(Tightness::BARE.reach(room), room);
        assert!(Tightness::from_share(50).expect("a share").reach(room) <= room);
    }

    use super::*;

    #[test]
    fn the_diagram_name_is_set_larger_than_the_words_in_a_box() {
        let theme = Theme::default();
        assert!(
            theme.title_size > theme.face_size,
            "a name at the size of a box's words reads as another box's label",
        );
    }

    #[test]
    fn an_unnamed_role_draws_like_everything_else() {
        let theme = Theme::default();
        assert_eq!(theme.ink("no-such-role"), &theme.default_ink);
    }

    #[test]
    fn a_named_role_carries_its_own_ink() {
        let theme = Theme::default();
        assert_ne!(theme.ink("error"), &theme.default_ink);
    }

    #[test]
    fn a_grid_block_overrides_only_what_it_names() {
        let theme = Theme::default().with_grid_overrides(None, None, Some(5), None, None);
        assert_eq!(theme.grid.gutter, Units(5));
        assert_eq!(theme.grid.cell_width, Grid::default().cell_width, "the rest is inherited");
        assert_eq!(theme.face_family, Theme::default().face_family);
    }

    #[test]
    fn overriding_the_whole_grid_takes_every_value() {
        let theme = Theme::default().with_grid_overrides(
            Some(4000),
            Some((30, 10)),
            Some(2),
            Some(6),
            Some(("Inter".into(), 11000)),
        );
        assert_eq!(theme.grid.unit, Points::from_pt(4));
        assert_eq!(theme.grid.cell_width, Units(30));
        assert_eq!(theme.grid.column_pitch(), Units(32));
        assert_eq!(theme.face_family, "Inter");
        assert_eq!(theme.face_size, Points::from_pt(11));
    }
}
