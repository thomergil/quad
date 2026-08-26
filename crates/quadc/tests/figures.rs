//! The corpus figures, pinned.
//!
//! Sources from the corpus, between them covering lanes, roles, groups, `covers`, self-loops,
//! parallel edges and eased corners, each with the compiler's own SVG committed beside this
//! test, so a change that moves anything in them fails the suite.
//!
//! This also carries the half of I7 no in-process test can: the compiler is run again in a fresh
//! process and its bytes compared, so an emitter that leaked a timestamp, an address or an
//! environment variable into its output is caught.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Every pinned figure: what it is called, the source it draws, and the theme it is drawn
/// against where that is not the house one.
const FIGURES: &[(&str, &str, Option<&str>)] = & [
    ("01-swimlanes", "examples/08-lanes/03-three-lanes.quad", None),
    ("02-roles", "examples/09-roles/01-one-role.quad", None),
    ("03-two-straight-paths", "examples/11-worked/04-two-straight-paths.quad", None),
    ("04-alignment-without-a-path", "examples/11-worked/05-alignment-without-a-path.quad", None),
    ("05-covers", "examples/06-kinds/13-covers.quad", None),
    ("06-label-lines", "examples/01-shapes/03-two-lines.quad", None),
    ("07-two-directions", "examples/07-groups/08-group-flow-right.quad", None),
    ("08-group-to-group", "examples/07-groups/07-group-to-group.quad", None),
    ("09-self-loop", "examples/04-arrows/10-self-loop.quad", None),
    ("10-parallel-edges", "examples/04-arrows/09-parallel.quad", None),
    (
        "11-eased-corners",
        "examples/09-roles/09-eased-corners.quad",
        Some("examples/09-roles/eased.toml"),
    ),
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn snapshot(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/figures").join(format!("{name}.svg"))
}

/// Compiles one figure in a process of its own, the way a person would.
fn build(source: &Path, theme: Option<&str>) -> Vec<u8> {
    let mut args = vec!["build".to_string(), source.display().to_string()];
    if let Some(theme) = theme {
        args.push("--theme".into());
        args.push(repository().join(theme).display().to_string());
    }
    let output = Command::new(env!("CARGO_BIN_EXE_quadc"))
        .args(&args)
        .output()
        .unwrap_or_else(|error| panic!("quadc could not be run: {error}"));
    assert!(
        output.status.success(),
        "{} did not compile: {}",
        source.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

/// The command that writes one figure again, which the failure prints so nobody has to work it out.
fn rewrite(name: &str, source: &str, theme: Option<&str>) -> String {
    let against = theme.map_or(String::new(), |theme| format!(" --theme {theme}"));
    format!("quadc build {source}{against} -o crates/quadc/tests/figures/{name}.svg")
}

#[test]
fn every_figure_draws_what_it_is_committed_as() {
    for (name, source, theme) in FIGURES {
        let drawn = build(&repository().join(source), *theme);
        let again = rewrite(name, source, *theme);
        let expected = std::fs::read(snapshot(name)).unwrap_or_else(|error| {
            panic!("{name}.svg could not be read: {error}. Write it with `{again}`")
        });
        assert_eq!(
            String::from_utf8_lossy(&drawn),
            String::from_utf8_lossy(&expected),
            "figure {name} has moved. If the change is meant, write it again with `{again}`"
        );
    }
}

#[test]
fn a_second_process_writes_the_same_bytes() {
    // I7 in the form no in-process test can check: a fresh run of the whole program.
    for (name, source, theme) in FIGURES {
        let path = repository().join(source);
        assert_eq!(build(&path, *theme), build(&path, *theme), "{name} differs between two runs");
    }
}

#[test]
fn every_figure_names_a_source_that_exists() {
    for (name, source, theme) in FIGURES {
        assert!(repository().join(source).is_file(), "figure {name} names {source}, which is gone");
        if let Some(theme) = theme {
            assert!(
                repository().join(theme).is_file(),
                "figure {name} names {theme}, which is gone"
            );
        }
    }
}
