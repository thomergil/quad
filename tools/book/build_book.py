"""Builds the quad example book.

Runs `quadc build -f json` over every example, then draws each page from the geometry quadc
produced. Nothing here decides where anything goes: the coordinates are quad's, in whole grid
units, and this only multiplies them by the grid's unit the way a backend does.

Text is drawn character by character at the offsets `measure` recorded, with the same face, so
what paints the text is what measured it.

Run it from the repository root:

    python3 -m venv .venv && .venv/bin/pip install reportlab
    cargo build -p quadc
    .venv/bin/python tools/book/build_book.py

It writes docs/quad-book.pdf.
"""

import json
import os
from typing import NamedTuple
import subprocess
import tempfile
import sys

from reportlab import rl_config
from reportlab.lib.pagesizes import A4
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas

# Two runs of this script must give the same bytes, the way quadc's own output does.
rl_config.invariant = 1

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from corpus import read_example, shorn  # noqa: E402  (after the path is set)

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
EXAMPLES = os.path.join(ROOT, "examples")
PREFACE = os.path.join(EXAMPLES, "PREFACE.md")
REFERENCE = os.path.join(EXAMPLES, "REFERENCE.md")
QUADC = os.path.join(ROOT, "target", "debug", "quadc")
OUTPUT = os.path.join(ROOT, "docs", "quad-book.pdf")

# Every face the book sets is a file it embeds, so the PDF reads the same wherever it is opened.
# The three faces built into PDF are names rather than files, and a reader that has none of them
# substitutes: the source listings came out in whatever the viewer chose, which is where `->` and
# `~>` stopped being tellable apart. The body face is also the one quadc measured the diagrams
# with, so a word in the prose and the same word in a box are set identically.
FONTS = "/usr/share/fonts/truetype/dejavu"
BODY = "DejaVuSans"
BOLD = "DejaVuSans-Bold"
MONO = "DejaVuSansMono"
FACES = {
    BODY: os.path.join(FONTS, "DejaVuSans.ttf"),
    BOLD: os.path.join(FONTS, "DejaVuSans-Bold.ttf"),
    MONO: os.path.join(FONTS, "DejaVuSansMono.ttf"),
}
FACE = FACES[BODY]

PAGE_WIDTH, PAGE_HEIGHT = A4
MARGIN = 56.0

INK = (0.11, 0.12, 0.14)
MUTED = (0.44, 0.46, 0.50)
FAINT = (0.86, 0.87, 0.89)
RULE = (0.80, 0.81, 0.83)

# The ink a role is drawn in. The source says what a thing is; this decides how it looks, which is
# the theme's job rather than the diagram's.
def rgb(hex_color):
    """A color quadc resolved, as reportlab wants it."""
    digits = hex_color.lstrip("#")
    return tuple(int(digits[at : at + 2], 16) / 255.0 for at in (0, 2, 4))


def fail(message):
    print(message, file=sys.stderr)
    raise SystemExit(1)


def check_prerequisites():
    if not os.path.isfile(QUADC):
        fail(f"{QUADC} is not there. Run `cargo build -p quadc` first.")
    if not os.path.isdir(EXAMPLES):
        fail(f"{EXAMPLES} is not there.")
    if not os.path.isfile(PREFACE):
        fail(f"{PREFACE} is not there. It is the book's opening page.")
    if not os.path.isfile(REFERENCE):
        fail(f"{REFERENCE} is not there. It is the book's closing page.")
    for name, path in FACES.items():
        if not os.path.isfile(path):
            fail(f"{path} is not there. The book embeds it to set {name}.")


def register_faces():
    for name, path in FACES.items():
        pdfmetrics.registerFont(TTFont(name, path))
    return BODY


# ------------------------------------------------------------------ the corpus


class Part(NamedTuple):
    """One part of the book: its title, the sentence that opens it, and its examples."""

    name: str
    opener: object
    examples: list


class Example(NamedTuple):
    """One page's worth: what the book prints, and what quadc made of it."""

    title: str
    note: str
    about: str
    body: str
    theme: object
    layout: dict
    shorn: object
    see: object
    path: str


def corpus():
    """Every part, in directory order, each with its examples in filename order."""
    parts = []
    for folder in sorted(os.listdir(EXAMPLES)):
        directory = os.path.join(EXAMPLES, folder)
        if not os.path.isdir(directory):
            continue
        part_file = os.path.join(directory, "PART.md")
        # A part is a title and one sentence saying what it is for. A reader arriving at a new
        # part should not have to infer that from the first example in it.
        name, opener = folder, None
        if os.path.isfile(part_file):
            said = open(part_file).read().strip().split("\n\n", 1)
            name = said[0].strip()
            opener = said[1].strip().replace("\n", " ") if len(said) > 1 else None
        examples = []
        for entry in sorted(os.listdir(directory)):
            if entry.endswith(".quad"):
                path = os.path.join(directory, entry)
                title, note, about, without, see, theme, body = read_example(path)
                printed = None
                if theme:
                    # The file as it stands, not an edit of it: the page has to print what the
                    # picture was made from.
                    printed = (os.path.basename(theme), open(theme).read().strip("\n"))
                pair = None
                if without:
                    kept = shorn(body, without)
                    if kept is None:
                        fail(f"{entry}: `# without: {without}` names no line of the source")
                    pair = (without, geometry(entry, kept, theme))
                examples.append(
                    Example(
                        title, note, about, body, printed,
                        geometry(entry, body, theme), pair, see, f"{folder}/{entry}",
                    )
                )
        parts.append(Part(name, opener, examples))
    return parts


def geometry(name, body, theme=None):
    """The layout quadc produced from the source this page prints, as JSON.

    The text the page shows is what gets compiled, written out and handed to quadc, so the drawing
    on a page cannot be of anything but the source on it.
    """
    with tempfile.TemporaryDirectory() as scratch:
        source = os.path.join(scratch, "page.quad")
        with open(source, "w") as file:
            file.write(body + "\n")
        command = [QUADC, "build", source, "-f", "json"]
        if theme:
            command += ["--theme", theme]
        result = subprocess.run(command, capture_output=True, text=True)
    if result.returncode != 0:
        fail(f"{name} did not compile:\n{result.stderr}")
    return json.loads(result.stdout)


# ------------------------------------------------------------------ drawing a diagram


class Diagram:
    """Draws one diagram's geometry at a chosen scale, inside a box on the page."""

    def __init__(self, c, layout, face):
        self.c = c
        self.layout = layout
        self.face = face
        self.unit = layout["unit"] / 1000.0
        self.scale = 1.0
        self.origin = (0.0, 0.0)

    def size(self):
        return self.layout["width"] * self.unit, self.layout["height"] * self.unit

    def fit(self, left, top, width, height):
        """Places the diagram at the top of the box, centered across it and shrunk to fit."""
        natural_width, natural_height = self.size()
        if natural_width <= 0 or natural_height <= 0:
            self.scale = 1.0
            natural_width = max(natural_width, 1.0)
            natural_height = max(natural_height, 1.0)
        self.scale = min(1.0, width / natural_width, height / natural_height)
        drawn_width = natural_width * self.scale
        drawn_height = natural_height * self.scale
        self.origin = (left + (width - drawn_width) / 2.0, top)
        return drawn_width, drawn_height

    def x(self, units):
        return self.origin[0] + units * self.unit * self.scale

    def y(self, units):
        # quad's origin is the top left; a PDF page counts up from the bottom.
        return self.origin[1] - units * self.unit * self.scale

    def ink(self, thing):
        """The ink quadc resolved for one node or edge, against the theme it was handed."""
        drawn = thing["ink"]
        return {
            "stroke": rgb(drawn["stroke"]),
            "fill": rgb(drawn["fill"]),
            "text": rgb(drawn["text"]),
            "width": drawn["width"] / 1000.0,
            "dash": drawn["dash"] / 1000.0,
            "dashed": drawn["dashed"],
        }

    def draw(self):
        self.diagram_title()
        for lane in self.layout["lanes"]:
            self.band(lane, self.layout["lanes"].index(lane))
        for group in self.layout["groups"]:
            self.group(group)
        for edge in self.layout["edges"]:
            self.edge(edge)
        for node in self.layout["nodes"]:
            self.node(node)

    def diagram_title(self):
        """The name a diagram gave itself, in the band at the head of the page."""
        line = self.layout.get("title")
        if not line:
            return
        self.c.setFillColorRGB(*INK)
        self.run(line, self.points(self.layout["titleSize"]))

    def caption(self, line, color):
        """A lane's title or a group's label, where quadc put it."""
        if not line:
            return
        self.c.setFillColorRGB(*rgb(color))
        self.run(line, self.points(self.layout["labelSize"]))

    def band(self, lane, index):
        style = self.layout["style"]
        self.c.setFillColorRGB(*rgb(style["lane"] if index % 2 == 0 else style["page"]))
        self.c.rect(
            self.x(lane["x"]),
            self.y(lane["y"] + lane["h"]),
            lane["w"] * self.unit * self.scale,
            lane["h"] * self.unit * self.scale,
            stroke=0,
            fill=1,
        )
        self.caption(lane.get("title"), style["group"])

    def group(self, group):
        style = self.layout["style"]
        run = max(1.0, style["dash"] / 1000.0 * self.scale)
        self.c.setStrokeColorRGB(*rgb(style["group"]))
        self.c.setLineWidth(max(0.4, style["rule"] / 1000.0 * self.scale))
        self.c.setDash([run, run], 0)
        self.c.rect(
            self.x(group["x"]),
            self.y(group["y"] + group["h"]),
            group["w"] * self.unit * self.scale,
            group["h"] * self.unit * self.scale,
            stroke=1,
            fill=0,
        )
        self.c.setDash()
        label = group.get("label")
        if label:
            size = self.points(self.layout["labelSize"])
            left = self.origin[0] + self.points(label["left"])
            baseline = self.origin[1] - self.points(label["baseline"])
            self.c.setFillColorRGB(*rgb(style["page"]))
            self.c.rect(left - 2, baseline - size * 0.25, self.points(label["width"]) + 4,
                        size * 1.2, stroke=0, fill=1)
            self.caption(label, style["group"])

    def node(self, node):
        ink = self.ink(node)
        left, top = self.x(node["x"]), self.y(node["y"])
        width = node["w"] * self.unit * self.scale
        height = node["h"] * self.unit * self.scale
        bottom = top - height
        self.c.setStrokeColorRGB(*ink["stroke"])
        self.c.setFillColorRGB(*ink["fill"])
        self.c.setLineWidth(max(0.5, ink["width"] * self.scale))

        outline = node["outline"]
        if outline["kind"] == "rect":
            self.c.rect(left, bottom, width, height, stroke=1, fill=1)
        elif outline["kind"] == "stadium":
            radius = outline["radius"] * self.unit * self.scale
            self.c.roundRect(left, bottom, width, height, radius, stroke=1, fill=1)
        else:
            self.polygon([(self.x(px), self.y(py)) for px, py in outline["points"]], ink)
        self.label(node, ink, left, top, width, height)

    def polygon(self, points, ink):
        path = self.c.beginPath()
        path.moveTo(*points[0])
        for point in points[1:]:
            path.lineTo(*point)
        path.close()
        self.c.setStrokeColorRGB(*ink["stroke"])
        self.c.setFillColorRGB(*ink["fill"])
        self.c.drawPath(path, stroke=1, fill=1)

    def points(self, thousandths):
        """A length quadc measured in points, at the scale this diagram is drawn at."""
        return thousandths / 1000.0 * self.scale

    def run(self, line, size):
        """Draws each character where quadc measured it."""
        offsets = line["offsets"]
        if not offsets:
            return
        self.c.setFont(self.face, size)
        start = self.origin[0] + self.points(line["left"])
        baseline = self.origin[1] - self.points(line["baseline"])
        for character, offset in zip(line["text"], offsets):
            self.c.drawString(start + self.points(offset), baseline, character)

    def label(self, node, ink, left, top, width, height):
        size = self.points(self.layout["fontSize"])
        self.c.setFillColorRGB(*ink["text"])
        for line in node["lines"]:
            self.run(line, size)

    def edge(self, edge):
        ink = self.ink(edge)
        points = edge["points"]
        if len(points) < 2:
            return
        self.c.setStrokeColorRGB(*ink["stroke"])
        self.c.setLineWidth(max(0.5, ink["width"] * self.scale))
        run = max(1.0, ink["dash"] * self.scale)
        self.c.setDash([run, run], 0) if edge["dashed"] or ink["dashed"] else self.c.setDash()
        turn = edge.get("turn")
        if turn:
            self.arc(turn, points)
        elif edge.get("path") is not None:
            self.stroke(points[0], edge["path"])
        else:
            path = self.c.beginPath()
            path.moveTo(self.x(points[0][0]), self.y(points[0][1]))
            for px, py in points[1:]:
                path.lineTo(self.x(px), self.y(py))
            self.c.drawPath(path)
        self.c.setDash()
        for head in edge["heads"]:
            self.polygon(
                [
                    (self.origin[0] + self.points(px), self.origin[1] - self.points(py))
                    for px, py in head
                ],
                {"stroke": ink["stroke"], "fill": ink["stroke"]},
            )
        self.edge_label(edge, ink)

    def stroke(self, start, pieces):
        """A route whose corners the theme eased: quad's own path, drawn piece by piece.

        A piece that names a corner is a quadratic curve turning at it, and reportlab draws
        cubics, so `toward` raises the one to the other.
        """
        path = self.c.beginPath()
        at = start
        path.moveTo(self.x(at[0]), self.y(at[1]))
        for piece in pieces:
            to = piece["to"]
            corner = piece.get("corner")
            if corner is None:
                path.lineTo(self.x(to[0]), self.y(to[1]))
            else:
                first = self.toward(at, corner)
                second = self.toward(to, corner)
                path.curveTo(*first, *second, self.x(to[0]), self.y(to[1]))
            at = to
        self.c.drawPath(path)

    def toward(self, end, corner):
        """A cubic's control point: two thirds of the way from one end of the curve to its corner.

        The file carries the quadratic, which is the geometry quad decided; raising it to the
        cubic reportlab draws is this tool's own step, the way drawing a circle with reportlab's
        arc is. The two agree to the point that either can draw.
        """
        return (
            self.x(end[0] + (corner[0] - end[0]) * 2 / 3),
            self.y(end[1] + (corner[1] - end[1]) * 2 / 3),
        )

    def arc(self, turn, quarters):
        """A round self-loop: the circle quadc named, drawn a quarter at a time."""
        center, radius = turn["center"], turn["radius"]
        box = (
            self.x(center[0] - radius),
            self.y(center[1] + radius),
            self.x(center[0] + radius),
            self.y(center[1] - radius),
        )
        # reportlab counts angles the way the flipped page does, so a turn that runs anticlockwise
        # on the page runs anticlockwise here.
        start = self.angle(center, quarters[0])
        path = self.c.beginPath()
        # `arc` starts the path where the sweep starts; `arcTo` would draw a line to it first.
        path.arc(*box, start, -270 if turn["clockwise"] else 270)
        self.c.drawPath(path)

    @staticmethod
    def angle(center, at):
        """Where a quarter point of a circle stands, in whole degrees on reportlab's axis."""
        across = (at[0] > center[0]) - (at[0] < center[0])
        down = (at[1] > center[1]) - (at[1] < center[1])
        if across > 0:
            return 0
        if down < 0:
            return 90
        if across < 0:
            return 180
        return 270

    def edge_label(self, edge, ink):
        """Draws an edge's label where the compiler put it: beside the line, never across it."""
        line = edge.get("labelLine")
        if not line:
            return
        self.c.setFillColorRGB(*ink["text"])
        self.run(line, self.points(self.layout["labelSize"]))




# ------------------------------------------------------------------ the book


def wrap(text, font, size, width):
    lines, current = [], ""
    for word in text.split():
        candidate = f"{current} {word}".strip()
        if pdfmetrics.stringWidth(candidate, font, size) <= width or not current:
            current = candidate
        else:
            lines.append(current)
            current = word
    if current:
        lines.append(current)
    return lines


def words_of(text):
    """Every word of a sentence, as the pieces it is set in.

    A keyword is written between backticks, the way it is everywhere else in this repository, and
    the book sets it in bold — a sentence naming four keywords is unreadable without it. A word is
    kept whole so that punctuation stays against the word it follows: `left`, is one word of two
    pieces, not a keyword and a stray comma.
    """
    words, code = [], False
    for run in text.split():
        parts = run.split("`")
        pieces, at = [], code
        for index, piece in enumerate(parts):
            if piece:
                pieces.append((piece, at))
            # One flip per backtick, and there is one fewer backtick than there are parts.
            if index < len(parts) - 1:
                at = not at
        code = at
        if pieces:
            words.append(pieces)
    return words


def word_width(word, size):
    return sum(pdfmetrics.stringWidth(t, BOLD if code else BODY, size) for t, code in word)


def wrap_marked(text, size, width):
    """The same greedy fill as `wrap`, over words that may be set in more than one face."""
    space = pdfmetrics.stringWidth(" ", BODY, size)
    lines, line, used = [], [], 0.0
    for word in words_of(text):
        drawn = word_width(word, size)
        gap = space if line else 0.0
        if line and used + gap + drawn > width:
            lines.append(line)
            line, used, gap = [], 0.0, 0.0
        line.append(word)
        used += gap + drawn
    if line:
        lines.append(line)
    return lines


def draw_marked(c, left, y, line, size):
    """One wrapped line, word by word and piece by piece."""
    space = pdfmetrics.stringWidth(" ", BODY, size)
    x = left
    for word in line:
        for text, code in word:
            face = BOLD if code else BODY
            c.setFont(face, size)
            c.drawString(x, y, text)
            x += pdfmetrics.stringWidth(text, face, size)
        x += space


def starts_at(parts):
    """The page each part opens on, counted the way the book is built.

    Pagination is decided before anything is drawn, so the contents can name a page rather than
    leaving a reader to hunt for one.
    """
    page, opens = 2, []
    for part in parts:
        opens.append(page)
        page += len(pages_of(part.examples))
    return opens


def pages_by_path(parts):
    """Which page each example lands on, by its path under `examples/`."""
    where, page = {}, 2
    for part in parts:
        for held in pages_of(part.examples):
            for example in held:
                where[example.path] = page
            page += 1
    return where


def cover(c, count, parts):
    c.setFillColorRGB(*MUTED)
    c.setFont(BOLD, 8)
    c.drawString(MARGIN, PAGE_HEIGHT - MARGIN, "THE QUAD EXAMPLE BOOK")
    c.setFillColorRGB(*INK)
    c.setFont(BOLD, 26)
    c.drawString(MARGIN, PAGE_HEIGHT - MARGIN - 40, "quad, one example at a time")
    c.setStrokeColorRGB(*RULE)
    c.setLineWidth(0.7)
    c.line(MARGIN, PAGE_HEIGHT - MARGIN - 56, PAGE_WIDTH - MARGIN, PAGE_HEIGHT - MARGIN - 56)

    y = PAGE_HEIGHT - MARGIN - 82
    width = PAGE_WIDTH - 2 * MARGIN - 150
    # The preface lives with the corpus, not here, so that one test can hold every word the
    # book puts in front of a reader to the same standard.
    paragraphs = [
        paragraph.format(count=count)
        for paragraph in open(PREFACE).read().strip().split("\n\n")
    ]
    c.setFillColorRGB(*INK)
    for paragraph in paragraphs:
        for line in wrap(paragraph, BODY, 10.5, width):
            c.setFont(BODY, 10.5)
            c.drawString(MARGIN, y, line)
            y -= 15
        y -= 8

    y -= 18
    c.setFillColorRGB(*MUTED)
    c.setFont(BOLD, 7.5)
    c.drawString(MARGIN, y, "CONTENTS")
    y -= 18
    for index, (part, opens) in enumerate(zip(parts, starts_at(parts)), start=1):
        c.setFillColorRGB(*MUTED)
        c.setFont(MONO, 9)
        c.drawString(MARGIN, y, f"{index}")
        c.setFillColorRGB(*INK)
        c.setFont(BODY, 11)
        c.drawString(MARGIN + 20, y, part.name)
        c.setFillColorRGB(*MUTED)
        c.setFont(BODY, 9)
        c.drawRightString(MARGIN + 268, y, f"{len(part.examples)} examples")
        c.setFont(MONO, 9)
        c.setFont(BODY, 9)
        c.drawRightString(MARGIN + 320, y, f"page {opens}")
        y -= 17
    c.showPage()


def folio(c):
    """The page's own number, which is how a reader refers to it.

    Said in words. An example carries a bare number of its own a few lines below this one, and
    two bare numbers in one face at one corner are a reader's problem rather than a designer's.
    """
    c.setFillColorRGB(*MUTED)
    c.setFont(BODY, 7.5)
    c.drawString(MARGIN, PAGE_HEIGHT - MARGIN, f"Page {c.getPageNumber()}")


def code_block(c, top, heading, text):
    """A headed block of source, and the y the next block starts from."""
    c.setFillColorRGB(*MUTED)
    c.setFont(BOLD, 7)
    c.drawString(MARGIN, top, heading)
    line_y = top - 14
    c.setFillColorRGB(*INK)
    c.setFont(MONO, 8.4)
    for line in text.splitlines():
        c.drawString(MARGIN, line_y, line)
        line_y -= 10.4
    return line_y


COLUMN = PAGE_WIDTH - 2 * MARGIN
# The tallest a diagram is drawn on a page it shares. A picture bigger than this is shrunk, which
# is what lets several related examples read as one page rather than one running over.
TALLEST_SHARED = 210.0
# The air between one example and the next on a shared page, measured from the bottom of one
# diagram to the baseline of the next title. Enough that the title's capitals stand clear of the
# picture above them rather than under its last line.
BETWEEN = 34.0


def blocks(note, about, body, theme, seen=None):
    """How far the diagram's own top sits below the heading, and the prose above it.

    The number is the sum of the same steps `example_block` takes on its way down, so what the
    paginator measures and what the drawing does cannot differ.
    """
    lines = wrap_marked(note, 10, COLUMN)
    said = wrap_marked(about, 9.5, COLUMN) if about else []
    height = 92 + len(lines) * 13.5 + len(said) * 12.5 + len(body.splitlines()) * 10.4
    if said:
        height += 6
    if seen:
        height += 16
    if theme:
        height += 34 + len(theme[1].splitlines()) * 10.4
    return height, lines, said


def measure(example, seen=None):
    """How tall one example wants to be, heading through diagram."""
    note, about, body, theme, layout, shorn = (
        example.note, example.about, example.body, example.theme, example.layout, example.shorn
    )
    above, _, _ = blocks(note, about, body, theme, seen)
    # Two drawings share the width, so each gets half of it and the taller decides the height.
    width = (COLUMN - 24) / 2 if shorn else COLUMN
    tallest = 0.0
    for drawn in [layout] + ([shorn[1]] if shorn else []):
        natural_width = drawn["width"] * drawn["unit"] / 1000.0
        natural_height = drawn["height"] * drawn["unit"] / 1000.0
        scale = min(1.0, width / max(natural_width, 1.0))
        tallest = max(tallest, natural_height * scale)
    return above + min(tallest, TALLEST_SHARED) + (14 if shorn else 0)


def pages_of(examples):
    """Consecutive examples of one part, gathered into the pages they fit on.

    Only neighbors share a page. They are the ones that belong together — a part reads in order,
    and two examples side by side on one page are the pair a reader was already comparing.
    """
    room = PAGE_HEIGHT - 2 * MARGIN - 20
    pages, page, left = [], [], room
    for example in examples:
        wanted = measure(example)
        if page and wanted > left:
            pages.append(page)
            page, left = [], room
        page.append(example)
        left -= wanted + BETWEEN
    if page:
        pages.append(page)
    return pages


def example_block(c, top, number, example, seen, face, height):
    """Draws one example from `top` down, and returns the y it ended at."""
    title, note, about, body, theme, layout, shorn = (
        example.title, example.note, example.about, example.body,
        example.theme, example.layout, example.shorn,
    )
    c.setFillColorRGB(*MUTED)
    c.setFont(MONO, 7.5)
    c.drawString(MARGIN, top, f"{number:03d}")
    c.setFillColorRGB(*INK)
    c.setFont(BOLD, 13)
    c.drawString(MARGIN + 26, top, title)
    c.setStrokeColorRGB(*RULE)
    c.setLineWidth(0.6)
    c.line(MARGIN, top - 10, PAGE_WIDTH - MARGIN, top - 10)

    above, lines, said = blocks(note, about, body, theme, seen)
    y = top - 26
    c.setFillColorRGB(*INK)
    for line in lines:
        draw_marked(c, MARGIN, y, line, 10)
        y -= 13.5
    # The paragraph an example carries where it introduces a keyword, set smaller and grayer than
    # the note above it: the note says what this diagram shows, this says what the word means.
    if said:
        y -= 6
        c.setFillColorRGB(*MUTED)
        for line in said:
            draw_marked(c, MARGIN, y, line, 9.5)
            y -= 12.5
        c.setFillColorRGB(*INK)

    # Where an example points at another, the page it is on is worked out at pagination rather
    # than written down, so it cannot go stale.
    if seen:
        y -= 4
        c.setFillColorRGB(*MUTED)
        c.setFont(BOLD, 7)
        c.drawString(MARGIN, y, "SEE ALSO")
        c.setFont(BODY, 9.5)
        c.drawString(MARGIN + 52, y, f"{seen[0]}, page {seen[1]}")
        c.setFillColorRGB(*INK)
        y -= 12

    line_y = code_block(c, y - 16, "SOURCE", body)
    # The page has to carry everything the picture was made from. Where an example names a theme,
    # that file is as much an input as the source, so it is printed beside it.
    if theme:
        line_y = code_block(c, line_y - 20, f"THEME  {theme[0]}", theme[1])

    diagram_top = line_y - 22
    c.setFillColorRGB(*MUTED)
    c.setFont(BOLD, 7)
    c.drawString(MARGIN, diagram_top, "DIAGRAM")
    box_top = diagram_top - 14
    room = max(height - above, 40)
    if not shorn:
        diagram = Diagram(c, layout, face)
        diagram.fit(MARGIN, box_top, COLUMN, room)
        diagram.draw()
        return top - height

    # The same graph twice: as written, and with one line taken out. A statement a reader cannot
    # see the absence of teaches nothing.
    half = (COLUMN - 24) / 2
    for at, (caption_text, drawn) in enumerate(
        [("as written", layout), (f"without  {shorn[0]}", shorn[1])]
    ):
        left = MARGIN + at * (half + 24)
        c.setFillColorRGB(*MUTED)
        c.setFont(MONO, 7)
        c.drawString(left, box_top - 2, caption_text)
        diagram = Diagram(c, drawn, face)
        diagram.fit(left, box_top - 14, half, room - 14)
        diagram.draw()
    return top - height


def example_page(c, part, page, first, face, where, titles, opens=False):
    """One page of related examples, numbered from `first`.

    `opens` marks the first page of a part, which carries the sentence saying what the part is
    for. The pages after it carry only the running head, so the sentence is read once.
    """
    folio(c)
    c.setFillColorRGB(*MUTED)
    c.setFont(BOLD, 7.5)
    c.drawRightString(PAGE_WIDTH - MARGIN, PAGE_HEIGHT - MARGIN, part.name.upper())
    # Each example already carries a rule under its own title, so nothing is drawn between two:
    # a second rule that close to the first reads as a mistake rather than as a division.
    top = PAGE_HEIGHT - MARGIN - 20
    if opens and part.opener:
        c.setFillColorRGB(*MUTED)
        for line in wrap(part.opener, BODY, 10, COLUMN):
            c.setFont(BODY, 10)
            c.drawString(MARGIN, top, line)
            top -= 14
        top -= 12
    for at, example in enumerate(page):
        seen = None
        if example.see:
            if example.see not in where:
                fail(f"{example.path}: `# see: {example.see}` names no example")
            seen = (titles[example.see], where[example.see])
        # An example with the page to itself gets the whole of it. The cap on a diagram is there
        # to stop one picture crowding out the examples beside it, and there are none here.
        height = top - MARGIN if len(page) == 1 else measure(example, seen)
        top = example_block(c, top, first + at, example, seen, face, height) - BETWEEN
    c.showPage()


def reference(c):
    """The card at the back: every statement, one line each.

    A tutorial a reader cannot look anything up in afterwards gets read once. The lines come from
    `examples/REFERENCE.md`, so the words on this page are held to the same standard as the rest
    of the book by the same test.
    """
    said = open(REFERENCE).read().strip().split("\n")
    lead = []
    while said and not said[0].startswith("#"):
        lead.append(said.pop(0))

    folio(c)
    c.setFillColorRGB(*MUTED)
    c.setFont(BOLD, 7.5)
    c.drawRightString(PAGE_WIDTH - MARGIN, PAGE_HEIGHT - MARGIN, "REFERENCE")
    c.setFillColorRGB(*INK)
    c.setFont(BOLD, 15)
    y = PAGE_HEIGHT - MARGIN - 30
    c.drawString(MARGIN, y, "Every statement")
    y -= 10
    c.setStrokeColorRGB(*RULE)
    c.setLineWidth(0.7)
    c.line(MARGIN, y, PAGE_WIDTH - MARGIN, y)
    y -= 20

    c.setFillColorRGB(*MUTED)
    for line in wrap_marked(" ".join(w for w in lead if w.strip()), 9.5, COLUMN):
        draw_marked(c, MARGIN, y, line, 9.5)
        y -= 12.5
    y -= 8

    # The keyword column is as wide as the widest keyword, so the descriptions all start together.
    entries = [line for line in said if "|" in line]
    gap = max(pdfmetrics.stringWidth(line.split("|")[0].strip(), MONO, 8.2) for line in entries)
    gap += 14

    for line in said:
        if y < MARGIN + 40:
            c.showPage()
            folio(c)
            c.setFillColorRGB(*MUTED)
            c.setFont(BOLD, 7.5)
            c.drawRightString(PAGE_WIDTH - MARGIN, PAGE_HEIGHT - MARGIN, "REFERENCE")
            y = PAGE_HEIGHT - MARGIN - 30
        if line.startswith("## "):
            y -= 6
            c.setFillColorRGB(*INK)
            c.setFont(BOLD, 9.5)
            c.drawString(MARGIN, y, line[3:])
            y -= 15
            continue
        if "|" not in line:
            continue
        keyword, says = (side.strip() for side in line.split("|", 1))
        c.setFillColorRGB(*INK)
        c.setFont(MONO, 8.2)
        c.drawString(MARGIN, y, keyword)
        c.setFillColorRGB(*MUTED)
        wrapped = wrap_marked(says, 9, COLUMN - gap)
        for at, run in enumerate(wrapped):
            draw_marked(c, MARGIN + gap, y - at * 11.5, run, 9)
        y -= 11.5 * max(1, len(wrapped)) + 2.5
    c.showPage()


def main():
    check_prerequisites()
    face = register_faces()
    parts = corpus()
    count = sum(len(part.examples) for part in parts)

    os.makedirs(os.path.dirname(OUTPUT), exist_ok=True)
    # A canvas opens on Helvetica and writes it into the first page's resources whether or not
    # anything is set in it, which leaves one unembedded face in a book that otherwise carries
    # all of its own.
    c = canvas.Canvas(OUTPUT, pagesize=A4, initialFontName=BODY)
    c.setTitle("The quad example book")
    c.setAuthor("quadc")

    cover(c, count, parts)
    number = 0
    where = pages_by_path(parts)
    titles = {e.path: e.title for part in parts for e in part.examples}
    for part in parts:
        for at, page in enumerate(pages_of(part.examples)):
            example_page(c, part, page, number + 1, face, where, titles, opens=at == 0)
            number += len(page)
    reference(c)
    c.save()
    print(f"wrote {OUTPUT}: {count} examples over {len(parts)} parts")


main()
