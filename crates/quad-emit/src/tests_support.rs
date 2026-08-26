//! Compiles a source for the backend tests, which need geometry rather than a whole compiler.

use crate::backend::{Backend, Target};
use quad_invariant::{verify, Verified};
use quad_model::RoleMap;
use quad_theme::{FixedMetrics, Metrics, Style, Theme, Tightness};

pub fn compile(source: &str) -> (Verified, RoleMap) {
    compile_with(source, &Theme::default())
}

/// The same, laid out in the theme handed in.
///
/// The style reaches layout: routing reads `loops` to decide whether a self-loop is drawn on a
/// circle, and label placement reads `corners`. A backend test that drew in one theme over a
/// layout built in another would be reading geometry the compiler never produces.
pub fn compile_with(source: &str, theme: &Theme) -> (Verified, RoleMap) {
    let ast = quad_syntax::parse(source).expect("parses");
    let resolved = quad_model::resolve(&ast).expect("resolves");
    let sized = quad_layout::measure(resolved.document, theme, &FixedMetrics::new())
        .expect("measures");
    let ranked = quad_layout::layer(sized).expect("layers");
    let placed = quad_layout::place(ranked).expect("places");
    let layout = quad_layout::route(placed).expect("routes");
    (verify(layout).expect("verifies"), resolved.roles)
}

/// One backend's output for one source, drawn in the theme handed in.
pub fn emit_with(backend: &dyn Backend, source: &str, theme: &Theme) -> Vec<u8> {
    let (verified, roles) = compile_with(source, theme);
    let face = FixedMetrics::new();
    backend.emit(&Target {
        verified: &verified,
        roles: &roles,
        theme,
        face_identity: &face.identity(),
        face: face.embeddable(),
    })
}

/// One backend's output for one source, with the face that needs no font file.
pub fn emit(backend: &dyn Backend, source: &str) -> Vec<u8> {
    emit_with(backend, source, &Theme::default())
}

/// The same, for a backend that writes text.
pub fn text_of(backend: &dyn Backend, source: &str) -> String {
    String::from_utf8(emit(backend, source)).expect("a text backend writes UTF-8")
}

/// The same, in a theme that eases every corner as far as it goes.
pub fn eased_text_of(backend: &dyn Backend, source: &str) -> String {
    String::from_utf8(emit_with(backend, source, &eased()))
        .expect("a text backend writes UTF-8")
}

/// A theme that draws a self-loop on a circle rather than as three corners.
pub fn round() -> Theme {
    Theme {
        style: Style { loops: quad_theme::LoopStyle::Round, ..Theme::default().style },
        ..Theme::default()
    }
}

/// A theme that keeps none of a corner, so every route that turns is drawn as a curve.
pub fn eased() -> Theme {
    Theme {
        style: Style { corners: Tightness::BARE, ..Theme::default().style },
        ..Theme::default()
    }
}
