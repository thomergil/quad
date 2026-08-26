//! The compiler's contract, checked on finished geometry.
//!
//! This crate depends on the model and the coordinate types, never on the layout that produced
//! them. A checker that shares a helper with its subject cannot fail: ask the placer and the
//! checker the same "is this gap right" function and a bug in that function hides in both. Every
//! check here reads the finished numbers and works them out again from the grid.
//!
//! `verify` runs the registry, and so do the property tests. Adding an invariant is one file and
//! it lands in the compiler and the suite together.

use quad_model::{Layout, Violation};

mod groups;
mod title_band;
mod ink;
mod lanes;
mod ports;
mod shape;
mod straight;

/// An invariant that can be judged from one finished diagram.
pub trait Invariant: Sync {
    /// The invariant's number in `DESIGN.md`.
    fn id(&self) -> &'static str;

    fn check(&self, layout: &Layout) -> Result<(), Violation>;
}

/// An invariant that compares two runs, because no single diagram can show it.
pub trait DifferentialInvariant: Sync {
    fn id(&self) -> &'static str;

    fn check(&self, first: &Layout, second: &Layout) -> Result<(), Violation>;
}

/// Every invariant judged from one diagram, in the order `DESIGN.md` numbers them.
pub fn all() -> &'static [&'static dyn Invariant] {
    &[
        &shape::Grid,
        &shape::UniformSize,
        &shape::ConstantGutters,
        &shape::Rhythm,
        &straight::Straightness,
        &ports::Ports,
        &lanes::Lanes,
        &groups::Groups,
        &title_band::TitleBand,
    ]
}

/// The invariants that compare two runs of the compiler.
pub fn differential() -> &'static [&'static dyn DifferentialInvariant] {
    &[&ink::InkIsNotGeometry]
}

/// Geometry that has passed every invariant.
///
/// The field is private and the only constructor is [`verify`], so a backend taking a
/// `&Verified` cannot be handed geometry nobody checked.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Verified(Layout);

impl Verified {
    pub fn layout(&self) -> &Layout {
        &self.0
    }

    pub fn into_layout(self) -> Layout {
        self.0
    }
}

/// Runs every invariant, and hands back geometry a backend will accept.
pub fn verify(layout: Layout) -> Result<Verified, Violation> {
    for invariant in all() {
        invariant.check(&layout)?;
    }
    Ok(Verified(layout))
}

#[cfg(test)]
mod fixture;
