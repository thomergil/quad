//! The quad coordinate model.
//!
//! This crate knows about grids, axes and whole-unit coordinates. It knows nothing about
//! diagrams, files or output formats, so the types below cannot be bent by a layout concern.
//! Section numbers in the documentation refer to `DESIGN.md`.

mod grid;
mod port;
mod scalar;
mod space;

pub use grid::{Direction, Flow, Grid};
pub use port::{slot_offsets, slots_fit};
pub use scalar::{isqrt, Points, Ranks, Tracks, Units, LARGEST_ROOT};
pub use space::{AxisExtent, AxisRect, PagePoint, PageRect, Side};
