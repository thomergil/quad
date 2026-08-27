//! The Homebrew formula's own inputs, held the way the skill's examples are.
//!
//! `tools/release/build_formula.py` writes a formula that Homebrew runs on the machine of
//! whoever installs quad: it compiles a diagram and it copies the manual out of the source tree.
//! Both are quiet until an install fails, which is the worst place to find out, so the diagram is
//! compiled here and the paths are checked here.

use quadc::compile;
use std::path::{Path, PathBuf};

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn builder() -> String {
    std::fs::read_to_string(repository_root().join("tools/release/build_formula.py"))
        .expect("the formula builder reads")
}

/// The body of a `"""\`-opened block, with the indent it was written at taken off.
fn block(script: &str, name: &str) -> String {
    let opening = format!("{name} = \"\"\"\\");
    let body: Vec<&str> = script
        .lines()
        .skip_while(|line| line.trim_end() != opening)
        .skip(1)
        .take_while(|line| line.trim_end() != "\"\"\"")
        .collect();
    assert!(!body.is_empty(), "{name} is not a block in the formula builder");
    let indent = body
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    body.iter()
        .map(|line| if line.len() > indent { &line[indent..] } else { line.trim_start() })
        .collect::<Vec<&str>>()
        .join("\n")
}

/// What a `marker` in the formula names, taken from between the quotes that follow it.
fn named_after(script: &str, marker: &str) -> String {
    let at = script.find(marker).unwrap_or_else(|| panic!("the formula states {marker}"));
    let rest = &script[at + marker.len()..];
    let opened = rest.find('"').expect("a quoted path follows") + 1;
    let closed = rest[opened..].find('"').expect("the quotes close") + opened;
    rest[opened..closed].to_string()
}

#[test]
fn the_diagram_the_formula_compiles_is_a_diagram_quadc_compiles() {
    let source = block(&builder(), "TEST_SOURCE");
    compile(&source).unwrap_or_else(|error| panic!("the formula's test diagram: {error}"));
}

#[test]
fn the_formula_builds_the_crate_that_holds_quadc() {
    let path = named_after(&builder(), "std_cargo_args(path:");
    assert!(
        repository_root().join(&path).join("Cargo.toml").is_file(),
        "the formula builds {path}, and no crate is there"
    );
}

#[test]
fn the_formula_installs_the_manual_from_where_the_manual_is() {
    let path = named_after(&builder(), "doc.install");
    assert!(
        repository_root().join(&path).is_file(),
        "the formula installs {path}, and no file is there"
    );
}
