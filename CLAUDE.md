# Working in this repository

`DESIGN.md` is the contract for the language. `IMPLEMENTATION.md` is the design of the compiler
that honors it. Both are edited in the same commit as the code, and a change to behavior that
leaves them stale is an unfinished change.

The two do not have the same standing, and the difference decides which one gives way. **The
code conforms to `DESIGN.md`.** Where building shows the specification is wrong, change it
deliberately, with the reason written down, and then make the code follow — never edit it to
describe what the code happens to do. **`IMPLEMENTATION.md` is a plan**, so when building proves
part of it wrong the plan changes and says why. Where the code is merely behind either document,
close the gap rather than rewrite the document to match. Recording what is owed is the last
resort, and what is recorded stays visible until it is done.

`docs/quad-design.md` restates `DESIGN.md` as an illustrated document. It must agree with
`DESIGN.md`; the alternative is deleting it, not letting it drift. `docs/quad-book.pdf` is the
manual, built by `tools/book/build_book.py`
from the corpus in `examples/`; it is rebuilt in the same commit as anything it draws.

Every document in `docs/` is read on GitHub, so every one of them renders there. That is why the
design document is Markdown and its figures are SVG files in `docs/img/`: GitHub shows an
HTML file as its source.

The repository is also a Claude Code plugin marketplace: `.claude-plugin/marketplace.json` at the
root lists one plugin, `plugins/quad`, whose skill teaches an agent to write a `.quad` file and
compile it. The manifest is at the root because that is the only place `claude plugin marketplace
add thomergil/quad` looks — there is no syntax for a marketplace in a subdirectory — so the plugin
lives in `plugins/` and the manifest points at it from above.

The skill is prose that teaches by printing sources, so it is held the way the corpus is: a block
fenced `quad` is a whole file that must compile and a block fenced `toml` is a theme that must
read, both checked by `crates/quadc/tests/skill.rs`. A fragment carries no language on its fence.
Adding or changing a statement means editing the skill in the same commit, because an agent reading
a stale page writes a file the compiler refuses.

`site/` is the page at thomer.com/quad and `README.md` is the same page as Markdown. Both are
written by `tools/site/build_site.py` from the prose in `tools/site/content.py` and the figures
it names, so neither is edited by hand — an edit to either is overwritten by the next build. The
builder needs `rsvg-convert`, which is what turns quadc's SVG into the PNGs both pages show. It
also copies into `site/` every file the page links to by name rather than on GitHub, which is
how the manual reaches the website: `LINKS` says which travel.

A count in either page comes from the corpus rather than from anyone counting a directory. A
blurb naming `{examples}` or `{parts}` is filled in by the builder, because `133 examples over
13 parts` was written by hand and the corpus had twelve.

The website is a separate repository, and its `make build` runs
`rsync -av --delete <this repository>/site/ src/quad/`, so `site/` is the whole of what reaches
thomer.com. Two things follow. Its ttree pass copies a `.png` through and would try to process a
`.svg` as a template, so every drawing the page shows is a PNG. And a link from that page to
anything in `docs/` has to be an absolute GitHub URL, because `docs/` is not published there —
`build_site.py` resolves the same `LINKS` entry one way for the README and the other for the
page.

## Releasing

A tag is the whole release. `.github/workflows/release.yml` fires on `v*`, refuses a tag that
disagrees with the `[workspace.package]` version, runs the check scope, builds `quadc` for macOS
on both architectures and for Linux on x86-64, and publishes those and `docs/quad-book.pdf` as a
GitHub release. Nothing else builds a release. A second path would name its assets slightly
differently from this one, and whatever reads those names would then understand only one of them.

The version is written once, in `[workspace.package]`, and every crate inherits it. The two
plugin manifests are JSON and cannot inherit, so `crates/quadc/tests/version.rs` holds all three
equal. Bumping the version rewrites `Cargo.lock` as well, and that goes in the same commit,
because the release builds `--locked`.

Homebrew installs quad from a tap in its own repository, `github.com/thomergil/homebrew-quad`.
The formula there is never edited by hand: it is the output of `tools/release/build_formula.py`,
redirected into place.

```sh
python3 tools/release/build_formula.py v0.1.0 > ~/src/homebrew-quad/Formula/quad.rb
```

The formula builds from the source tarball GitHub writes for the tag, so it works as soon as the
tag is pushed and does not wait for the workflow. The diagram it compiles when Homebrew tests it,
and the paths it installs from, are held by `crates/quadc/tests/formula.rs`.

`RELEASES.md` says what changed in each release, and an entry is written as the change lands
rather than on the day it ships.

## The rules the code is held to

**No floating point in layout.** `Units`, `Tracks`, `Ranks` and `Points` are integer newtypes
with no fractional constructor. Lengths appear only at emission, where `Units` is multiplied by
the grid's unit. This is I1 held by the type system, so introducing an `f32` anywhere upstream
of a backend removes the guarantee rather than bending it.

**One rounding site.** `measure` turns font units into grid units, and that is the only division
with a rounding rule in the compiler. A second one makes I7 unreproducible. The terminal backend
is the one exception and it is outside the compiler: a character cell is a coarser grid than the
unit, so it quantises again, at the edge, downstream of every invariant.

**No `HashMap` or `HashSet` in anything reaching layout.** Their iteration order is seeded, and
I7 promises the same bytes for the same input. Use `IndexMap` or `BTreeMap`.

**Layout is written in `along` and `across`, never in x and y.** Those two are the compiler's
names for the axes and never the source language's, which says `sameline` and `samestep`.
`flow` takes four values and a group may declare its own, so direction is a value rather than a
constant. `Flow::to_page` is the one function allowed to know which page axis is which; a rule
written twice, once per orientation, is the duplication this design exists to prevent.

A quantity that belongs to the sheet rather than to the flow is the exception, and it is written
on the page axis and says so where it is declared. The band the diagram's name sits in is the one
there is: a name reads at the top of a sheet under all four flows, and putting it on the axis the
flow runs along set the room beside the drawing under `flow right`. An exception costs a sentence
saying which axis it is on and why the flow does not decide it; without that sentence it is the
duplication above.

**`quad-invariant` must never depend on `quad-layout`.** A checker that shares a helper with the
code it checks cannot fail. The check is an independent reading of finished geometry.

**Layout is never handed the roles.** `RoleMap` is absent from every type a layout stage
receives, which is I10 made structural rather than promised.

**Source order is binding.** Section 6.3 makes declaration order the default hint, so every
collection that holds nodes, edges or statements preserves the order they were written in. It is
also why `resolve` finishes reading every statement before it acts on what they mean together: a
file that declares its lanes before its groups has to resolve the same way as one that does not.

**Anything two backends would otherwise work out separately is worked out once, above them.**
A shape's outline, a label's baseline, an arrowhead's triangle: each is decided in one place and
handed down, and every backend follows one walk over the finished geometry. Two descriptions of
one parallelogram, differing only by where a division rounded, is what once put a port beside a
shape rather than on it — and nothing in a type caught it, because both were correct on their
own terms.

**A rule that reads a track runs after a pack.** `place` states each rule once and orders them by
what each one reads, so a rule asking where a node ended up sees what packing decided rather than
what another rule asked for.

**The fewer keywords the better.** Where the same diagram can be had without adding a statement,
it is had without one. `spine` was deleted because it placed its members through the same code as
`sameline` and its whole remaining contribution was refusing two of them to share a node — a keyword
that only forbids is a keyword to remove. Adding one is a change to `DESIGN.md` first, and the
reason it earns its place is written there.

**A statement says outright what it does, in the words the manual already uses.** `samestep` puts
the boxes it names in the same step; `sameline` puts them on the same line. Two earlier spellings
failed, each in its own way, and both failures are worth keeping in view. `row` and `column` are
page words, so under `flow right` they drew the opposite of what they said. `across` and `along`
named the axis each one constrains, which is exactly right and means nothing to a reader who does
not already hold the axes in their head. A name is for the person reading it, so it is worth
spending a longer word on. The same test rules out `rank` and `track`: they name the coordinate,
and a coordinate is the machine's word, not the drawing's. `apart a b: 2 tracks` failed it too,
and says `2 lines` now, which is the word the manual teaches.

## Errors

Two types, and they mean different things. A `Conflict` is the user's — two statements that
cannot both hold — and it names both spans; I8 says the compiler refuses rather than emitting an
untidy diagram. A `Violation` is a failed invariant, which is a compiler bug, and its message
says so. Never turn one into the other.

## Tests

The invariants are the test suite. `quad-invariant` holds one registry, and both `verify` and
the property tests run it — adding an invariant is one file and it lands in both.

Write the test before the code it checks. The property test that matters most generates
arbitrary diagrams and asserts that each one either satisfies every invariant or fails with a
conflict naming two spans; that is I8 and the rest in a single property. It generates what the
invariants are about — lanes, groups, all four flows — because an invariant nothing generates is
an invariant nothing checks.

Diagrams from the corpus are pinned as golden files of the compiler's own SVG, rewritten
deliberately when a change is meant. A snapshot that moves without anyone deciding it should is the failure this
catches; re-blessing one without reading the diff wastes it.

The whole check scope is `cargo test --workspace`, and it is green before anything is called
done.

## Prose

Everything written here for a person to read — comments, docstrings, commit messages, these
documents — is plain technical English. Say what the code does and why it is that way, once. A
comment that restates the line above it is noise; a comment carrying a count the code already
states disagrees with the code the moment either changes.

Test every sentence with one question: what can a reader do differently for having read it? A
sentence that fails it is cut, not softened.

**A question word opens a question or a clause, never a name.** *How it works*, *Why a face could
not be loaded*, *What a name refers to*, *Where each invariant lives*: each is a headless clause
standing where a noun belongs, and each sits one word away from the thing it names — the
mechanism, the reason, the referent, the home. Name it. The same word opening a subordinate
clause is doing another job and stays: *When a lane holds a group, the band is as wide as the
group needs*. The test is the sentence or heading itself — if it is not a question, it does not
start with what, how, why, where, when, which or who.

**Writing that goes out under Thomer's name is drafted through `thomer-voice`.** A merge request
description, a release announcement, an issue or review comment, a Slack message or an email about
this work is his own words rather than the project's, so it is drafted through the `thomer-voice`
skill and finished with a `plain` pass. Code, comments and commit messages are not: they keep the
plain technical English above.

## The book

`docs/quad-book.pdf` is a manual. Someone who has never seen quad reads it front to back and can
then write a diagram. Every rule below was learned by getting it wrong in print.

**Introduce a word when the example needs it, never before.** A reader knows only what the pages
before this one showed. The first page draws one box, so it says how to draw a box and nothing
else — not what a kind is, not what a label is, not that arrows exist. Each page adds one thing.
A sentence using a word no earlier page has shown means either the sentence is wrong or the
example is in the wrong place. This is the rule the others serve: the book failed hardest when
page one answered a question the reader had not reached yet. A test holds it — a keyword named in
a note must appear in the source of that page, an earlier one, or another in the same part, so a
paragraph may look a page ahead and never across a part.

**Nothing in a diagram decides, wants or knows anything.** An arrow is a mark on a page; a theme
is a file. Say what the statement does — *`samestep` puts the boxes it names in the same step, even
when the arrows put them in different ones* — never what a thing would have decided.

**No filler.** A sentence that carries no fact is cut, not softened: *this is the whole of it*,
*you never have to ask for this*, *nothing new is needed here*, *at a glance*, *just*, *simply*,
*note that*, *as you can see*. Say the thing and stop.

**Reach for a statement where the reader would.** Each page opens with the want, not the
mechanism: *sometimes two branches need room between them — `apart` sets how far apart two boxes
sit*. A page that opens with the mechanism is a reference entry, and this is not a reference.

**State the rule, not the picture.** "`samestep` puts the boxes it names in the same step" is a
rule. "audit would sit one step after ingest" describes one drawing and teaches nothing. Name the
boxes of a diagram only where the sentence is genuinely about that diagram.

**Use the reader's words.** In the book's prose it is a **box**, an **arrow**, a **step**, a
**line**, a **gap**, and **quad**. Never node, edge, rank, track, spine, gutter, slot, footprint,
port, channel, layering, successor, or "the compiler". Those words are the machine's; the reader
does not have them and the book never defines them. The compiler and `DESIGN.md` keep their own
vocabulary — the rule is about the manual.

**Never name an axis by the page.** A **row** and a **column** swap places under `flow right`, so
a sentence that uses either for something following the flow says the opposite of what it means
half the time. `apart` counts **lines** and says so in the statement, `spans` and `covers` are measured in them, and boxes on
one line are what `sameline` puts there. The same goes for down, up, above, below and further on:
where a sentence really is about one drawing's orientation — *with the diagram running across the
page, the bands are rows instead of columns* — it names the flow that makes it true.

**A keyword in prose goes in backticks**, and the book sets it in bold. A sentence naming four
keywords is unreadable without it.

**Never write a position by hand.** No "the next three pages", no page numbers in prose. An
example points at another with `# see: <path>`, and the builder turns that into a title and a
page when it paginates, so a reference cannot go stale.

**A statement a reader cannot see the absence of teaches nothing.** `# without: <line>` names one
line of the example's own source; the page then draws the diagram twice, with and without it. A
test compiles both and fails if the geometry is the same, which is how four examples that
demonstrated nothing were found.

**The two headers do different jobs.** `# note:` says what this diagram shows; `# about:` says
what the word means and when to reach for it. Neither repeats the other.

**The printed source is the compiled source.** A page shows every input its picture was made
from, and the second drawing of a `# without:` pair is that same printed source minus one printed
line.

The headers are `# title:`, `# note:`, `# about:`, `# without:`, `# see:` and `# theme:`, and
tests refuse any other spelling, a `# without:` naming a line the source lacks, and a `# see:`
naming a file that does not exist.
