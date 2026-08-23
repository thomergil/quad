//! Axis-relative footprints, and the single conversion into page coordinates.

use crate::grid::{Direction, Flow, Grid};
use crate::scalar::{Ranks, Tracks, Units};

/// A footprint in axis space: where it starts and how far it spans on each axis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AxisRect {
    pub rank: Ranks,
    pub rank_span: Ranks,
    pub track: Tracks,
    pub track_span: Tracks,
}

impl AxisRect {
    /// One rank by one track, the footprint of an unpromoted node.
    pub fn cell(rank: Ranks, track: Tracks) -> Self {
        Self { rank, rank_span: Ranks(1), track, track_span: Tracks(1) }
    }

    pub fn rank_end(&self) -> Ranks {
        self.rank + self.rank_span
    }

    pub fn track_end(&self) -> Tracks {
        self.track + self.track_span
    }
}

/// The number of ranks and tracks the whole diagram occupies.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct AxisExtent {
    pub ranks: Ranks,
    pub tracks: Tracks,
}

/// A rectangle on the page, in whole grid units, with the origin at the top left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PageRect {
    pub x: Units,
    pub y: Units,
    pub width: Units,
    pub height: Units,
}

impl PageRect {
    pub fn right(&self) -> Units {
        self.x + self.width
    }

    pub fn bottom(&self) -> Units {
        self.y + self.height
    }

    pub fn centre_x(&self) -> Units {
        self.x + Units(self.width.get() / 2)
    }

    pub fn centre_y(&self) -> Units {
        self.y + Units(self.height.get() / 2)
    }

    /// The same rectangle moved by `by`, which is how a diagram's margin is applied.
    pub fn offset(&self, by: PagePoint) -> PageRect {
        PageRect { x: self.x + by.x, y: self.y + by.y, ..*self }
    }

    /// The same rectangle grown by `pad.x` on each side and `pad.y` on each end.
    ///
    /// One number per axis rather than one for all four, because the grid's two gaps differ: a
    /// rule that stood as far from a box across the flow as along it would not look square on a
    /// grid whose gutter and rhythm are not equal.
    pub fn grown_by(&self, pad: PagePoint) -> PageRect {
        PageRect {
            x: self.x - pad.x,
            y: self.y - pad.y,
            width: self.width + pad.x * 2,
            height: self.height + pad.y * 2,
        }
    }
}

/// A point on the page, in whole grid units.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub struct PagePoint {
    pub x: Units,
    pub y: Units,
}

impl PagePoint {
    pub const ORIGIN: PagePoint = PagePoint { x: Units::ZERO, y: Units::ZERO };

    pub fn offset(&self, by: PagePoint) -> PagePoint {
        PagePoint { x: self.x + by.x, y: self.y + by.y }
    }
}

/// The side of a footprint, named by the flow rather than by the compass.
///
/// Naming sides this way is what lets the port rules of section 4.3 be written once: a
/// self-loop leaves [`Side::Trailing`] and re-enters [`Side::Leading`] whichever way the
/// diagram flows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Side {
    /// The side ranks arrive from — north under `flow down`.
    Leading,
    /// The side successors leave by — south under `flow down`.
    Trailing,
    /// The low-track side — west under `flow down`.
    CrossStart,
    /// The high-track side — east under `flow down`.
    CrossEnd,
}

impl Side {
    /// The side an edge leaving towards `other` should use, given both sit on one axis.
    pub fn opposite(self) -> Side {
        match self {
            Side::Leading => Side::Trailing,
            Side::Trailing => Side::Leading,
            Side::CrossStart => Side::CrossEnd,
            Side::CrossEnd => Side::CrossStart,
        }
    }

    /// True where the side runs across the flow, so its length is a track measurement.
    pub fn runs_across_flow(self) -> bool {
        matches!(self, Side::Leading | Side::Trailing)
    }
}

impl Flow {
    /// Maps an axis-space footprint onto the page. The only place direction is allowed to
    /// matter, so every rule upstream is written once for all four flows.
    pub fn to_page(self, grid: &Grid, rect: AxisRect, extent: AxisExtent) -> PageRect {
        let along_size = self.along_size(grid, rect.rank_span);
        let across_size = self.across_size(grid, rect.track_span);
        let across_pos = self.across_pitch(grid) * rect.track.get();
        let along_pos = if self.0.is_reversed() {
            let from_far_end = extent.ranks - rect.rank_end();
            self.along_pitch(grid) * from_far_end.get()
        } else {
            self.along_pitch(grid) * rect.rank.get()
        };

        if self.0.is_vertical() {
            PageRect { x: across_pos, y: along_pos, width: across_size, height: along_size }
        } else {
            PageRect { x: along_pos, y: across_pos, width: along_size, height: across_size }
        }
    }

    /// The whole diagram's size on the page.
    pub fn page_size(self, grid: &Grid, extent: AxisExtent) -> (Units, Units) {
        let along = self.along_size(grid, extent.ranks);
        let across = self.across_size(grid, extent.tracks);
        if self.0.is_vertical() {
            (across, along)
        } else {
            (along, across)
        }
    }

    /// True where a side's port slots are spread along the page's x axis.
    ///
    /// A leading or trailing side runs across the flow, so its slots follow the cross axis; the
    /// other two run along the flow. Which page axis that is depends on the direction, which is
    /// why this is a fact about the coordinate model rather than a rule each caller works out.
    pub fn slots_run_along_x(self, side: Side) -> bool {
        if side.runs_across_flow() {
            self.0.is_vertical()
        } else {
            !self.0.is_vertical()
        }
    }

    /// The length of one side of a footprint, which is what its slots are spread over.
    pub fn side_length(self, page: PageRect, side: Side) -> Units {
        if self.slots_run_along_x(side) {
            page.width
        } else {
            page.height
        }
    }

    /// The centre of a side, on the axis its slots are spread along.
    pub fn side_centre(self, page: PageRect, side: Side) -> Units {
        if self.slots_run_along_x(side) {
            page.centre_x()
        } else {
            page.centre_y()
        }
    }

    /// The way a side faces on the page: `(dx, dy)`, one of the four unit directions.
    pub fn side_normal(self, side: Side) -> (i32, i32) {
        let toward_high_rank = match self.0 {
            Direction::Down => (0, 1),
            Direction::Up => (0, -1),
            Direction::Right => (1, 0),
            Direction::Left => (-1, 0),
        };
        let toward_high_track = if self.0.is_vertical() { (1, 0) } else { (0, 1) };
        match side {
            Side::Trailing => toward_high_rank,
            Side::Leading => (-toward_high_rank.0, -toward_high_rank.1),
            Side::CrossEnd => toward_high_track,
            Side::CrossStart => (-toward_high_track.0, -toward_high_track.1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extent() -> AxisExtent {
        AxisExtent { ranks: Ranks(3), tracks: Tracks(3) }
    }

    #[test]
    fn flow_down_puts_ranks_on_the_vertical_axis() {
        let g = Grid::default();
        let f = Flow(Direction::Down);
        let r = f.to_page(&g, AxisRect::cell(Ranks(1), Tracks(2)), extent());
        assert_eq!(r.x, Units(60)); // two column pitches
        assert_eq!(r.y, Units(16)); // one row pitch
        assert_eq!(r.width, Units(24));
        assert_eq!(r.height, Units(8));
    }

    #[test]
    fn flow_right_swaps_which_axis_carries_ranks() {
        let g = Grid::default();
        let f = Flow(Direction::Right);
        let r = f.to_page(&g, AxisRect::cell(Ranks(1), Tracks(2)), extent());
        assert_eq!(r.x, Units(30)); // one column pitch, because ranks run horizontally
        assert_eq!(r.y, Units(32)); // two row pitches
    }

    #[test]
    fn a_reversed_flow_mirrors_ranks_and_leaves_tracks_alone() {
        let g = Grid::default();
        let down = Flow(Direction::Down).to_page(&g, AxisRect::cell(Ranks(0), Tracks(1)), extent());
        let up = Flow(Direction::Up).to_page(&g, AxisRect::cell(Ranks(0), Tracks(1)), extent());
        assert_eq!(down.x, up.x);
        assert_eq!(down.y, Units(0));
        assert_eq!(up.y, Units(32)); // first rank drawn last
    }

    #[test]
    fn every_direction_keeps_the_same_page_size() {
        let g = Grid::default();
        let vertical = Flow(Direction::Down).page_size(&g, extent());
        assert_eq!(vertical, Flow(Direction::Up).page_size(&g, extent()));
        let horizontal = Flow(Direction::Right).page_size(&g, extent());
        assert_eq!(horizontal, Flow(Direction::Left).page_size(&g, extent()));
    }

    #[test]
    fn a_multi_track_footprint_absorbs_the_gutters_it_spans() {
        let g = Grid::default();
        let f = Flow(Direction::Down);
        let wide = f.to_page(
            &g,
            AxisRect { rank: Ranks(0), rank_span: Ranks(1), track: Tracks(0), track_span: Tracks(2) },
            extent(),
        );
        // 2p - g = 60 - 6, so the right edge still lands on a column grid line.
        assert_eq!(wide.width, Units(54));
        assert_eq!(wide.right() + g.gutter, f.across_pitch(&g) * 2);
    }

    #[test]
    fn side_normals_follow_the_flow() {
        assert_eq!(Flow(Direction::Down).side_normal(Side::Trailing), (0, 1));
        assert_eq!(Flow(Direction::Right).side_normal(Side::Trailing), (1, 0));
        assert_eq!(Flow(Direction::Up).side_normal(Side::Leading), (0, 1));
        assert_eq!(Flow(Direction::Down).side_normal(Side::CrossEnd), (1, 0));
    }
}
