//! The `quadc` command.

use quad_theme::Theme;
use quadc::{compile_with, face_for, Error};
use std::io::Write;
use std::process::ExitCode;

const USAGE: &str = "\
quadc — compiles a .quad file into a diagram

  quadc build   <file.quad> [-f <format>] [-o <out>]  write the diagram
  quadc fmt     <file.quad> [-o <out>]                the file in its canonical form
  quadc lint    <file.quad>                           the counts worth reducing
  quadc suggest <file.quad>                           a reordering that crosses fewer edges
  quadc why     <file.quad> <node>                    why that node sits where it does

Any command takes --theme <file.toml>: the grid, the face and the ink every diagram in a
project is drawn with. Without one the built-in house theme is used.

Formats: svg, pdf, tikz, text, json. The default is svg.
";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(output) => {
            // A PDF carries a font, so what a command produces is bytes and they go out as they
            // are rather than through a string.
            let _ = std::io::stdout().write_all(&output);
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<Vec<u8>, String> {
    // `--theme` may be written anywhere, so it is taken out before the command is read and the
    // rest matches as though it were never there.
    let (theme, rest) = take_theme(arguments)?;
    let words: Vec<&str> = rest.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] | ["-h"] | ["--help"] => Ok(USAGE.as_bytes().to_vec()),
        ["build", path] => build(path, "svg", None, &theme),
        ["build", path, "-o", out] => build(path, "svg", Some(out), &theme),
        ["build", path, "-f", format] => build(path, format, None, &theme),
        ["build", path, "-f", format, "-o", out] => build(path, format, Some(out), &theme),
        ["fmt", path] => fmt(path, None),
        ["fmt", path, "-o", out] => fmt(path, Some(out)),
        ["lint", path] => lint(path, &theme),
        ["suggest", path] => advise(path, &theme),
        ["why", path, node] => why(path, node, &theme),
        [other, ..] => Err(format!("`{other}` is not a quadc command.\n\n{USAGE}")),
    }
}

/// Reads the theme a `--theme <file>` names, and hands back the arguments without it.
///
/// A theme is edited by a person, so a bad one says which key in which table was wrong rather
/// than which line of the reader gave up.
fn take_theme(arguments: &[String]) -> Result<(Theme, Vec<String>), String> {
    let mut rest = Vec::with_capacity(arguments.len());
    let mut theme = None;
    let mut waiting = false;
    for argument in arguments {
        if waiting {
            theme = Some(argument.clone());
            waiting = false;
        } else if argument == "--theme" {
            waiting = true;
        } else {
            rest.push(argument.clone());
        }
    }
    if waiting {
        return Err("--theme needs the file to read the theme from.".to_string());
    }
    let Some(path) = theme else { return Ok((Theme::default(), rest)) };
    let text = read(&path)?;
    let theme = Theme::from_toml(&text).map_err(|error| format!("{path}: {error}"))?;
    Ok((theme, rest))
}

/// Reads a source, or says which file and why not.
fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{path} could not be read: {error}"))
}

fn compile(
    path: &str,
    theme: &Theme,
) -> Result<(quad_invariant::Verified, quad_model::RoleMap, String), String> {
    let source = read(path)?;
    let face = face_for(theme)?;
    let identity = face.identity();

    let ast = quad_syntax::parse(&source).map_err(|e| report(path, &source, &Error::Syntax(e)))?;
    let roles = quad_model::resolve(&ast)
        .map_err(|e| report(path, &source, &Error::Conflict(e)))?
        .roles;
    let verified = compile_with(&source, theme, face.as_ref())
        .map_err(|error| report(path, &source, &error))?;
    Ok((verified, roles, identity))
}

fn build(
    path: &str,
    format: &str,
    out: Option<&str>,
    theme: &Theme,
) -> Result<Vec<u8>, String> {
    let backend = quad_emit::by_name(format).ok_or_else(|| {
        let known: Vec<&str> = quad_emit::all().iter().map(|b| b.name()).collect();
        format!("`{format}` is not a format quadc writes. It writes: {}.", known.join(", "))
    })?;
    let face = face_for(theme)?;
    let (verified, roles, identity) = compile(path, theme)?;
    let drawing = backend.emit(&quad_emit::Target {
        verified: &verified,
        roles: &roles,
        theme,
        face_identity: &identity,
        face: face.embeddable(),
    });
    match out {
        Some(out) => {
            std::fs::write(out, &drawing)
                .map_err(|error| format!("{out} could not be written: {error}"))?;
            Ok(format!("wrote {out}\n").into_bytes())
        }
        None => Ok(drawing),
    }
}

/// Rewrites a file in canonical form, to a file or to the terminal.
fn fmt(path: &str, out: Option<&str>) -> Result<Vec<u8>, String> {
    let source = read(path)?;
    let ast = quad_syntax::parse(&source).map_err(|e| report(path, &source, &Error::Syntax(e)))?;
    let formatted = quad_syntax::format(&ast);
    match out {
        Some(out) => {
            std::fs::write(out, &formatted)
                .map_err(|error| format!("{out} could not be written: {error}"))?;
            Ok(format!("wrote {out}\n").into_bytes())
        }
        None => Ok(formatted.into_bytes()),
    }
}

/// Prints the reordering that would cross fewer edges. Section 6.3 has the machine propose and
/// the file decide, so this writes nothing.
fn advise(path: &str, theme: &Theme) -> Result<Vec<u8>, String> {
    let source = read(path)?;
    let face = face_for(theme)?;
    let found = quadc::suggest(&source, theme, face.as_ref())
        .map_err(|error| report(path, &source, &error))?;
    Ok(found.report(path, &source).into_bytes())
}

/// The counts worth reducing (section 5.6), each one a thing the author can act on.
fn lint(path: &str, theme: &Theme) -> Result<Vec<u8>, String> {
    let (verified, roles, _) = compile(path, theme)?;
    let layout = verified.layout();
    let metrics = &layout.metrics;
    // A role with one member is usually a nudge wearing a role's clothes. Counted here rather
    // than in the layout, which is never handed the roles.
    let lonely_roles = roles
        .roles
        .iter()
        .filter(|role| role.nodes.len() + role.edges.len() + role.groups.len() == 1)
        .count();
    let mut out = String::new();
    for (name, count) in [
        ("crossings", metrics.crossings),
        ("pairs of runs on one line", metrics.shared_runs),
        ("bends", metrics.bends),
        ("bends in an aligned path", metrics.bent_aligned_edges),
        ("size classes", metrics.size_classes),
        ("uneven ranks", metrics.uneven_ranks),
        ("unreachable nodes", metrics.unreachable_nodes),
        ("edges past the next rank", metrics.long_edges),
        ("roles with one member", lonely_roles),
    ] {
        out.push_str(&format!("{name:<27}{count}\n"));
    }
    Ok(out.into_bytes())
}

fn why(path: &str, wanted: &str, theme: &Theme) -> Result<Vec<u8>, String> {
    let source = read(path)?;
    let ast = quad_syntax::parse(&source).map_err(|e| report(path, &source, &Error::Syntax(e)))?;
    let resolved =
        quad_model::resolve(&ast).map_err(|e| report(path, &source, &Error::Conflict(e)))?;
    let document = &resolved.document;
    let index = match document.node_ids().find(|id| document.node(*id).name == wanted) {
        Some(index) => index,
        // A name the file declares is not a name the file does not have. `why` reports where a
        // box sits, so anything else is answered by saying what it is.
        None => {
            let is = if document.groups.iter().any(|group| group.name == wanted) {
                Some("a group")
            } else if document.lanes.iter().any(|lane| lane.name == wanted) {
                Some("a lane")
            } else if document.edges.iter().any(|edge| edge.name.as_deref() == Some(wanted)) {
                Some("an arrow")
            } else if document.kinds.iter().any(|kind| kind.name == wanted) {
                Some("a kind")
            } else {
                None
            };
            return Err(match is {
                Some(is) => format!("`{wanted}` is {is}; `why` says where a box sits"),
                None => format!("nothing in {path} is called `{wanted}`"),
            });
        }
    };

    let (verified, ..) = compile(path, theme)?;
    let layout = verified.layout();
    let node = layout.node(index);
    let reason = |what: &Option<quad_model::Reason>| match what {
        Some(reason) => {
            let (line, column) = reason.span.line_column(&source);
            format!("`{}` at line {line}, column {column}", reason.statement)
        }
        None => "the graph, and source order".to_string(),
    };
    Ok(format!(
        "{wanted}\n  rank  {}  from {}\n  track {}  from {}\n  spans {} track(s)\n",
        node.rect.rank.get(),
        reason(&layout.provenance.rank[index.index()]),
        node.rect.track.get(),
        reason(&layout.provenance.track[index.index()]),
        node.rect.track_span.get(),
    )
    .into_bytes())
}

/// A diagnostic pointing at the statements that caused it.
fn report(path: &str, source: &str, error: &Error) -> String {
    let mut out = format!("{path}: {error}\n");
    for span in error.spans() {
        let (line, column) = span.line_column(source);
        let text = source.lines().nth(line - 1).unwrap_or("");
        out.push_str(&format!("  {line:>4} | {text}\n"));
        out.push_str(&format!("       | {}^\n", " ".repeat(column - 1)));
    }
    out
}
