//! The layout pipeline: measure, layer, place, route.
//!
//! Each stage is a function from the previous stage's output to the next, and the types are
//! distinct, so a stage cannot read a decision that has not been taken yet.


mod layer;
mod measure;
mod place;
mod route;

pub use layer::{layer, Ranked};
pub use measure::{measure, Sized};
pub use place::{place, Placed};
pub use route::route;
