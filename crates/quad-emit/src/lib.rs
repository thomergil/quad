//! The backends.
//!
//! This crate is handed finished, verified geometry and nothing that made it, so a backend
//! cannot reach into layout and the formats cannot drift apart.

mod backend;
mod json;
mod pdf;
mod scene;
mod svg;
mod text;
mod tikz;

#[cfg(test)]
mod tests_support;

pub use backend::{Backend, Target};
pub use json::Json;
pub use pdf::Pdf;
pub use scene::{arrow_heads, caption, edge_label, walk, Painted, Painter};
pub use svg::Svg;
pub use text::Text;
pub use tikz::Tikz;

/// Every backend quadc can write, in the order `quadc --help` lists them.
pub fn all() -> Vec<Box<dyn Backend>> {
    vec![Box::new(Svg), Box::new(Pdf), Box::new(Tikz), Box::new(Text), Box::new(Json)]
}

/// The backend a name asks for.
pub fn by_name(name: &str) -> Option<Box<dyn Backend>> {
    all().into_iter().find(|b| b.name() == name)
}
