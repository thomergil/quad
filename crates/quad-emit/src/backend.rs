//! One trait, and what every backend is handed.

use quad_invariant::Verified;
use quad_model::RoleMap;
use quad_theme::{Embeddable, Theme};

/// Everything a backend needs to draw one diagram.
///
/// The geometry arrives as [`Verified`], which only `verify` can construct, so a backend cannot
/// be handed a diagram nobody checked, and nothing here can move what `verify` passed. The theme
/// still decides how a line between two of those points is drawn — `style.corners` eases a
/// corner into a curve — so it has to be the theme the layout was built against.
pub struct Target<'a> {
    pub verified: &'a Verified,
    pub roles: &'a RoleMap,
    pub theme: &'a Theme,
    /// The face the geometry was measured with, written into the output for I7.
    pub face_identity: &'a str,
    /// The face itself, where the one that measured can be handed on. Section 8.2 lets a backend
    /// paint text only with the face that measured it, so one that carries its own copy of the
    /// text — a PDF does — embeds these bytes rather than naming a font and hoping.
    pub face: Option<Embeddable<'a>>,
}

/// A format quad can write.
///
/// Every backend receives the same integer coordinates and writes them out, so two backends
/// cannot disagree about where anything is.
pub trait Backend {
    fn name(&self) -> &'static str;
    fn extension(&self) -> &'static str;

    /// The file, as the bytes it is written as. A PDF carries a font, so the output of a backend
    /// is bytes rather than text, and the ones that write text hand back its UTF-8.
    fn emit(&self, target: &Target<'_>) -> Vec<u8>;
}
