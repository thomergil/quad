"""Builds the quad page for thomer.com and the repository's README from one source.

    python3 tools/site/build_site.py

It compiles every figure with quadc, rasterises the SVG, and writes:

    site/index.html   a Template Toolkit page, to be rsynced to website/src/quad/
    site/img/*.png    the drawings that page and the README both show
    site/*.pdf        every file the page links to that the website has to serve itself
    README.md         the same page as Markdown, for whoever lands on the repository

The website's own `make build` runs `rsync -av --delete <this repository>/site/ src/quad/`, and
its ttree pass wraps `index.html` in the site's header and footer. Nothing else in this
repository reaches thomer.com, which is why the page's onward links are absolute GitHub URLs and
why every drawing it shows is a PNG: ttree copies those through and would try to process an SVG
as a template.

The prose is in `content.py` and appears here in neither form. Two copies of a paragraph is two
paragraphs to fix.
"""

import html
import os
import re
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from corpus import read_example, shorn, size  # noqa: E402  (after the path is set)

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from content import PAGE, LINKS, TITLE, TAGLINE, REPO, REPO_LINE  # noqa: E402
from content import Bullets, Code, Figure, Heading, Kin, Prose  # noqa: E402
from content import KIN  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
QUADC = os.path.join(ROOT, "target", "debug", "quadc")
THEME = os.path.join(ROOT, "theme.toml")
SITE = os.path.join(ROOT, "site")
IMAGES = os.path.join(SITE, "img")
README = os.path.join(ROOT, "README.md")

# Drawn at twice the width it is shown at, so the picture stays sharp on a dense screen. The site
# is 720 points wide and every drawing is set to fit that.
SCALE = 2

# A half-column's capacity, for deciding whether a source can sit beside its picture. The site
# column is 720 points wide; a figure set in two takes half of it less the gap between them, and
# the source is set at 0.78em of a 16px body in a monospaced face.
HALF = 340
CODE_LINE = 19
CODE_CHAR = 7.5

# The dates the site's footer prints. The page is written by this builder, so the day it last
# changed is the day its source last changed, which git knows and nobody has to remember.
CREATED = "2026/08/22"

COFFEE_BUTTON = (
    '<a href="https://www.buymeacoffee.com/thomer">'
    '<img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" '
    'alt="Buy me a coffee" width="170"></a>'
)

# Where the website sends a reader for a file that stays in the repository. `make public` copies
# `dst/` and nothing else, so a relative link from the page would be a 404.
DOCS = f"{REPO}/blob/main/docs/"


def fail(message):
    print(message, file=sys.stderr)
    raise SystemExit(1)


def check_prerequisites():
    if not os.path.isfile(QUADC):
        fail(f"{QUADC} is not there. Run `cargo build -p quadc` first.")
    if shutil.which("rsvg-convert") is None:
        fail("rsvg-convert is not on the path. Install librsvg2-bin.")


# ------------------------------------------------------------------ drawing


def draw(source, out, theme=None):
    """Compiles the source to SVG and rasterises it to `out`.

    The text the page prints is what gets compiled, written out and handed to quadc, so a drawing
    cannot be of anything but the source beside it.

    A figure may name its own theme, and quadc takes one theme rather than a stack of them, so
    that file is the whole of it. It can still be two lines: the house theme says what the
    built-in one says, which a test holds, so a theme naming one key differs from the rest of the
    page in that key alone.
    """
    with tempfile.TemporaryDirectory() as scratch:
        quad = os.path.join(scratch, "figure.quad")
        svg = os.path.join(scratch, "figure.svg")
        with open(quad, "w") as file:
            file.write(source + "\n")
        built = subprocess.run(
            [QUADC, "build", quad, "--theme", theme or THEME, "-o", svg],
            capture_output=True,
            text=True,
        )
        if built.returncode != 0:
            fail(f"a figure did not compile:\n{built.stderr}")
        rendered = subprocess.run(
            ["rsvg-convert", "-z", str(SCALE), "-b", "white", svg, "-o", out],
            capture_output=True,
            text=True,
        )
        if rendered.returncode != 0:
            fail(f"rsvg-convert failed on {out}:\n{rendered.stderr}")


def beside(source, shot):
    """Whether this source can sit next to its picture rather than under it.

    Two things rule it out: a line too long for half the column, which would be cut off or force
    the reader to scroll a code block sideways, and a source taller than the drawing beside it,
    which leaves the picture stranded in a column of white. Both are measured rather than judged,
    so a figure cannot be marked `beside` and then quietly outgrow it.
    """
    lines = source.splitlines()
    if max(len(line) for line in lines) * CODE_CHAR > HALF - 32:
        return False
    width, height = png_size(shot)
    return len(lines) * CODE_LINE + 32 <= HALF * height / width * 1.35


def png_size(path):
    """The pixel size in a PNG's header, which is all this needs and costs no dependency."""
    with open(path, "rb") as file:
        header = file.read(24)
    if header[:8] != b"\x89PNG\r\n\x1a\n" or header[12:16] != b"IHDR":
        fail(f"{path} is not a PNG")
    return int.from_bytes(header[16:20], "big"), int.from_bytes(header[20:24], "big")


def figures():
    """Every figure's drawing, written into `site/img`, keyed by the name it is asked for by.

    The directory is emptied first. Anything left there is the drawing of a figure that
    has since been renamed or dropped, and rsync would go on publishing it.

    A figure drawn twice keeps its two drawings in `sides`, one entry each: the image, the label
    under it, its alt text, and the theme printed with it where the two drawings differ by theme.
    Both kinds render through that one list rather than through a layout of their own.

    A pair is two drawings side by side already, so it never sits beside its source: halving the
    column again would leave each one too small to compare, which is the whole point of drawing it
    twice.
    """
    shutil.rmtree(IMAGES, ignore_errors=True)
    os.makedirs(IMAGES)
    drawn = {}
    for block in PAGE:
        if not isinstance(block, Figure):
            continue
        path = os.path.join(ROOT, block.path)
        if not os.path.isfile(path):
            fail(f"{block.path} is not there, and the {block.name} figure draws it.")
        _, _, _, without, _, theme, body = read_example(path)
        if theme:
            fail(f"{block.path} names its own theme, which this page does not carry.")
        if block.pair and block.themes:
            fail(f"the {block.name} figure both pairs and themes its example, and it can do one.")
        entry = {"source": body, "sides": None, "beside": False}
        if block.pair:
            entry["sides"] = shorn_pair(block, body, without)
        elif block.themes:
            entry["sides"] = themed_pair(block, body)
        else:
            shot = os.path.join(IMAGES, f"{block.name}.png")
            draw(body, shot)
            entry["beside"] = beside(body, shot)
        drawn[block.name] = entry
    return drawn


def shorn_pair(block, body, without):
    """The example, and the example without the one line its `# without:` header names."""
    if not without:
        fail(f"{block.path} has no `# without:` line, and the {block.name} figure pairs it.")
    kept = shorn(body, without)
    if kept is None:
        fail(f"{block.path}: `# without: {without}` names no line of the source")
    draw(body, os.path.join(IMAGES, f"{block.name}.png"))
    draw(kept, os.path.join(IMAGES, f"{block.name}-without.png"))
    return [
        {
            "image": f"{block.name}.png",
            "label": f"with `{without}`",
            "alt": block.alt,
            "theme": None,
        },
        {
            "image": f"{block.name}-without.png",
            "label": "without it",
            "alt": f"{block.alt}, drawn without that line",
            "theme": None,
        },
    ]


def themed_pair(block, body):
    """One source under each of the two themes the figure names, each printed with its drawing."""
    if len(block.themes) != 2:
        fail(f"the {block.name} figure names {len(block.themes)} themes, and a pair is two.")
    sides = []
    for relative in block.themes:
        theme = os.path.join(ROOT, relative)
        if not os.path.isfile(theme):
            fail(f"{relative} is not there, and the {block.name} figure draws against it.")
        name = os.path.basename(relative)
        image = f"{block.name}-{os.path.splitext(name)[0]}.png"
        draw(body, os.path.join(IMAGES, image), theme)
        sides.append({
            "image": image,
            "label": f"`{name}`",
            "alt": f"{block.alt}, drawn against {name}",
            "theme": open(theme).read().strip("\n"),
        })
    return sides


# ------------------------------------------------------------------ marking up prose


def emphasis(text, code, strong):
    """Turns `backticks` and **bold** into whatever the output marks them up with."""
    text = re.sub(r"`([^`]+)`", lambda m: code(m.group(1)), text)
    return re.sub(r"\*\*([^*]+)\*\*", lambda m: strong(m.group(1)), text)


def as_html(text):
    """Marks up one line of prose. A [name](url) becomes an anchor; Markdown keeps it as it is."""
    marked = emphasis(
        html.escape(text),
        lambda word: f"<code>{word}</code>",
        lambda word: f"<strong>{word}</strong>",
    )
    return re.sub(
        r"\[([^\]]+)\]\(([^)]+)\)",
        lambda m: f'<a href="{m.group(2)}">{m.group(1)}</a>',
        marked,
    )


# ------------------------------------------------------------------ the website page


def html_page(drawn):
    out = [
        f"[% INCLUDE header.html\n  title = '{TITLE} — a language for flow diagrams'\n"
        f"  description = '{TAGLINE}'\n%]",
        "",
        STYLE,
        "",
        f'<h2 id="top" class="title">{TITLE}</h2>',
        f'<p class="lede">{as_html(TAGLINE)}</p>',
        f"<p>{as_html(REPO_LINE)}</p>",
        "<p>[% INCLUDE coffee.html %]</p>",
    ]
    for block in PAGE:
        if isinstance(block, Heading):
            out.append(f"<h3>{as_html(block.text)}</h3>")
        elif isinstance(block, Prose):
            out.append(f"<p>{as_html(block.text)}</p>")
        elif isinstance(block, Bullets):
            out.append("<ul>")
            out += [f"  <li>{as_html(item)}</li>" for item in block.items]
            out.append("</ul>")
        elif isinstance(block, Kin):
            out.append('<ul class="quad-kin">')
            for name, href, note in KIN:
                out.append(
                    f'  <li><a href="{href}">{html.escape(name)}</a> — {as_html(note)}</li>'
                )
            out.append("</ul>")
        elif isinstance(block, Code):
            out.append(f"<pre><code>{html.escape(block.text)}</code></pre>")
        elif isinstance(block, Figure):
            out += html_figure(block, drawn[block.name])
    out.append("<h3>Read on</h3>")
    out.append("<ul>")
    for link in LINKS:
        href = link.file if link.travels else f"{DOCS}{link.file}"
        said = blurb(link)
        tail = f" — {as_html(said)}" if said else ""
        out.append(f'  <li><a href="{href}">{link.name}</a>{tail}</li>')
    out.append("</ul>")
    out.append('<p><a href="#top">Back to top</a></p>')
    out.append("")
    out.append(f"[% INCLUDE footer.html\n  created = '{CREATED}'\n  modified = '{modified()}'\n  show_coffee = 1\n%]")
    out.append("")
    out.append("[% INCLUDE close.html %]")
    return "\n".join(out) + "\n"


def picture(block, drawn):
    """The drawing, and where a figure was drawn twice the second drawing beside it."""
    if not drawn["sides"]:
        return [f'<img src="img/{block.name}.png" alt="{html.escape(block.alt)}">']
    out = ['<div class="quad-pair">']
    for side in drawn["sides"]:
        out.append("  <div>")
        out.append(f'    <img src="img/{side["image"]}" alt="{html.escape(side["alt"])}">')
        out.append(f'    <span class="quad-label">{as_html(side["label"])}</span>')
        if side["theme"]:
            out.append(f'    <pre><code>{html.escape(side["theme"])}</code></pre>')
        out.append("  </div>")
    out.append("</div>")
    return out


def html_figure(block, drawn):
    """The example and its drawing, beside each other or one above the other."""
    source = f"<pre><code>{html.escape(drawn['source'])}</code></pre>"
    caption = f'<figcaption>{as_html(block.caption)}</figcaption>'
    if drawn["beside"]:
        return (
            ['<figure class="quad-figure quad-beside">', f"  {source}", '  <div class="quad-shot">']
            + [f"    {line}" for line in picture(block, drawn)]
            + ["  </div>", f"  {caption}", "</figure>"]
        )
    return (
        ['<figure class="quad-figure">']
        + [f"  {line}" for line in picture(block, drawn)]
        + [f"  {caption}", "</figure>", source]
    )


STYLE = """<style>
.lede { font-size: 1.15rem; color: #444; margin-bottom: 2rem; }
.quad-figure { margin: 1.75rem 0; padding: 0; }
.quad-figure img { display: block; margin: 0 auto; max-width: 100%; box-shadow: none; }
.quad-figure pre { margin: 0; }
.quad-figure figcaption {
  font-size: 0.9rem; color: #666; margin-top: 0.75rem; text-align: center;
}
/* Source beside the picture, for a drawing taller than it is wide. */
.quad-beside { display: grid; grid-template-columns: 1fr 1fr; gap: 1.25rem; align-items: center; }
.quad-beside pre { font-size: 0.78em; align-self: stretch; overflow-x: auto; }
.quad-beside figcaption { grid-column: 1 / -1; margin-top: 0.25rem; }
.quad-pair { display: flex; gap: 1.25rem; align-items: flex-start; }
.quad-pair > div { flex: 1; min-width: 0; text-align: center; }
.quad-label { display: block; font-size: 0.85rem; color: #666; margin-top: 0.5rem; }
/* A theme, printed under the drawing it made. */
.quad-pair pre { font-size: 0.78em; margin: 0.5rem 0 0; text-align: left; overflow-x: auto; }
.quad-kin li { margin-bottom: 0.5rem; }
h4 { margin-bottom: 0.25rem; }
h4 + p { margin-top: 0; }
@media (max-width: 620px) {
  .quad-beside { grid-template-columns: 1fr; }
  .quad-pair { display: block; }
  .quad-pair > div + div { margin-top: 1.25rem; }
}
</style>"""


# ------------------------------------------------------------------ the README


def markdown_page(drawn):
    out = [f"# {TITLE}", "", f"**{TAGLINE}**", "", COFFEE_BUTTON, ""]
    for block in PAGE:
        if isinstance(block, Heading):
            out += [f"## {block.text}", ""]
        elif isinstance(block, Prose):
            out += [block.text, ""]
        elif isinstance(block, Bullets):
            out += [f"- {item}" for item in block.items] + [""]
        elif isinstance(block, Kin):
            out += [f"- [{name}]({href}) — {note}" for name, href, note in KIN] + [""]
        elif isinstance(block, Code):
            out += ["```sh", block.text, "```", ""]
        elif isinstance(block, Figure):
            out += markdown_figure(block, drawn[block.name])
    out += ["## Read on", ""]
    for link in LINKS:
        said = blurb(link)
        out.append(f"- [{link.name}](docs/{link.file})" + (f" — {said}" if said else ""))
    out += ["", COFFEE_BUTTON, ""]
    return "\n".join(out)


def markdown_figure(block, drawn):
    sides = drawn["sides"]
    out = []
    if sides:
        row = " | ".join(f"![{side['alt']}](site/img/{side['image']})" for side in sides)
        out += [
            "| " + " | ".join(side["label"] for side in sides) + " |",
            "| " + " | ".join("---" for _ in sides) + " |",
            f"| {row} |",
            "",
        ]
    else:
        out += [f"![{block.alt}](site/img/{block.name}.png)", ""]
    out += [f"*{block.caption}*", "", "```", drawn["source"], "```", ""]
    # A table cell holds no code block, so a theme printed beside its drawing on the website is
    # printed under the source here.
    for side in sides or []:
        if side["theme"]:
            out += [side["label"], "", "```toml", side["theme"], "```", ""]
    return out


def modified():
    """The day the page's source last changed, from git.

    Written by hand it is wrong the first time the page is rebuilt without anyone remembering,
    and it was: the footer said the page had not changed since the day before this sentence.
    """
    sources = [os.path.join(ROOT, "tools", "site"), os.path.join(ROOT, "examples")]
    day = subprocess.run(
        ["git", "log", "-1", "--format=%cd", "--date=format:%Y/%m/%d", "--", *sources],
        capture_output=True,
        text=True,
        cwd=ROOT,
    )
    return day.stdout.strip() or CREATED


def blurb(link):
    """A link's sentence, with the size of the book filled in from the corpus itself."""
    examples, parts = size(os.path.join(ROOT, "examples"))
    return link.blurb.format(examples=examples, parts=parts)


def travelling_files():
    """Copies into `site/` every file the page links to locally.

    The website's own build takes `site/` and nothing else, so a file the page links to by name
    has to be sitting there. ttree copies a `.pdf` through untouched.
    """
    for link in LINKS:
        if not link.travels:
            continue
        source = os.path.join(ROOT, "docs", link.file)
        if not os.path.isfile(source):
            fail(f"docs/{link.file} is not there, and the page links to it.")
        shutil.copyfile(source, os.path.join(SITE, link.file))


def main():
    check_prerequisites()
    drawn = figures()
    travelling_files()
    os.makedirs(SITE, exist_ok=True)
    with open(os.path.join(SITE, "index.html"), "w") as file:
        file.write(html_page(drawn))
    with open(README, "w") as file:
        file.write(markdown_page(drawn))
    print(f"wrote {os.path.join(SITE, 'index.html')} and {README}: {len(drawn)} figures")


if __name__ == "__main__":
    main()
