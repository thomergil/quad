//! The pipeline, composed once.
//!
//! Every stage is a function from the previous stage's output to the next, so this is the whole
//! compiler: nothing here decides anything, it only hands each stage what the last one produced.

use quad_invariant::{verify, Verified};
use quad_model::{Conflict, Violation};
use quad_syntax::{Span, SyntaxError};
use quad_theme::{FixedMetrics, Metrics, Theme};

/// The reason a source did not compile.
///
/// The three cases are kept apart because they mean different things to the person reading them:
/// a syntax error and a conflict are the source's, and a violation is this compiler's.
#[derive(Debug)]
pub enum Error {
    /// The source says something the grammar does not allow.
    Syntax(SyntaxError),
    /// Two statements that cannot both hold (I8).
    Conflict(Conflict),
    /// A failed invariant, which is a bug in quadc rather than in the source.
    Violation(Violation),
}

impl Error {
    /// The place in the source to point, for a message a person reads.
    pub fn spans(&self) -> Vec<Span> {
        match self {
            Error::Syntax(e) => vec![e.span],
            Error::Conflict(c) if c.first == c.second => vec![c.first],
            Error::Conflict(c) => vec![c.first, c.second],
            Error::Violation(_) => Vec::new(),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Syntax(e) => f.write_str(&e.message),
            Error::Conflict(c) => write!(f, "{}", c.kind),
            Error::Violation(v) => write!(f, "{v}"),
        }
    }
}

impl From<SyntaxError> for Error {
    fn from(error: SyntaxError) -> Self {
        Error::Syntax(error)
    }
}

impl From<Conflict> for Error {
    fn from(error: Conflict) -> Self {
        Error::Conflict(error)
    }
}

impl From<Violation> for Error {
    fn from(error: Violation) -> Self {
        Error::Violation(error)
    }
}

/// Compiles a source against the default theme and a face that needs no font file.
pub fn compile(source: &str) -> Result<Verified, Error> {
    compile_with(source, &Theme::default(), &FixedMetrics::new())
}

/// Compiles a source against a theme and a face.
///
/// The `grid` block overrides the theme it was handed rather than replacing it, so a file that
/// says nothing about the grid inherits the house one (section 5.3).
pub fn compile_with(source: &str, theme: &Theme, face: &dyn Metrics) -> Result<Verified, Error> {
    let ast = quad_syntax::parse(source)?;
    let theme = match &ast.grid {
        Some(grid) => theme.clone().with_grid_overrides(
            grid.unit,
            grid.cell,
            grid.gutter,
            grid.rhythm,
            grid.face.clone(),
        ),
        None => theme.clone(),
    };

    let resolved = quad_model::resolve(&ast)?;
    let sized = quad_layout::measure(resolved.document, &theme, face)?;
    let ranked = quad_layout::layer(sized)?;
    let placed = quad_layout::place(ranked)?;
    let layout = quad_layout::route(placed)?;
    Ok(verify(layout)?)
}

/// The face a theme names, which is the one the compiler carries.
///
/// quadc ships a single face and measures with its bytes rather than with a file found on the
/// machine, because I7 promises the same source and grid give the same output everywhere and a
/// font read from the machine makes the machine part of the input. A theme naming any other
/// family is refused here rather than measured with this one: silently drawing `Inter` in DejaVu
/// is the swap that promise exists to prevent.
pub fn face_for(theme: &Theme) -> Result<Box<dyn Metrics>, String> {
    if theme.face_family != quad_theme::SHIPPED_FAMILY {
        return Err(format!(
            "this build of quadc measures with `{}` and carries no other face, so it cannot lay \
             out `{}`. Name `{}` in the theme or in the `grid` block.",
            quad_theme::SHIPPED_FAMILY,
            theme.face_family,
            quad_theme::SHIPPED_FAMILY,
        ));
    }
    Ok(Box::new(quad_theme::shipped()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use quad_geom::Points;

    /// The face is in the binary, so this holds on a machine with no fonts installed at all.
    #[test]
    fn the_default_theme_measures_without_reading_a_font_file() {
        let face = face_for(&Theme::default()).expect("the shipped face is carried");
        assert!(face.shape("Receive order", Points::from_pt(9)).width > Points(0));
    }

    /// The identity travels into every drawing quadc emits, and a path would make one machine's
    /// output differ from another's over nothing.
    #[test]
    fn the_face_is_identified_by_its_family_and_not_by_a_path() {
        let face = face_for(&Theme::default()).expect("the shipped face is carried");
        let identity = face.identity();
        assert!(identity.starts_with(quad_theme::SHIPPED_FAMILY), "{identity}");
        assert!(!identity.contains('/'), "{identity}");
    }

    /// Measuring `Inter` in DejaVu would draw a diagram nobody asked for, so it is a refusal.
    #[test]
    fn a_theme_naming_a_face_this_build_does_not_carry_is_refused() {
        let mut theme = Theme::default();
        theme.face_family = "Inter".into();
        let Err(error) = face_for(&theme) else { panic!("a face it does not carry is refused") };
        assert!(error.contains("Inter"), "{error}");
        assert!(error.contains(quad_theme::SHIPPED_FAMILY), "{error}");
    }
}
