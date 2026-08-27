//! The version is written in three files. Cargo holds it once for the whole workspace and every
//! crate inherits it, but the two plugin manifests are JSON and cannot, so this is what keeps
//! them equal. A release tags the workspace version, and a manifest left behind ships a plugin
//! claiming a version that was never released.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every `"version"` a JSON manifest states, in the order they are written.
fn versions(json: &str) -> Vec<String> {
    let mut found = Vec::new();
    let bytes: Vec<char> = json.chars().collect();
    let key: Vec<char> = "\"version\"".chars().collect();
    for start in 0..bytes.len().saturating_sub(key.len()) {
        if bytes[start..start + key.len()] != key[..] {
            continue;
        }
        let mut at = start + key.len();
        while at < bytes.len() && (bytes[at].is_whitespace() || bytes[at] == ':') {
            at += 1;
        }
        if at >= bytes.len() || bytes[at] != '"' {
            continue;
        }
        at += 1;
        let opened = at;
        while at < bytes.len() && bytes[at] != '"' {
            at += 1;
        }
        found.push(bytes[opened..at].iter().collect());
    }
    found
}

fn manifest_agrees(path: &str) {
    let text = fs::read_to_string(root().join(path)).expect("the manifest is there");
    let stated = versions(&text);
    assert!(!stated.is_empty(), "{path} states no version");
    for version in stated {
        assert_eq!(
            version,
            env!("CARGO_PKG_VERSION"),
            "{path} says {version}, and the workspace says {}",
            env!("CARGO_PKG_VERSION")
        );
    }
}

#[test]
fn the_plugin_states_the_workspace_version() {
    manifest_agrees("plugins/quad/.claude-plugin/plugin.json");
}

#[test]
fn the_marketplace_states_the_workspace_version() {
    manifest_agrees(".claude-plugin/marketplace.json");
}

#[test]
fn every_crate_takes_its_version_from_the_workspace() {
    let crates = fs::read_dir(root().join("crates")).expect("the crates are there");
    for entry in crates {
        let manifest = entry.expect("the directory reads").path().join("Cargo.toml");
        let text = fs::read_to_string(&manifest).expect("the manifest is there");
        assert!(
            text.contains("version.workspace = true"),
            "{} pins its own version rather than the workspace's",
            manifest.display()
        );
    }
}

#[test]
fn a_version_is_read_from_the_key_rather_than_from_anywhere_it_appears() {
    let json = r#"{"name": "version", "version": "1.2.3", "nested": {"version":"1.2.3"}}"#;
    assert_eq!(versions(json), vec!["1.2.3".to_string(), "1.2.3".to_string()]);
}
