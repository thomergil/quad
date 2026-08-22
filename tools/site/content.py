"""What the page says, once, for both the website and the README.

Two renderings of one page would drift the day someone fixed a sentence in whichever they had
open. So the page is a list of blocks here, and `build_site.py` turns the same list into HTML for
thomer.com and into Markdown for the repository's front page.

The shape follows what the diagram languages do on their own front pages — pikchr, PlantUML,
Mermaid, Graphviz, nomnoml, kroki — and what the general-purpose ones do — Zig, Roc, Gleam:

  * one sentence saying what this is, in the first line, in the form "X is a ... for ...";
  * a working example and the picture it draws, together, before anything is explained;
  * a few named things it does, each a heading and two declarative sentences, never a paragraph;
  * how to get it;
  * where to read more.

A `Figure` names a file in `examples/`. The picture is compiled from that file and the source
printed with it is that same file, so a figure cannot illustrate something the corpus no longer
does. `pair=True` draws it twice, with and without the one line its `# without:` header names,
which is how a statement a reader cannot see the absence of is made visible.
"""

from typing import NamedTuple

TITLE = "quad"
TAGLINE = (
    "quad is a small language for flow diagrams. You write the boxes and the arrows; quad "
    "works out where everything goes and lines it up."
)

DESCRIPTION = (
    "quad is a small language for flow diagrams. You write the boxes and the arrows; quad "
    "works out where everything goes and lines it up on a grid."
)


class Heading(NamedTuple):
    text: str


class Sub(NamedTuple):
    """A named thing quad does: a short heading and the sentences under it."""

    text: str
    body: str


class Prose(NamedTuple):
    text: str


class Figure(NamedTuple):
    """One example from the corpus, drawn and printed.

    Whether the source sits beside the picture or under it is not set here: it follows from how
    long the source's lines are and how tall the drawing is, which `build_site.py` works out.

    Every figure prints its source. What is printed is the text the picture was compiled from,
    never an edited version of it, so a reader can copy any drawing on the page and get it back.
    """

    name: str
    path: str
    caption: str
    alt: str
    pair: bool = False


class Code(NamedTuple):
    text: str


class Bullets(NamedTuple):
    items: list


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
        "first statement to the last line of SVG."
    ),
    Figure(
        "release",
        "examples/00-start/01-a-finished-diagram.quad",
        "A release pipeline.",
        alt="A release pipeline drawn as six boxes, the main path straight down the page and a "
            "red branch to one side",
    ),
    Prose(
        "`box`, `choice` and `end` draw the shapes. `->` draws an arrow, and a word after a "
        "colon labels it. `sameline` is what keeps the main path straight. `role error` marks "
        "the branch that goes wrong; the colour for it lives in a theme file."
    ),

    Heading("What you write"),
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
        "Three lanes, six shapes, an arrow back onto the box it left, and one red branch.",
        alt="An incident review drawn across three swimlanes",
    ),
    Figure(
        "checkout",
        "examples/11-worked/02-checkout.quad",
        "The recovery steps are a group running left to right inside a diagram running down.",
        alt="A checkout flow across three swimlanes, with a dashed recovery group running left "
            "to right",
    ),

    Heading("How does it work?"),
    Sub(
        "One box size",
        "quad measures every label with the real font and gives every box of a kind the same "
        "size. The boxes line up because they are the same box.",
    ),
    Sub(
        "No floating point",
        "Positions are whole grid units until the last step. Arrows meet boxes exactly, and two "
        "parallel runs stay parallel.",
    ),
    Sub(
        "Same file, same picture",
        "No hash ordering, no timestamps, one rounding rule. Commit a diagram and you only get "
        "a diff on the days you touched it.",
    ),
    Sub(
        "It refuses when it can't do both",
        "Ask for two things that can't both be true and quad stops and points at both lines. "
        "It won't quietly pick one and drop the other.",
    ),

    Heading("What it doesn't do"),
    Prose(
        "quad isn't a drawing program and it won't lay out an arbitrary graph. Hand it a "
        "hairball and you get a hairball. It draws flow diagrams: things that happen in an "
        "order, with branches, sometimes in lanes. If that's not what you have, use Graphviz."
    ),
    Prose(
        "There's no editor, no live preview and no web playground. You write a file and run a "
        "compiler."
    ),

    Heading("Related work"),
    Prose(
        "All of these are older, better documented and more capable than quad, and quad took "
        "something from every one of them. If you want a diagram today, start here."
    ),
    Kin(),

    Heading("Get it"),
    Code(
        "git clone <this repository> && cd quad\n"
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

# Where a reader goes next. The href is resolved by each rendering, since the two sit at
# different depths.
LINKS = [
    ("The manual", "quad-book.pdf", "A tutorial, front to back: 133 worked examples over 13 parts."),
    ("The design", "quad-design.html", "What the language promises, invariant by invariant."),
    ("Ten figures", "quad-examples.pdf", "Ten diagrams drawn on the grid that produced them."),
]
