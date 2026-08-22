//! The house typography and role map, and the faces that measure text.
//!
//! Section 5.3 puts the grid in the theme rather than in the file: the same unit, cell, gutter
//! and face hold across every diagram in a project, and a `grid` block overrides them for the
//! one diagram that needs its own proportions.

mod colour;
mod file;
mod metrics;
mod theme;
mod truetype;

pub use colour::{Colour, NotAColour};
pub use file::ThemeError;
pub use metrics::{Embeddable, to_units, FixedMetrics, Metrics, ShapedRun};
pub use theme::{Chrome, Ink, LoopStyle, Theme};
pub use truetype::{shipped, FaceError, TrueTypeFace, SHIPPED_FAMILY};
