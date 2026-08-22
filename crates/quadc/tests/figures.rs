//! The ten worked figures, pinned.
//!
//! `docs/quad-examples.pdf` draws ten diagrams and says the compiler produces that geometry.
//! Until this test existed that was a claim in a PDF; here it is the committed SVG for each of
//! the ten sources, so a change that moves anything in them fails the suite.
//!
//! This also carries the half of I7 no in-process test can: the compiler is run again in a fresh
//! process and its bytes compared, so an emitter that leaked a timestamp, an address or an
//! environment variable into its output is caught.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The ten figures of `docs/quad-examples.pdf`, and the source each one draws.
const FIGURES: [(&str, &str); 10] = [
    ("01-swimlanes", "examples/08-lanes/03-three-lanes.quad"),
    ("02-roles", "examples/09-roles/01-one-role.quad"),
    ("03-two-straight-paths", "examples/11-worked/04-two-straight-paths.quad"),
    ("04-alignment-without-a-path", "examples/11-worked/05-alignment-without-a-path.quad"),
    ("05-covers", "examples/06-kinds/13-covers.quad"),
    ("06-label-lines", "examples/01-shapes/03-two-lines.quad"),
    ("07-two-directions", "examples/07-groups/08-group-flow-right.quad"),
    ("08-group-to-group", "examples/07-groups/07-group-to-group.quad"),
    ("09-self-loop", "examples/04-arrows/10-self-loop.quad"),
    ("10-parallel-edges", "examples/04-arrows/09-parallel.quad"),
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn snapshot(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/figures").join(format!("{name}.svg"))
}

/// Compiles one figure in a process of its own, the way a person would.
fn build(source: &Path) -> Vec<u8> {
    let output = Command::new(env!("CARGO_BIN_EXE_quadc"))
        .args(["build", &source.display().to_string()])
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

#[test]
fn every_figure_draws_what_it_is_committed_as() {
    for (name, source) in FIGURES {
        let drawn = build(&repository().join(source));
        let expected = std::fs::read(snapshot(name)).unwrap_or_else(|error| {
            panic!(
                "{}.svg could not be read: {error}. Write it with \
                 `quadc build {source} -o crates/quadc/tests/figures/{name}.svg`",
                name
            )
        });
        assert_eq!(
            String::from_utf8_lossy(&drawn),
            String::from_utf8_lossy(&expected),
            "figure {name} has moved. If the change is meant, write it again with \
             `quadc build {source} -o crates/quadc/tests/figures/{name}.svg`"
        );
    }
}

#[test]
fn a_second_process_writes_the_same_bytes() {
    // I7 in the form no in-process test can check: a fresh run of the whole program.
    for (name, source) in FIGURES {
        let path = repository().join(source);
        assert_eq!(build(&path), build(&path), "{name} differs between two runs");
    }
}

#[test]
fn every_figure_names_a_source_that_exists() {
    for (name, source) in FIGURES {
        assert!(repository().join(source).is_file(), "figure {name} names {source}, which is gone");
    }
}
