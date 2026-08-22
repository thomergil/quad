"""Builds the repository's README from the prose in `content.py`.

    python3 tools/readme/build_readme.py

It compiles every figure with quadc, rasterises the SVG, and writes:

    docs/img/*.png    the drawings the README shows
    README.md         the front page, for whoever lands on the repository

The prose is in `content.py` and appears here in no form. Two copies of a paragraph is two
paragraphs to fix.
"""

import os
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from corpus import read_example, shorn  # noqa: E402  (after the path is set)

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from content import PAGE, LINKS, TITLE, TAGLINE  # noqa: E402
from content import Bullets, Code, Figure, Heading, Kin, Prose, Sub  # noqa: E402
from content import KIN  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
QUADC = os.path.join(ROOT, "target", "debug", "quadc")
THEME = os.path.join(ROOT, "theme.toml")
IMAGES = os.path.join(ROOT, "docs", "img")
README = os.path.join(ROOT, "README.md")

# Drawn at twice the width it is shown at, so the picture stays sharp on a dense screen. GitHub
# sets a README about 720 points wide and every drawing is set to fit that.
SCALE = 2


def fail(message):
    print(message, file=sys.stderr)
    raise SystemExit(1)


def check_prerequisites():
    if not os.path.isfile(QUADC):
        fail(f"{QUADC} is not there. Run `cargo build -p quadc` first.")
    if shutil.which("rsvg-convert") is None:
        fail("rsvg-convert is not on the path. Install librsvg2-bin.")


# ------------------------------------------------------------------ drawing


def draw(source, out):
    """Compiles the source to SVG and rasterises it to `out`.

    What is compiled is the text the page prints, written out and handed to quadc, so a drawing
    cannot be of anything but the source printed with it.
    """
    with tempfile.TemporaryDirectory() as scratch:
        quad = os.path.join(scratch, "figure.quad")
        svg = os.path.join(scratch, "figure.svg")
        with open(quad, "w") as file:
            file.write(source + "\n")
        built = subprocess.run(
            [QUADC, "build", quad, "--theme", THEME, "-o", svg],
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


def figures():
    """Every figure's drawing, written into `docs/img`, keyed by the name it is asked for by.

    Every PNG there is removed first. What is left otherwise is the drawing of a figure that has
    since been renamed or dropped, still shown by nothing and still in the repository. Only the
    PNGs: the design document's figures sit in the same directory and are drawn by hand.
    """
    os.makedirs(IMAGES, exist_ok=True)
    for stale in os.listdir(IMAGES):
        if stale.endswith(".png"):
            os.remove(os.path.join(IMAGES, stale))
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
        shot = os.path.join(IMAGES, f"{block.name}.png")
        draw(body, shot)
        entry = {"source": body, "without": None}
        if block.pair:
            if not without:
                fail(f"{block.path} has no `# without:` line, and the {block.name} figure pairs it.")
            kept = shorn(body, without)
            if kept is None:
                fail(f"{block.path}: `# without: {without}` names no line of the source")
            draw(kept, os.path.join(IMAGES, f"{block.name}-without.png"))
            entry["without"] = (without, kept)
        drawn[block.name] = entry
    return drawn


# ------------------------------------------------------------------ the README


def markdown_page(drawn):
    out = [f"# {TITLE}", "", f"**{TAGLINE}**", ""]
    for block in PAGE:
        if isinstance(block, Heading):
            out += [f"## {block.text}", ""]
        elif isinstance(block, Sub):
            out += [f"### {block.text}", "", block.body, ""]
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
    for name, href, blurb in LINKS:
        out.append(f"- [{name}](docs/{href}) — {blurb}")
    out.append("")
    return "\n".join(out)


def markdown_figure(block, drawn):
    alt = block.alt
    out = []
    if drawn["without"]:
        line, _ = drawn["without"]
        out += [
            "| with `%s` | without it |" % line,
            "| --- | --- |",
            f"| ![{alt}](docs/img/{block.name}.png) "
            f"| ![{alt}, drawn without that line](docs/img/{block.name}-without.png) |",
            "",
        ]
    else:
        out += [f"![{alt}](docs/img/{block.name}.png)", ""]
    out += [f"*{block.caption}*", "", "```", drawn["source"], "```", ""]
    return out


def main():
    check_prerequisites()
    drawn = figures()
    with open(README, "w") as file:
        file.write(markdown_page(drawn))
    print(f"wrote {README}: {len(drawn)} figures")


if __name__ == "__main__":
    main()
