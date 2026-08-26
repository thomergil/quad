//! Every source the skill prints compiles, and every theme it prints reads.
//!
//! `plugins/` hands an agent the language as prose with examples in it. An example that no
//! longer compiles teaches the agent to write a file the compiler refuses, which is worse than
//! teaching it nothing, so the blocks are held here the way `examples.rs` holds the corpus.
//!
//! A block fenced ```` ```quad ```` is a whole file and is compiled. A block fenced ```` ```toml ````
//! is a theme and is read. A fragment that is not a whole file carries no language on its fence,
//! which is what keeps this test honest about what it is checking.

use quadc::compile;
use std::path::{Path, PathBuf};

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn plugins_root() -> PathBuf {
    repository_root().join("plugins")
}

/// Every Markdown file under `plugins/`, in sorted order so a failure names the same file twice.
fn every_page() -> Vec<PathBuf> {
    fn walk(directory: &Path, found: &mut Vec<PathBuf>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
            .unwrap_or_else(|e| panic!("{} could not be read: {e}", directory.display()))
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|e| e == "md") {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    walk(&plugins_root(), &mut found);
    found
}

/// The fenced blocks of one page carrying `language`, each with the line its fence opened on.
fn blocks(page: &str, language: &str) -> Vec<(usize, String)> {
    let open = format!("```{language}");
    let mut found = Vec::new();
    let mut lines = page.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        if line.trim_end() != open {
            continue;
        }
        let mut body = String::new();
        for (_, inside) in lines.by_ref() {
            if inside.trim_end() == "```" {
                break;
            }
            body.push_str(inside);
            body.push('\n');
        }
        found.push((index + 1, body));
    }
    found
}

#[test]
fn every_source_the_skill_prints_compiles() {
    let mut checked = 0;
    for path in every_page() {
        let page = std::fs::read_to_string(&path).expect("the file reads");
        for (line, source) in blocks(&page, "quad") {
            compile(&source)
                .unwrap_or_else(|error| panic!("{}:{line}: {error}", path.display()));
            checked += 1;
        }
    }
    assert!(checked >= 20, "the skill teaches by example, and {checked} is too few to be all of them");
}

#[test]
fn every_theme_the_skill_prints_reads() {
    let mut checked = 0;
    for path in every_page() {
        let page = std::fs::read_to_string(&path).expect("the file reads");
        for (line, source) in blocks(&page, "toml") {
            quad_theme::Theme::from_toml(&source)
                .unwrap_or_else(|error| panic!("{}:{line}: {error}", path.display()));
            checked += 1;
        }
    }
    assert!(checked >= 3, "the theme page shows themes, and {checked} is too few to be all of them");
}

#[test]
fn the_skill_is_where_the_marketplace_says_it_is() {
    // The manifests name the plugin and the plugin names the skill. A directory renamed without
    // them fails here rather than at whoever installs it.
    let marketplace =
        std::fs::read_to_string(repository_root().join(".claude-plugin/marketplace.json"))
            .expect("the marketplace manifest reads");
    assert!(marketplace.contains("\"source\": \"./plugins/quad\""), "and it names the plugin");
    assert!(
        plugins_root().join("quad/.claude-plugin/plugin.json").exists(),
        "the plugin manifest is where the marketplace points"
    );
    assert!(
        plugins_root().join("quad/skills/draw/SKILL.md").exists(),
        "and the skill is where the plugin layout puts it"
    );
}
