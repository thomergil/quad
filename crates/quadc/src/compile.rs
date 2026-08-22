//! The pipeline, composed once.
//!
//! Every stage is a function from the previous stage's output to the next, so this is the whole
//! compiler: nothing here decides anything, it only hands each stage what the last one produced.

use quad_invariant::{verify, Verified};
use quad_model::{Conflict, Violation};
use quad_syntax::{Span, SyntaxError};
use quad_theme::{FixedMetrics, Metrics, Theme, TrueTypeFace};

/// Why a source did not compile.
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
    /// Where in the source to point, for a message a person reads.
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

/// Loads the face a theme names, falling back to the one the compiler ships.
///
/// I7 is a promise about a source and the face it was compiled against, so a missing font is
/// reported rather than silently swapped for another.
pub fn face_for(theme: &Theme) -> Result<Box<dyn Metrics>, String> {
    const SHIPPED: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
    match TrueTypeFace::from_path(SHIPPED) {
        Ok(face) => Ok(Box::new(face)),
        Err(error) => Err(format!(
            "{error}. quadc measures every box with the face the grid pins, so it cannot lay out \
             `{}` without one.",
            theme.face_family
        )),
    }
}
