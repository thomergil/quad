//! The modular grid of section 4.1, and the flow axes of section 4.4.

use crate::scalar::{Points, Ranks, Tracks, Units};

/// The five numbers that fix a diagram's proportions, declared once (section 4.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grid {
    /// The base unit. Every output coordinate is a whole multiple of it.
    pub unit: Points,
    /// Cell width, in units.
    pub cell_width: Units,
    /// Cell height, in units.
    pub cell_height: Units,
    /// The horizontal gutter, `g`.
    pub gutter: Units,
    /// The vertical gutter, `v`, which section 5.3 spells `rhythm`.
    pub rhythm: Units,
}

impl Default for Grid {
    /// The defaults of section 4.1: `u = 4pt`, a `24u x 8u` cell, `g = 6u`, `v = 8u`.
    fn default() -> Self {
        Self {
            unit: Points::from_pt(4),
            cell_width: Units(24),
            cell_height: Units(8),
            gutter: Units(6),
            rhythm: Units(8),
        }
    }
}

impl Grid {
    /// `p = w + g`.
    pub fn column_pitch(&self) -> Units {
        self.cell_width + self.gutter
    }

    /// `q = h + v`.
    pub fn row_pitch(&self) -> Units {
        self.cell_height + self.rhythm
    }

    /// Converts a grid measurement to an output length. The only place lengths appear.
    pub fn to_points(&self, u: Units) -> Points {
        Points(u.get() * self.unit.get())
    }
}

/// Which way ranks progress (section 5.4's `flow`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Direction {
    #[default]
    Down,
    Right,
    Up,
    Left,
}

impl Direction {
    /// True where ranks progress along the page's vertical axis.
    pub fn is_vertical(self) -> bool {
        matches!(self, Direction::Down | Direction::Up)
    }

    /// True where the last rank is drawn nearest the origin.
    pub fn is_reversed(self) -> bool {
        matches!(self, Direction::Up | Direction::Left)
    }
}

/// The flow direction, and the one place it is allowed to matter.
///
/// Every stage upstream of emission works in `along` and `across` rather than in x and y, so a
/// placement rule is written once and holds for all four directions. Section 5.4 lets a group
/// carry its own `flow`, so this is a value rather than a global.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Flow(pub Direction);

impl Flow {
    /// The pitch of one rank: `q` where the flow runs down or up, `p` where left or right (I4).
    pub fn along_pitch(self, grid: &Grid) -> Units {
        if self.0.is_vertical() {
            grid.row_pitch()
        } else {
            grid.column_pitch()
        }
    }

    /// The pitch of one track, the axis a rank's members are spread across.
    pub fn across_pitch(self, grid: &Grid) -> Units {
        if self.0.is_vertical() {
            grid.column_pitch()
        } else {
            grid.row_pitch()
        }
    }

    /// The gap between consecutive ranks.
    pub fn along_gap(self, grid: &Grid) -> Units {
        if self.0.is_vertical() {
            grid.rhythm
        } else {
            grid.gutter
        }
    }

    /// The gap between consecutive tracks.
    /// The clearance a group's rule stands off its members by, on each page axis.
    ///
    /// Half the gap the rule sits in, less the unit that keeps two of them apart: half of it
    /// exactly puts two regions a gap apart on one line, and the two then read as one region with
    /// a line across it rather than as two, with no room between them for an arrow to be drawn.
    ///
    /// The terminal backend takes its character cell from this, so a rule is one cell clear of
    /// what it holds however the grid is set and the two never collapse into one row.
    pub fn clearance(self, grid: &Grid) -> (Units, Units) {
        // Two units: enough air to read the rule as the region's own, and little enough that the
        // gap it sits in still holds an arrow between two regions — at half the gap the two rules
        // ate it and the arrow between them was a head with no line.
        let clear = |gap: Units| Units(gap.get().min(4) / 2).max(Units(1));
        let (across, along) = (clear(self.across_gap(grid)), clear(self.along_gap(grid)));
        if self.0.is_vertical() {
            (across, along)
        } else {
            (along, across)
        }
    }

    pub fn across_gap(self, grid: &Grid) -> Units {
        if self.0.is_vertical() {
            grid.gutter
        } else {
            grid.rhythm
        }
    }

    /// The size of a footprint spanning `along` ranks: `m*pitch - gap` (section 4.1).
    pub fn along_size(self, grid: &Grid, span: Ranks) -> Units {
        self.along_pitch(grid) * span.get() - self.along_gap(grid)
    }

    /// The size of a footprint spanning `across` tracks: `k*pitch - gap` (section 4.1).
    pub fn across_size(self, grid: &Grid, span: Tracks) -> Units {
        self.across_pitch(grid) * span.get() - self.across_gap(grid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_grid_matches_the_document() {
        let g = Grid::default();
        assert_eq!(g.column_pitch(), Units(30));
        assert_eq!(g.row_pitch(), Units(16));
    }

    #[test]
    fn a_span_leaves_exactly_one_gutter_between_neighbours() {
        let g = Grid::default();
        let f = Flow(Direction::Down);
        // Two single-track footprints one pitch apart leave exactly `g` between them (I3).
        let first_right = f.across_size(&g, Tracks(1));
        let second_left = f.across_pitch(&g);
        assert_eq!(second_left - first_right, g.gutter);
    }

    #[test]
    fn flow_swaps_the_axes_without_changing_the_grid() {
        let g = Grid::default();
        let down = Flow(Direction::Down);
        let right = Flow(Direction::Right);
        assert_eq!(down.along_pitch(&g), right.across_pitch(&g));
        assert_eq!(down.across_pitch(&g), right.along_pitch(&g));
        assert_eq!(down.along_gap(&g), right.across_gap(&g));
    }

    #[test]
    fn units_become_points_by_whole_multiplication() {
        let g = Grid::default();
        assert_eq!(g.to_points(Units(3)), Points::from_pt(12));
    }
}
