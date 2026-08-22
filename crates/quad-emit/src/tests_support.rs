//! Compiles a source for the backend tests, which need geometry rather than a whole compiler.

use crate::backend::{Backend, Target};
use quad_invariant::{verify, Verified};
use quad_model::RoleMap;
use quad_theme::{FixedMetrics, Metrics, Theme};

pub fn compile(source: &str) -> (Verified, RoleMap) {
    let ast = quad_syntax::parse(source).expect("parses");
    let resolved = quad_model::resolve(&ast).expect("resolves");
    let sized = quad_layout::measure(resolved.document, &Theme::default(), &FixedMetrics::new())
        .expect("measures");
    let ranked = quad_layout::layer(sized).expect("layers");
    let placed = quad_layout::place(ranked).expect("places");
    let layout = quad_layout::route(placed).expect("routes");
    (verify(layout).expect("verifies"), resolved.roles)
}

/// One backend's output for one source, with the face that needs no font file.
pub fn emit(backend: &dyn Backend, source: &str) -> Vec<u8> {
    let (verified, roles) = compile(source);
    let face = FixedMetrics::new();
    backend.emit(&Target {
        verified: &verified,
        roles: &roles,
        theme: &Theme::default(),
        face_identity: &face.identity(),
        face: face.embeddable(),
    })
}

/// The same, for a backend that writes text.
pub fn text_of(backend: &dyn Backend, source: &str) -> String {
    String::from_utf8(emit(backend, source)).expect("a text backend writes UTF-8")
}
