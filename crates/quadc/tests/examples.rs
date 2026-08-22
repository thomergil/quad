//! Every example in `examples/` compiles and satisfies every invariant.
//!
//! The corpus is the book's content, so a broken example has to fail the suite rather than
//! quietly produce a broken page.

use quad_emit::Backend;
use quadc::compile;
use std::path::{Path, PathBuf};

/// A source as the SVG it draws, which is what two sources have to agree on.
fn drawn(source: &str) -> String {
    let ast = quad_syntax::parse(source).expect("parses");
    let roles = quad_model::resolve(&ast).expect("resolves").roles;
    let verified = compile(source).expect("compiles");
    let bytes = quad_emit::Svg.emit(&quad_emit::Target {
        verified: &verified,
        roles: &roles,
        theme: &quad_theme::Theme::default(),
        face_identity: "fixed",
        face: None,
    });
    String::from_utf8(bytes).expect("SVG is text")
}

fn examples_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

/// Every `.quad` file under `examples/`, in sorted order so a failure names the same file twice.
fn every_example() -> Vec<PathBuf> {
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
            } else if path.extension().is_some_and(|e| e == "quad") {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    walk(&examples_root(), &mut found);
    found
}

#[test]
fn the_house_theme_draws_every_example() {
    // The theme in the repository is the one this project's diagrams are compiled against, so a
    // key renamed in the reader has to fail here rather than the first time someone uses it.
    let text = std::fs::read_to_string(examples_root().join("../theme.toml")).expect("reads");
    let theme = quad_theme::Theme::from_toml(&text).expect("the house theme reads");
    assert_eq!(theme, quad_theme::Theme::default(), "and it says what the built-in one says");
}

#[test]
fn the_corpus_is_not_empty() {
    assert!(every_example().len() >= 100, "the book needs its examples");
}

#[test]
fn every_example_compiles_and_is_tidy() {
    for path in every_example() {
        let source = std::fs::read_to_string(&path).expect("the file reads");
        let verified = compile(&source)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        for invariant in quad_invariant::all() {
            if let Err(violation) = invariant.check(verified.layout()) {
                panic!("{}: {violation}", path.display());
            }
        }
    }
}

/// The theme an example names in a `# theme:` comment, or the house one.
fn theme_of(path: &Path, source: &str) -> quad_theme::Theme {
    let Some(named) = source.lines().find_map(|line| line.strip_prefix("# theme: ")) else {
        return quad_theme::Theme::default();
    };
    let beside = path.parent().expect("an example sits in a part").join(named.trim());
    let text = std::fs::read_to_string(&beside)
        .unwrap_or_else(|e| panic!("{} names {}, which {e}", path.display(), beside.display()));
    quad_theme::Theme::from_toml(&text)
        .unwrap_or_else(|e| panic!("{} does not read: {e}", beside.display()))
}

#[test]
fn every_example_compiles_against_the_theme_it_names() {
    // An example may name a theme beside it, and the book hands that theme to quadc. A renamed
    // file or a key the reader no longer knows has to fail here rather than in the book.
    for path in every_example() {
        let source = std::fs::read_to_string(&path).expect("the file reads");
        let theme = theme_of(&path, &source);
        let face = quad_theme::FixedMetrics::new();
        let verified = quadc::compile_with(&source, &theme, &face)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        for invariant in quad_invariant::all() {
            if let Err(violation) = invariant.check(verified.layout()) {
                panic!("{}: {violation}", path.display());
            }
        }
    }
}

/// The book reads six headers and nothing else, so a seventh spelling is a line nobody sees.
#[test]
fn an_examples_header_says_only_what_the_book_reads() {
    const HEADERS: [&str; 6] =
        ["# title: ", "# note: ", "# about: ", "# theme: ", "# without: ", "# see: "];
    for path in every_example() {
        let source = std::fs::read_to_string(&path).expect("the file reads");
        for line in source.lines().take_while(|line| line.starts_with('#')) {
            assert!(
                HEADERS.iter().any(|header| line.starts_with(header)),
                "{}: `{line}` is a header the book does not read",
                path.display()
            );
        }
    }
}

/// `# without:` names the one line the book draws the diagram a second time without. A line that
/// is not in the source would silently draw the same picture twice.
#[test]
fn a_without_header_names_a_line_the_source_has() {
    for path in every_example() {
        let source = std::fs::read_to_string(&path).expect("the file reads");
        let Some(named) = source.lines().find_map(|l| l.strip_prefix("# without: ")) else {
            continue;
        };
        assert!(
            source.lines().any(|line| line.trim() == named.trim()),
            "{}: `{named}` is not a line of this source",
            path.display()
        );
    }
}

/// The book is a tutorial, so a page may only name what a page before it has shown.
///
/// A reader knows what the earlier examples put in front of them and nothing else, so a keyword
/// written in a note or an `# about:` paragraph has to appear in the source of this example, of
/// an earlier one, or of another in the same part — a page may point a paragraph ahead to the
/// next one or two, never across a part boundary.
#[test]
fn no_page_names_a_keyword_an_earlier_page_has_not_shown() {
    let words = |source: &str| -> Vec<String> {
        source
            .lines()
            .filter(|line| !line.starts_with("# "))
            .flat_map(|line| line.split(|c: char| c.is_whitespace() || "{}[]\",;:".contains(c)))
            .filter(|word| !word.is_empty())
            .flat_map(|word| match word.split_once('.') {
                Some((_, side)) => vec![word.to_string(), format!(".{side}")],
                None => vec![word.to_string()],
            })
            .collect()
    };
    let paths = every_example();
    let mut shown: Vec<String> = Vec::new();
    for path in &paths {
        let part = path.parent().expect("an example sits in a part");
        // Anything this part shows anywhere counts: a page may look one page ahead.
        let mut here: Vec<String> = paths
            .iter()
            .filter(|other| other.parent() == Some(part))
            .flat_map(|other| words(&std::fs::read_to_string(other).expect("reads")))
            .collect();
        here.extend(shown.iter().cloned());

        let source = std::fs::read_to_string(path).expect("the file reads");
        for line in source.lines() {
            let Some(prose) = line
                .strip_prefix("# note: ")
                .or_else(|| line.strip_prefix("# about: "))
            else {
                continue;
            };
            for named in prose.split('`').skip(1).step_by(2) {
                // A shell command is not a keyword, and neither is a phrase.
                if named.contains(' ') {
                    continue;
                }
                assert!(
                    here.iter().any(|word| word == named),
                    "{}: `{named}` is named before any example has shown it",
                    path.display()
                );
            }
        }
        shown.extend(words(&source));
    }
}

/// A `# without:` line has to change the drawing. The book puts the two diagrams side by side to
/// show a statement doing something, and two identical pictures show a reader nothing at all.
#[test]
fn a_without_header_names_a_line_that_changes_the_drawing() {
    for path in every_example() {
        let source = std::fs::read_to_string(&path).expect("the file reads");
        let Some(named) = source.lines().find_map(|l| l.strip_prefix("# without: ")) else {
            continue;
        };
        let shorn: String = source
            .lines()
            .filter(|line| line.trim() != named.trim())
            .collect::<Vec<_>>()
            .join("\n");
        let theme = theme_of(&path, &source);
        let face = quad_theme::FixedMetrics::new();
        let with = quadc::compile_with(&source, &theme, &face)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let without = quadc::compile_with(&shorn, &theme, &face)
            .unwrap_or_else(|error| panic!("{} without `{named}`: {error}", path.display()));
        assert_ne!(
            with.layout(),
            without.layout(),
            "{}: taking out `{named}` draws the same diagram, so the page shows nothing",
            path.display()
        );
    }
}

/// `# see:` names another example by its path, and the book turns that into a page number when
/// it paginates. A name that matches no file would be a reference to nothing.
#[test]
fn a_see_header_names_an_example_that_exists() {
    for path in every_example() {
        let source = std::fs::read_to_string(&path).expect("the file reads");
        let Some(named) = source.lines().find_map(|l| l.strip_prefix("# see: ")) else { continue };
        let target = examples_root().join(named.trim());
        assert!(target.is_file(), "{}: `{named}` is not an example", path.display());
    }
}

#[test]
fn every_example_carries_a_title_and_a_note() {
    for path in every_example() {
        let source = std::fs::read_to_string(&path).expect("the file reads");
        assert!(
            source.lines().any(|l| l.starts_with("# title: ")),
            "{} has no title for the book",
            path.display()
        );
        assert!(
            source.lines().any(|l| l.starts_with("# note: ")),
            "{} has no note for the book",
            path.display()
        );
    }
}

#[test]
fn every_part_names_itself() {
    let mut parts = 0;
    for entry in std::fs::read_dir(examples_root()).expect("the corpus reads") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            assert!(path.join("PART.md").is_file(), "{} has no PART.md", path.display());
            parts += 1;
        }
    }
    assert!(parts >= 8, "the book is in parts");
}

#[test]
fn formatting_an_example_never_redraws_it() {
    // `fmt` sorts the intent section, and section 6.3 makes source order binding, so the one
    // thing it must never do is move a statement whose position the layout reads.
    for path in every_example() {
        let source = std::fs::read_to_string(&path).expect("the file reads");
        let ast = quad_syntax::parse(&source).unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
        let formatted = quad_syntax::format(&ast);
        // Compared as the drawing rather than as the whole layout: a statement moved by one
        // character carries a different span, and a span is where a diagnostic points rather
        // than anything the diagram shows.
        let before = drawn(&source);
        let after = compile(&formatted)
            .map(|_| drawn(&formatted))
            .unwrap_or_else(|error| panic!("{} does not compile once formatted: {error}", path.display()));
        assert_eq!(before, after, "{}", path.display());
    }
}

#[test]
fn formatting_an_example_twice_changes_nothing_the_second_time() {
    for path in every_example() {
        let source = std::fs::read_to_string(&path).expect("the file reads");
        let once = quad_syntax::format(&quad_syntax::parse(&source).expect("parses"));
        let twice = quad_syntax::format(&quad_syntax::parse(&once).expect("parses"));
        assert_eq!(once, twice, "{}", path.display());
    }
}

#[test]
fn compiling_an_example_twice_gives_the_same_geometry() {
    // I7 over real sources rather than generated ones.
    for path in every_example() {
        let source = std::fs::read_to_string(&path).expect("the file reads");
        let first = compile(&source).expect("compiles");
        let second = compile(&source).expect("compiles");
        assert_eq!(first.layout(), second.layout(), "{}", path.display());
    }
}

/// The words the manual does not use, because its reader has not been given them.
///
/// Each one names the machine's idea of the drawing rather than the drawing. `DESIGN.md` and the
/// compiler keep them and should; the book's reader has a box, an arrow, a step, a line and a
/// gap, and every one of these would send them looking for a definition the book never gives.
const NOT_THE_READERS_WORDS: [&str; 15] = [
    "node", "edge", "rank", "track", "spine", "gutter", "slot", "footprint", "port", "channel",
    "layering", "successor", "predecessor", "size class", "compiler",
];

/// Every word the book puts in front of a reader is in the reader's vocabulary.
///
/// This covers the preface, the part titles and every heading and paragraph of every page. The
/// front matter drifted into `nodes`, `edges` and `channels` precisely because nothing held it,
/// while the pages beside it were being written to the rule by hand.
///
/// A keyword in backticks is exempt, and has to be: `edge` and `gutter` are words the language
/// itself uses, and a page that teaches one has to name it. What this refuses is the machine's
/// word used as though it were the reader's, in running prose.
#[test]
fn no_prose_in_the_book_uses_a_word_the_reader_has_not_been_given() {
    let mut offences = Vec::new();
    for (where_from, prose) in book_prose() {
        let running = outside_backticks(&prose).to_lowercase();
        for word in NOT_THE_READERS_WORDS {
            if let Some(at) = whole_word(&running, word) {
                let line = running[..at].lines().count();
                offences.push(format!("{where_from}, line {line}, says `{word}`"));
            }
        }
    }
    assert!(
        offences.is_empty(),
        "the book is written in the reader's words:\n  {}",
        offences.join("\n  ")
    );
}

/// A row and a column swap places under `flow right`.
///
/// The book measures across the flow in lines, which is the word `sameline` already gave the
/// reader. A sentence that says column for something following the flow is right for one drawing
/// and backwards for the next, which is how `apart`, `spans`, `covers` and a group's width all
/// came to be counted in a word that reverses.
///
/// A sentence naming the flow it holds for is what the rule allows, so it is what this looks for:
/// *with the diagram running across the page, the bands are rows instead of columns* earns its
/// page words by saying which way the diagram runs.
#[test]
fn no_prose_in_the_book_names_an_axis_by_the_page() {
    let mut offences = Vec::new();
    for (where_from, prose) in book_prose().into_iter().chain([the_reference_card()]) {
        for sentence in outside_backticks(&prose).to_lowercase().split(['.', ';', '\n']) {
            let says_which_way = ["flow", "running", "runs", "run "]
                .iter()
                .any(|naming| sentence.contains(naming));
            if says_which_way {
                continue;
            }
            for word in ["row", "column"] {
                if whole_word(sentence, word).is_some() {
                    offences.push(format!("{where_from}: `{word}` in `{}`", sentence.trim()));
                }
            }
        }
    }
    assert!(
        offences.is_empty(),
        "a sentence measuring across the flow counts lines, or says which flow it holds for:\n  {}",
        offences.join("\n  ")
    );
}

/// A page pointed at by counting from where the reader stands is wrong the day a page moves.
///
/// `# see:` is how an example points at another: it names a path, and the book turns that into a
/// title and a page number when it paginates. Four notes counted instead — *the next three
/// pages*, *the pages after this one*, *the page before* — and each was a reference that would
/// rot silently.
#[test]
fn no_prose_in_the_book_points_at_a_page_by_position() {
    const COUNTED_FROM_HERE: [&str; 10] = [
        "the next page",
        "next two pages",
        "next three pages",
        "next four pages",
        "the page before",
        "the pages before",
        "the page after",
        "the pages after",
        "the previous page",
        "the following page",
    ];
    let mut offences = Vec::new();
    for (where_from, prose) in book_prose().into_iter().chain([the_reference_card()]) {
        let running = outside_backticks(&prose).to_lowercase();
        for phrase in COUNTED_FROM_HERE {
            if running.contains(phrase) {
                offences.push(format!("{where_from} says `{phrase}`"));
            }
        }
    }
    assert!(
        offences.is_empty(),
        "an example points at another with `# see:`, which paginates:\n  {}",
        offences.join("\n  ")
    );
}

/// The reference card, which the book prints and `book_prose` leaves out.
///
/// It is a table of statements rather than prose, so the reader's-words rule does not reach it:
/// a row spells a statement out, keywords and all. The two rules above are about what a sentence
/// means and hold here as much as anywhere.
fn the_reference_card() -> (String, String) {
    (
        "the reference card".to_string(),
        std::fs::read_to_string(examples_root().join("REFERENCE.md"))
            .expect("the reference card reads"),
    )
}

/// The text with every backticked span blanked out, keeping the length so offsets still line up.
fn outside_backticks(prose: &str) -> String {
    let mut out = String::with_capacity(prose.len());
    let mut inside = false;
    for c in prose.chars() {
        if c == '`' {
            inside = !inside;
            out.push(' ');
        } else if inside {
            out.push_str(&" ".repeat(c.len_utf8()));
        } else {
            out.push(c);
        }
    }
    out
}

/// Where `word` appears as a whole word, allowing a plural `s` or `es`.
///
/// `port` must not fire on `important`, nor `edge` on `hedge`, but `edges` and `size classes` are
/// the same word and the same offence.
fn whole_word(text: &str, word: &str) -> Option<usize> {
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    text.match_indices(word).find_map(|(at, _)| {
        if letter(text[..at].chars().next_back()) {
            return None;
        }
        let rest = &text[at + word.len()..];
        let tail = rest.strip_prefix("es").or_else(|| rest.strip_prefix('s')).unwrap_or(rest);
        (!letter(tail.chars().next())).then_some(at)
    })
}

/// Every run of prose the book prints: the preface, each part's title, and each page's headings.
///
/// The source of an example is not prose — it is the input the picture was made from, and its
/// keywords are the reader's by the time the page shows them.
fn book_prose() -> Vec<(String, String)> {
    let root = examples_root();
    let mut found = vec![(
        "the preface".to_string(),
        std::fs::read_to_string(root.join("PREFACE.md")).expect("the preface reads"),
    )];
    let mut parts: Vec<PathBuf> = std::fs::read_dir(&root)
        .expect("examples/ reads")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    parts.sort();
    for part in parts {
        let title = part.join("PART.md");
        if title.is_file() {
            let name = part.file_name().expect("a part is named").to_string_lossy().to_string();
            found.push((
                format!("the title of part {name}"),
                std::fs::read_to_string(&title).expect("a part title reads"),
            ));
        }
    }
    for path in every_example() {
        let source = std::fs::read_to_string(&path).expect("the file reads");
        let prose: String = source
            .lines()
            .filter(|line| {
                ["# title: ", "# note: ", "# about: "].iter().any(|h| line.starts_with(h))
            })
            .collect::<Vec<_>>()
            .join("\n");
        found.push((format!("{}", path.display()), prose));
    }
    found
}

/// The reference card at the back names every keyword the language has.
///
/// The card is the one page a reader goes back to, so a keyword missing from it is a keyword
/// they cannot look up. Adding one to the lexer without adding it here should fail the suite
/// rather than leave the card quietly a keyword short.
#[test]
fn the_reference_card_names_every_keyword() {
    let card = std::fs::read_to_string(examples_root().join("REFERENCE.md"))
        .expect("the reference card reads");
    let missing: Vec<&str> = quad_syntax::KEYWORDS
        .iter()
        .copied()
        .filter(|keyword| whole_word(&card, keyword).is_none())
        .collect();
    assert!(
        missing.is_empty(),
        "the reference card is the page a reader looks a statement up on, and it does not name: {}",
        missing.join(", ")
    );
}
