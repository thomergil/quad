//! The resolved diagram.
//!
//! Every name is bound here and every conflict that needs no geometry is found here, so the
//! layout stages downstream never handle a name or a span lookup.

mod conflict;
mod document;
mod geometry;
mod outline;
mod path;
mod resolve;
mod turn;

pub use conflict::{Conflict, ConflictKind, Violation};
pub use document::*;
pub use geometry::*;
pub use outline::{creases, Outline};
pub use path::{span, Path, Step};
pub use resolve::resolve;
pub use turn::Turn;

/// Re-exported so a stage can name these without depending on the syntax crate.
pub use quad_syntax::{Arrow, Shape, SideChoice, Span};
