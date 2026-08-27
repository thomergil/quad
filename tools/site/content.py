"""The page's prose, once, for both the website and the README.

Two renderings of one page would drift the day someone fixed a sentence in whichever they had
open. So the page is a list of blocks here, and `build_site.py` turns the same list into a
Template Toolkit page for thomer.com/quad and into Markdown for the repository's front page.

The shape follows what the diagram languages do on their own front pages — pikchr, PlantUML,
Mermaid, Graphviz, nomnoml, kroki — and what the general-purpose ones do — Zig, Roc, Gleam:

  * one sentence saying what this is, in the first line, in the form "X is a ... for ...";
  * a working example and the picture it draws, together, before anything is explained;
  * how to get it;
  * where to read more.

A `Figure` names a file in `examples/`. The picture is compiled from that file and the source
printed with it is that same file, so a figure cannot illustrate something the corpus no longer
does. `pair=True` draws it twice, with and without the one line its `# without:` header names,
so a statement a reader cannot see the absence of becomes visible. `themes` names two theme files
instead: the source is drawn once under each, and each theme is printed under the drawing it made,
so a figure about a theme shows both of the inputs its pictures were made from.
"""

from typing import NamedTuple

TITLE = "quad"
# The first line of the page, and what a search engine is handed for it. One sentence, because
# two of them said the same thing in slightly different words and only one could be right.
TAGLINE = (
    "quad is a language for drawing tidy flow diagrams where boxes line up cleanly, gaps "
    "come out even, and everything is forced onto an invisible grid."
)


# The repository, linked under the tagline so a reader on the website reaches the source before
# scrolling. The README is served from inside the repository and so does not print this line.
REPO = "https://github.com/thomergil/quad"
REPO_LINE = f"The compiler and every example on this page are in [the quad repository]({REPO})."


class Heading(NamedTuple):
    text: str


class Prose(NamedTuple):
    text: str


class Figure(NamedTuple):
    """One example from the corpus, drawn and printed.

    Every figure prints its source, and prints the text the picture was compiled from,
    never an edited version of it, so a reader can copy any drawing on the page and get it back.

    `themes` names two theme files, relative to the repository root. The figure is drawn once
    under each and prints both, which is the same rule: a theme is an input, so a reader who has
    both of them can get either drawing back.
    """

    name: str
    path: str
    caption: str
    alt: str
    pair: bool = False
    themes: tuple = ()


class Code(NamedTuple):
    text: str


class Bullets(NamedTuple):
    items: list


class Link(NamedTuple):
    """A file in `docs/` the page sends a reader to.

    `travels=True` copies it into `site/` so the website serves it; the rest are read on GitHub,
    which is where a Markdown document renders anyway.
    """

    name: str
    file: str
    blurb: str = ""
    travels: bool = False


class Kin(NamedTuple):
    """The credits list, rendered from `KIN` below."""


PAGE = [
    Prose(
        "Diagrams rot. You add one box and spend ten minutes dragging the others around. You "
        "hand the file to a graph layout tool and everything jumps. Labels of different lengths "
        "give you boxes of different widths. Arrows come out almost straight. Gaps come out "
        "almost even."
    ),
    Prose(
        "quad puts everything on a grid. One box size, one gap, integer coordinates from the "
        "first statement to the last line of SVG. Every label is measured with the real font, so "
        "a longer one does not make a wider box."
    ),
    Figure(
        "release",
        "examples/00-start/01-a-finished-diagram.quad",
        "A release pipeline.",
        alt="A release pipeline, the main path straight down the page and a red branch to one "
            "side",
    ),
    Prose(
        "`box`, `choice` and `end` draw the shapes. `->` draws an arrow, and a word after a "
        "colon labels it. `sameline` keeps the main path straight. `role error` marks "
        "the branch that goes wrong; the color for it lives in a theme file."
    ),

    Heading("quad doesn't do very much"),
    Prose(
        "quad isn't a drawing program and it won't lay out an arbitrary graph. Hand it an "
        "ugly mess and you get an ugly mess. It draws flow diagrams: things that happen in an "
        "order, with branches, sometimes in lanes. If that's not what you have, use Graphviz."
    ),
    Prose(
        "There's no editor, no live preview and no web playground. You write a file and run a "
        "compiler."
    ),

    Heading("No coordinates, anywhere"),
    Prose(
        "There are no coordinates anywhere in the language. `samestep` puts boxes in the same "
        "step. `apart` says how far apart two of them sit. `between` puts a box in the middle of "
        "others. Turn the whole thing sideways with `flow right` and they all still hold."
    ),
    Figure(
        "paths",
        "examples/11-worked/04-two-straight-paths.quad",
        "Two chains that never touch. Delete the line naming the second one and it bends around "
        "the first.",
        alt="Two parallel chains of three boxes between a start and an end box",
        pair=True,
    ),

    Heading("Lanes and groups"),
    Prose(
        "`lane` puts a band behind the boxes belonging to one person, team or service. `group` "
        "draws a region around a set of boxes and moves them as one. A group can run in its own "
        "direction, so a diagram going down the page can hold a row going across it."
    ),
    Figure(
        "incident",
        "examples/11-worked/06-incident-review.quad",
        "Lanes for who does what, every shape the language draws, an arrow back onto the box it "
        "left, and a branch marked as the one that goes wrong.",
        alt="An incident review drawn across three swimlanes",
    ),
    Figure(
        "checkout",
        "examples/11-worked/02-checkout.quad",
        "The recovery steps are a group running left to right inside a diagram running down.",
        alt="A checkout flow across three swimlanes, with a dashed recovery group running left "
            "to right",
    ),

    Heading("Themes"),
    Prose(
        "A theme is a file of colors, fonts and line widths. You pass it with `--theme`. "
        "Anything it leaves out keeps the built-in value, so a theme can be three lines."
    ),
    Prose(
        "A theme also says how sharply an arrow turns. `corners` is how much of each corner an "
        "arrow keeps, from 100 down to 0. 100 keeps the whole corner, so the arrow turns at a "
        "right angle. 50 keeps half of it, so the arrow curves with a straight run either side. "
        "0 leaves no straight run."
    ),
    Figure(
        "corners",
        "examples/05-branching/02-decision-join.quad",
        "The same diagram under two themes. The diagram file says nothing about corners.",
        alt="A start box, a decision, a branch that recovers, and both paths meeting at an end "
            "box",
        themes=("examples/09-roles/square.toml", "examples/09-roles/halfway.toml"),
    ),

    Heading("Related work"),
    Prose(
        "All of these are older, better documented and more capable than quad, and quad took "
        "something from every one of them."
    ),
    Kin(),

    Heading("Get it"),
    Prose(
        "On macOS and Linux, [Homebrew](https://brew.sh) installs it. The formula builds "
        "`quadc` from source and brings the Rust it needs to do that, so nothing has to be "
        "installed first."
    ),
    Code("brew install thomergil/quad/quad"),
    Prose(
        "Where a Rust toolchain is already installed, cargo builds the same binary. Every "
        "[release](https://github.com/thomergil/quad/releases) also carries a built `quadc` for "
        "macOS and for Linux on x86-64, which is one self-contained file with the face it "
        "measures with inside it."
    ),
    Code("cargo install --git https://github.com/thomergil/quad quadc"),
    Prose(
        "Building from a clone needs Rust 1.80 or later, which [rustup](https://rustup.rs) "
        "installs with one command on Linux and an installer on Windows."
    ),
    Code(
        "git clone https://github.com/thomergil/quad.git && cd quad\n"
        "cargo build --release\n"
        "./target/release/quadc build diagram.quad -o diagram.svg"
    ),
    Bullets([
        "`quadc build` writes SVG, PDF, TikZ, JSON or plain text.",
        "`quadc fmt` rewrites a file in its canonical form.",
        "`quadc lint` counts what is worth reducing.",
        "`quadc suggest` offers an order that crosses fewer arrows.",
        "`quadc why <box>` tells you which statement decided where a box sits.",
    ]),

    Heading("Draw one with Claude"),
    Prose("This repository is a Claude Code plugin marketplace."),
    Code(
        "claude plugin marketplace add thomergil/quad\n"
        "claude plugin install quad@quad"
    ),
    Prose("The skill is `/quad:draw`."),
]

# The languages quad is one of. Each line says what quad took from that one. A credit that
# argues with the thing it credits has stopped being a credit, so none of them do.
KIN = [
    ("Graphviz", "https://graphviz.org/",
     "The one everything else gets measured against. DOT is where writing a graph and letting "
     "the tool place it came from, and quad's layering is a constrained version of its layered "
     "layout."),
    ("pikchr", "https://pikchr.org/",
     "A PIC-like language for diagrams in technical documentation, by the author of SQLite. "
     "Its case that a diagram belongs in the repository as text, and its habit of printing "
     "every example beside the picture it draws, are both taken up here."),
    ("PIC", "https://en.wikipedia.org/wiki/Pic_language",
     "Brian Kernighan's 1982 language, and the ancestor of most of this. You say how things "
     "relate and it works out the coordinates. That's the whole idea quad is built on."),
    ("D2", "https://d2lang.com/",
     "A modern text-to-diagram language with a great deal of polish, and the clearest recent "
     "argument that this kind of tool deserves real typography."),
    ("Mermaid", "https://mermaid.js.org/",
     "The one most people meet first, because it renders in Markdown wherever they already "
     "write. It set the expectation that a diagram is a fenced code block."),
    ("PlantUML", "https://plantuml.com/",
     "Two decades of covering every diagram anyone asked for, and the reason a plain-text "
     "diagram in a code review is a thing nobody blinks at."),
    ("nomnoml", "https://nomnoml.com/",
     "A small, sharp syntax that showed how little notation a readable diagram needs."),
    ("Structurizr DSL", "https://structurizr.com/",
     "Describes a system once and draws several views of it, which is the right answer to a "
     "problem quad does not attempt."),
    ("kroki", "https://kroki.io/",
     "One API in front of thirty of these languages, and the easiest way to try several before "
     "settling on one."),
    ("TikZ and PGF", "https://ctan.org/pkg/pgf",
     "The standard for figures in typeset documents. It's why quad emits TikZ, so a diagram "
     "can land in a paper set in that paper's own font."),
    ("Typst", "https://typst.app/",
     "A typesetting system with a language you can hold in your head, and it recompiles fast "
     "enough to watch. Different problem, same complaint about the incumbent."),
    ("TikZiT", "https://tikzit.github.io/",
     "A graphical editor that writes TikZ, for when the diagram really is easier to draw than "
     "to describe."),
]

# Where a reader goes next. Each name is a file in `docs/`, and the README links to it there.
# A blurb may name `{examples}` and `{parts}`, which the corpus answers for rather than anyone
# counting a directory by hand.
# The website reaches only what `site/` holds, so `travels` says which of them is copied in
# beside the page and which is linked on GitHub instead.
LINKS = [
    Link(
        "quad manual",
        "quad-book.pdf",
        "a tutorial in {examples} examples",
        travels=True,
    ),
    Link("quad language design", "quad-design.md"),
]
