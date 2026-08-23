//! The answers `quadc why` gives, including about a name it cannot answer for.
//!
//! Section 5.7 gives `why` a box: it reports the rank and track a box took and the statement that
//! decided each. A file declares groups, lanes, arrows and kinds by name too, and telling their
//! author that the name does not exist sends them looking for a typo they did not make.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Runs `quadc why` over a source written for the test, and returns what it printed.
fn why(source: &str, name: &str) -> (bool, String) {
    let directory = std::env::temp_dir().join(format!("quadc-why-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory to write in");
    let file = directory.join(format!("{name}.quad"));
    std::fs::write(&file, source).expect("the source writes");
    let output = Command::new(env!("CARGO_BIN_EXE_quadc"))
        .current_dir(repository())
        .args(["why", &file.display().to_string(), name])
        .output()
        .expect("quadc runs");
    let said = String::from_utf8_lossy(&output.stdout).to_string()
        + &String::from_utf8_lossy(&output.stderr);
    (output.status.success(), said)
}

const SOURCE: &str = "box a\nbox b\nedge arrow a -> b\ngroup pair \"Pair\" { a b }\n\
                      lane band \"Band\" { pair }\nkind wide box spans [1, 2]\n";

#[test]
fn a_box_gets_the_rank_and_track_it_took() {
    let (ok, said) = why(SOURCE, "a");
    assert!(ok, "{said}");
    assert!(said.contains("rank"), "{said}");
    assert!(said.contains("track"), "{said}");
}

#[test]
fn a_name_the_file_declares_is_never_reported_as_missing() {
    for (name, is) in [("pair", "a group"), ("band", "a lane"), ("arrow", "an arrow"), ("wide", "a kind")]
    {
        let (ok, said) = why(SOURCE, name);
        assert!(!ok, "`{name}` is not a box, so `why` has no answer: {said}");
        assert!(said.contains(is), "`{name}` should be named as {is}: {said}");
        assert!(!said.contains("nothing in"), "`{name}` is declared: {said}");
    }
}

#[test]
fn a_name_the_file_does_not_have_says_so() {
    let (ok, said) = why(SOURCE, "absent");
    assert!(!ok, "{said}");
    assert!(said.contains("nothing in"), "{said}");
}
