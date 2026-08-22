"""The header comments an example carries, and the source underneath them.

Two builders read the corpus: the book and the website. The header format is one fact, so it is
read in one place. A builder that parsed it for itself would drift the moment a seventh header
was added, and the test that refuses a seventh spelling would go on passing.
"""

import os

HEADERS = ("title", "note", "about", "without", "see", "theme")


def read_example(path):
    """Title, note, about, theme and body, from the file's own header comments.

    The title, the note and the `# about:` paragraph are taken out of the body: they are what a
    page puts in the heading, and a comment cannot change a drawing. The `# theme:` line stays in,
    because it names an input, and a page has to show everything the picture was made from.

    An example that introduces a keyword carries `# about:` lines as well as its note, joined into
    one paragraph. The note says what this diagram shows; the paragraph says what the keyword is
    and when to reach for it, which is the part a reader meeting it for the first time needs.

    The theme is a comment rather than a statement because a theme is the house's rather than one
    diagram's: quadc takes it on the command line, and this is only the corpus saying which one to
    hand it.
    """
    title, note, theme, without, see, about, body = None, None, None, None, None, [], []
    for line in open(path).read().splitlines():
        if line.startswith("# title: "):
            title = line[len("# title: "):]
        elif line.startswith("# note: "):
            note = line[len("# note: "):]
        elif line.startswith("# about: "):
            about.append(line[len("# about: "):])
        elif line.startswith("# without: "):
            without = line[len("# without: "):].strip()
        elif line.startswith("# see: "):
            see = line[len("# see: "):].strip()
        else:
            if line.startswith("# theme: "):
                theme = os.path.join(os.path.dirname(path), line[len("# theme: "):].strip())
            body.append(line)
    while body and not body[0].strip():
        body.pop(0)
    while body and not body[-1].strip():
        body.pop()
    return title, note, " ".join(about), without, see, theme, "\n".join(body)


def shorn(body, without):
    """The body with the one line `# without:` names taken out, or `None` if it names no line.

    The caller decides what a missing line means: the book fails, because a page that draws the
    same picture twice teaches nothing.
    """
    kept = [line for line in body.splitlines() if line.strip() != without]
    if len(kept) == len(body.splitlines()):
        return None
    return "\n".join(kept)
