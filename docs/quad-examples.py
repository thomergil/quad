"""Draw the ten worked figures of DESIGN.md, each beside the source that produces it.

Every figure is laid out on quad's own modular grid, at u = 4pt instead of the
default 8pt so the pages fit A4 landscape. Boxes are uniform, box edges land on
column grid lines, gutters are constant, rows are equidistant, and ports sit on
the centred lattice of section 4.3. The geometry in each figure is legal quad
geometry. What is missing is the syntax.

Run it with reportlab available, from this directory:

    python3 -m venv .venv && .venv/bin/pip install reportlab
    .venv/bin/python quad-examples.py

It writes quad-examples.pdf beside itself.
"""

import math
import os

from reportlab import rl_config
from reportlab.lib.pagesizes import A4, landscape
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfgen import canvas

rl_config.invariant = 1

PW, PH = landscape(A4)
M = 54.0

INK = (0.11, 0.12, 0.14)
MUTED = (0.44, 0.46, 0.50)
FAINT = (0.86, 0.87, 0.89)
ACCENT = (0.72, 0.18, 0.14)
ACCENT_FILL = (0.985, 0.945, 0.94)
BAND = (0.955, 0.960, 0.968)
WHITE = (1, 1, 1)

BODY = "Helvetica"
BOLD = "Helvetica-Bold"
MONO = "Courier"
MONO_B = "Courier-Bold"


# --------------------------------------------------------------------------- grid


class Fig:
    """A quad grid: base unit u, cell w x h units, gutter g, rhythm v."""

    def __init__(self, x0, ytop, u=4.0, w=24, h=8, g=3, v=4):
        self.u = u
        self.x0 = x0
        self.ytop = ytop
        self.cw = w * u
        self.ch = h * u
        self.g = g * u
        self.v = v * u
        self.p = self.cw + self.g
        self.q = self.ch + self.v

    def width(self, ncols):
        return ncols * self.p - self.g

    def height(self, nrows):
        return nrows * self.q - self.v

    def rect(self, col, row, cs=1, rs=1):
        """(x, y_bottom, w, h) of a footprint of cs columns by rs rows."""
        x = self.x0 + col * self.p
        w = cs * self.p - self.g
        h = rs * self.q - self.v
        ytop = self.ytop - row * self.q
        return x, ytop - h, w, h

    def centre(self, col, row, cs=1, rs=1):
        x, y, w, h = self.rect(col, row, cs, rs)
        return x + w / 2.0, y + h / 2.0

    def port(self, col, row, side, k=0, n=1, cs=1, rs=1):
        """Slot k of n on one side, on the centred integer-unit lattice (4.3)."""
        x, y, w, h = self.rect(col, row, cs, rs)
        span = w if side in "NS" else h
        step = math.floor(span / (n + 1) / self.u) * self.u
        off = (k - (n - 1) / 2.0) * step
        if side == "N":
            return x + w / 2.0 + off, y + h
        if side == "S":
            return x + w / 2.0 + off, y
        if side == "E":
            return x + w, y + h / 2.0 - off
        return x, y + h / 2.0 - off


def tracks(c, f, ncols, nrows):
    """The column and row lattice, drawn faintly under the figure."""
    c.setStrokeColorRGB(*FAINT)
    c.setLineWidth(0.35)
    c.setDash([1, 2], 0)
    top = f.ytop + 6
    bot = f.ytop - f.height(nrows) - 6
    for col in range(ncols):
        for x in (f.x0 + col * f.p, f.x0 + col * f.p + f.cw):
            c.line(x, top, x, bot)
    left = f.x0 - 6
    right = f.x0 + f.width(ncols) + 6
    for row in range(nrows):
        for y in (f.ytop - row * f.q, f.ytop - row * f.q - f.ch):
            c.line(left, y, right, y)
    c.setDash()


# --------------------------------------------------------------------------- text


def wrap(text, font, size, maxw):
    lines, cur = [], ""
    for word in text.split():
        trial = (cur + " " + word).strip()
        if pdfmetrics.stringWidth(trial, font, size) <= maxw or not cur:
            cur = trial
        else:
            lines.append(cur)
            cur = word
    if cur:
        lines.append(cur)
    return lines


def para(c, x, y, text, width, size=9.3, leading=12.6, font=BODY, color=INK):
    c.setFillColorRGB(*color)
    c.setFont(font, size)
    for line in wrap(text, font, size, width):
        c.drawString(x, y, line)
        y -= leading
    return y


# --------------------------------------------------------------------------- marks


def arrowhead(c, a, b, color, size=5.2):
    dx, dy = b[0] - a[0], b[1] - a[1]
    length = math.hypot(dx, dy) or 1.0
    ux, uy = dx / length, dy / length
    px, py = -uy, ux
    path = c.beginPath()
    path.moveTo(b[0], b[1])
    path.lineTo(b[0] - ux * size + px * size * 0.46, b[1] - uy * size + py * size * 0.46)
    path.lineTo(b[0] - ux * size - px * size * 0.46, b[1] - uy * size - py * size * 0.46)
    path.close()
    c.setFillColorRGB(*color)
    c.drawPath(path, stroke=0, fill=1)


def arrow(c, pts, color=INK, dash=None, lw=1.0, head=True, both=False):
    c.setStrokeColorRGB(*color)
    c.setLineWidth(lw)
    c.setLineJoin(1)
    c.setDash(dash, 0) if dash else c.setDash()
    path = c.beginPath()
    path.moveTo(*pts[0])
    for pt in pts[1:]:
        path.lineTo(*pt)
    c.drawPath(path)
    c.setDash()
    if head:
        arrowhead(c, pts[-2], pts[-1], color)
    if both:
        arrowhead(c, pts[1], pts[0], color)


def elabel(c, x, y, text, color=MUTED, size=7.6):
    w = pdfmetrics.stringWidth(text, BODY, size)
    c.setFillColorRGB(*WHITE)
    c.rect(x - w / 2.0 - 2.5, y - 2.4, w + 5, size + 1.4, stroke=0, fill=1)
    c.setFillColorRGB(*color)
    c.setFont(BODY, size)
    c.drawCentredString(x, y, text)


def annotate(c, x, y, text, color=ACCENT, size=7.6, align="l"):
    c.setFillColorRGB(*color)
    c.setFont("Helvetica-Oblique", size)
    if align == "c":
        c.drawCentredString(x, y, text)
    elif align == "r":
        c.drawRightString(x, y, text)
    else:
        c.drawString(x, y, text)


# --------------------------------------------------------------------------- nodes

INSET = {"box": 14, "note": 16, "choice": 0.52, "end": 22, "io": 26}


def node(c, f, col, row, label, kind="box", cs=1, rs=1,
         color=INK, fill=WHITE, lw=1.0, dash=None, tsize=9.0):
    x, y, w, h = f.rect(col, row, cs, rs)
    c.setStrokeColorRGB(*color)
    c.setFillColorRGB(*fill)
    c.setLineWidth(lw)
    c.setDash(dash, 0) if dash else c.setDash()

    if kind == "choice":
        path = c.beginPath()
        path.moveTo(x + w / 2.0, y + h)
        path.lineTo(x + w, y + h / 2.0)
        path.lineTo(x + w / 2.0, y)
        path.lineTo(x, y + h / 2.0)
        path.close()
        c.drawPath(path, stroke=1, fill=1)
        inner = w * INSET["choice"]
    elif kind == "end":
        c.roundRect(x, y, w, h, h / 2.0, stroke=1, fill=1)
        inner = w - INSET["end"]
    elif kind == "io":
        skew = h / 3.0
        path = c.beginPath()
        path.moveTo(x + skew, y + h)
        path.lineTo(x + w, y + h)
        path.lineTo(x + w - skew, y)
        path.lineTo(x, y)
        path.close()
        c.drawPath(path, stroke=1, fill=1)
        inner = w - INSET["io"]
    elif kind == "note":
        fold = 9.0
        path = c.beginPath()
        path.moveTo(x, y)
        path.lineTo(x, y + h)
        path.lineTo(x + w - fold, y + h)
        path.lineTo(x + w, y + h - fold)
        path.lineTo(x + w, y)
        path.close()
        c.drawPath(path, stroke=1, fill=1)
        c.line(x + w - fold, y + h, x + w - fold, y + h - fold)
        c.line(x + w - fold, y + h - fold, x + w, y + h - fold)
        inner = w - INSET["note"]
    else:
        c.rect(x, y, w, h, stroke=1, fill=1)
        inner = w - INSET["box"]
    c.setDash()

    lines = label if isinstance(label, list) else wrap(label, BODY, tsize, inner)
    leading = tsize * 1.22
    top = y + h / 2.0 + (len(lines) - 1) * leading / 2.0 - tsize * 0.35
    c.setFillColorRGB(*color)
    c.setFont(BODY, tsize)
    for i, line in enumerate(lines):
        c.drawCentredString(x + w / 2.0, top - i * leading, line)
    return f.rect(col, row, cs, rs)


def region(c, f, c0, r0, c1, r1, title, color=MUTED, pad=8.0, dash=[3, 3]):
    x0, y0, _, _ = f.rect(c0, r1)
    x1, y1, w1, h1 = f.rect(c1, r0)
    x, y = x0 - pad, y0 - pad
    w, h = (x1 + w1) - x0 + 2 * pad, (y1 + h1) - y0 + 2 * pad
    c.setStrokeColorRGB(*color)
    c.setLineWidth(0.8)
    c.setDash(dash, 0)
    c.roundRect(x, y, w, h, 4, stroke=1, fill=0)
    c.setDash()
    c.setFillColorRGB(*color)
    c.setFont(BODY, 7.6)
    c.drawString(x + 3, y + h + 3.5, title)
    return x, y, w, h


# --------------------------------------------------------------------------- page


def page(c, number, title, tag, figure, prose, code, nrows, ncols, u=4.0):
    c.setFillColorRGB(*MUTED)
    c.setFont(BOLD, 8)
    c.drawString(M, PH - M - 2, "FIGURE %d" % number)
    c.setFillColorRGB(*MUTED)
    c.drawRightString(PW - M, PH - M - 2, tag.upper())
    c.setFillColorRGB(*INK)
    c.setFont(BOLD, 15)
    c.drawString(M, PH - M - 22, title)
    c.setStrokeColorRGB(*FAINT)
    c.setLineWidth(0.6)
    c.line(M, PH - M - 32, PW - M, PH - M - 32)

    top, bottom = PH - M - 52, 214.0
    f = Fig(0, 0, u=u)
    fh, fw = f.height(nrows), f.width(ncols)
    f.x0 = (PW - fw) / 2.0
    f.ytop = top - max(0.0, (top - bottom - fh) / 2.0)
    tracks(c, f, ncols, nrows)
    figure(c, f)

    c.setStrokeColorRGB(*FAINT)
    c.line(M, 196, PW - M, 196)
    c.setFillColorRGB(*MUTED)
    c.setFont(BOLD, 7.4)
    c.drawString(M, 180, "HOW THE LANGUAGE SAYS IT")
    c.drawString(M + 452, 180, "QUAD SOURCE")
    para(c, M, 166, prose.replace("`", ""), 424)

    y = 166
    for text, kind in code:
        if kind == "new":
            w = pdfmetrics.stringWidth(text.split("#")[0].rstrip(), MONO, 8)
            c.setFillColorRGB(*ACCENT_FILL)
            c.rect(M + 449, y - 2.6, max(w, 6) + 6, 11, stroke=0, fill=1)
        color = {"new": ACCENT, "note": MUTED}.get(kind, INK)
        c.setFillColorRGB(*color)
        c.setFont(MONO_B if kind == "new" else MONO, 8)
        c.drawString(M + 452, y, text)
        y -= 11.2
    last = y + 11.2                      # baseline of the final line drawn
    if last < M:
        raise SystemExit("figure %d: source panel breaks the bottom margin by %.0fpt"
                         % (number, M - last))
    c.showPage()


# --------------------------------------------------------------------------- figures


def fig_swimlanes(c, f):
    lanes = ["Customer", "System", "Bank"]
    for i, name in enumerate(lanes):
        x, y, w, _ = f.rect(i, 0)
        bot = f.ytop - f.height(5)
        c.setFillColorRGB(*(BAND if i % 2 == 0 else WHITE))
        c.rect(x - f.g / 2.0, bot - 6, f.p, f.ytop - bot + 6, stroke=0, fill=1)
        c.setFillColorRGB(*MUTED)
        c.setFont(BOLD, 8.4)
        c.drawCentredString(x + w / 2.0, f.ytop - 12, name.upper())
        c.setStrokeColorRGB(*FAINT)
        c.setLineWidth(0.6)
        c.line(x - f.g / 2.0, f.ytop - 20, x + w + f.g / 2.0, f.ytop - 20)

    node(c, f, 0, 1, "Place order")
    node(c, f, 1, 2, "Validate order")
    node(c, f, 2, 3, "Authorize card")
    node(c, f, 0, 4, "Confirm to buyer", kind="end")

    a = f.port(0, 1, "S")
    b = f.port(1, 2, "N")
    arrow(c, [a, (a[0], b[1] + f.v / 2.0), (b[0], b[1] + f.v / 2.0), b])
    a = f.port(1, 2, "S")
    b = f.port(2, 3, "N")
    arrow(c, [a, (a[0], b[1] + f.v / 2.0), (b[0], b[1] + f.v / 2.0), b])
    a = f.port(2, 3, "S")
    b = f.port(0, 4, "N")
    arrow(c, [a, (a[0], b[1] + f.v / 2.0), (b[0], b[1] + f.v / 2.0), b])
    annotate(c, f.x0 + f.width(3) + 10, f.ytop - 12, "lane = a named band of column tracks")


def fig_classes(c, f):
    node(c, f, 1, 0, "Receive order")
    node(c, f, 1, 1, "Valid?", kind="choice")
    node(c, f, 1, 2, "Charge card")
    node(c, f, 2, 2, "Reject order", color=ACCENT, fill=ACCENT_FILL, lw=1.4)
    node(c, f, 1, 3, "Done", kind="end")

    arrow(c, [f.port(1, 0, "S"), f.port(1, 1, "N")])
    a, b = f.port(1, 1, "S"), f.port(1, 2, "N")
    arrow(c, [a, b])
    elabel(c, a[0] + 12, (a[1] + b[1]) / 2.0 - 3, "yes")
    a, b = f.port(1, 1, "E"), f.port(2, 2, "N")
    arrow(c, [a, (b[0], a[1]), b], color=ACCENT)
    elabel(c, (a[0] + b[0]) / 2.0, a[1] + 4, "no", color=ACCENT)
    a = f.port(1, 2, "S")
    b = f.port(1, 3, "N", 0, 2)
    arrow(c, [a, (a[0], b[1] + f.v / 2.0), (b[0], b[1] + f.v / 2.0), b])
    a = f.port(2, 2, "S")
    b = f.port(1, 3, "N", 1, 2)
    arrow(c, [a, (a[0], b[1] + f.v / 2.0), (b[0], b[1] + f.v / 2.0), b], color=ACCENT)
    annotate(c, f.x0 + f.width(3) + 10, f.rect(2, 2)[1] + 20,
             "the failure path, told apart by role")


def fig_two_paths(c, f):
    for col, label in ((0, "path A"), (2, "path B")):
        x, y, w, _ = f.rect(col, 1)
        bot = f.rect(col, 3)[1]
        c.setStrokeColorRGB(*ACCENT)
        c.setLineWidth(0.7)
        c.setDash([2, 3], 0)
        c.line(x + w / 2.0, y + f.ch + 14, x + w / 2.0, bot - 12)
        c.setDash()
        annotate(c, x + w / 2.0, bot - 22, label, align="c")

    node(c, f, 1, 0, "Ingest", kind="io")
    for r, (a, b) in enumerate([("Parse A", "Parse B"), ("Enrich A", "Enrich B"),
                                ("Score A", "Score B")], start=1):
        node(c, f, 0, r, a)
        node(c, f, 2, r, b)
    node(c, f, 1, 4, "Merge", kind="end")

    for col in (0, 2):
        for r in (1, 2):
            arrow(c, [f.port(col, r, "S"), f.port(col, r + 1, "N")])
    for slot, col in ((0, 0), (1, 2)):
        a = f.port(1, 0, "S", slot, 2)
        b = f.port(col, 1, "N")
        arrow(c, [a, (a[0], b[1] + f.v / 2.0), (b[0], b[1] + f.v / 2.0), b])
        a = f.port(col, 3, "S")
        b = f.port(1, 4, "N", slot, 2)
        arrow(c, [a, (a[0], b[1] + f.v / 2.0), (b[0], b[1] + f.v / 2.0), b])


def fig_column(c, f):
    for r, label in enumerate(["Receive", "Transform", "Publish"]):
        node(c, f, 0, r, label)
    for r in (0, 1):
        arrow(c, [f.port(0, r, "S"), f.port(0, r + 1, "N")])

    node(c, f, 2, 0, "Audit log", kind="note")
    node(c, f, 2, 2, "Metrics sink", kind="note")
    a, b = f.port(0, 0, "E"), f.port(2, 0, "W")
    arrow(c, [a, b], dash=[3, 2], color=MUTED)
    a, b = f.port(0, 2, "E"), f.port(2, 2, "W")
    arrow(c, [a, b], dash=[3, 2], color=MUTED)

    x, _, w, _ = f.rect(2, 0)
    top = f.rect(2, 0)[1] + f.ch + 14
    bot = f.rect(2, 2)[1] - 14
    c.setStrokeColorRGB(*ACCENT)
    c.setLineWidth(0.7)
    c.setDash([2, 3], 0)
    for xx in (x, x + w):
        c.line(xx, top, xx, bot)
    c.setDash()
    annotate(c, x + w / 2.0, bot - 9, "one column track, no path between them", align="c")


def fig_rowspan(c, f):
    node(c, f, 0, 0, "Message broker", rs=3)
    bx, by, bw, bh = f.rect(0, 0, 1, 3)
    for r, label in enumerate(["Worker A", "Worker B", "Worker C"]):
        node(c, f, 2, r, label)
        b = f.port(2, r, "W")
        arrow(c, [(bx + bw, b[1]), b])

    c.setStrokeColorRGB(*ACCENT)
    c.setLineWidth(0.7)
    c.setDash([2, 3], 0)
    c.line(bx - 14, by, bx - 8, by)
    c.line(bx - 14, by + bh, bx - 8, by + bh)
    c.line(bx - 11, by, bx - 11, by + bh)
    c.setDash()
    annotate(c, bx - 18, by + bh / 2.0 - 3, "3 tracks = 3q - v", align="r")
    annotate(c, f.x0 + f.width(3) + 10, f.rect(2, 1)[1] + 12,
             "slots on the tracks it covers (4.3)")


def fig_linebreak(c, f):
    node(c, f, 0, 1, "Charge card via Stripe")
    node(c, f, 2, 1, ["Charge card", "via Stripe"])
    for col, cap, col_rgb in ((0, "UAX #14 greedy fill", ACCENT),
                              (2, "the break the author meant", MUTED)):
        x, y, w, _ = f.rect(col, 1)
        c.setFillColorRGB(*col_rgb)
        c.setFont("Helvetica-Oblique", 7.8)
        c.drawCentredString(x + w / 2.0, y - 15, cap)
    annotate(c, f.x0 + f.width(3) / 2.0, f.rect(0, 0)[1] + 12,
             "the fitted text decides the size class, so the break is not cosmetic",
             color=MUTED, align="c")


def fig_direction(c, f):
    node(c, f, 0, 0, "Submit")
    node(c, f, 0, 1, "Charge card")
    node(c, f, 0, 2, "Ship", kind="end")
    arrow(c, [f.port(0, 0, "S"), f.port(0, 1, "N")])
    a, b = f.port(0, 1, "S"), f.port(0, 2, "N")
    arrow(c, [a, b])
    elabel(c, a[0] + 14, (a[1] + b[1]) / 2.0 - 3, "ok")

    for col, label in ((1, "Log failure"), (2, "Notify buyer"), (3, "Hold order")):
        node(c, f, col, 1, label, color=MUTED)
    a, b = f.port(0, 1, "E"), f.port(1, 1, "W")
    arrow(c, [a, b], color=MUTED)
    annotate(c, (a[0] + b[0]) / 2.0, f.rect(0, 1)[1] + f.ch + 4, "declined",
             color=MUTED, align="c")
    for col in (1, 2):
        arrow(c, [f.port(col, 1, "E"), f.port(col + 1, 1, "W")], color=MUTED)

    x, y, w, h = f.rect(0, 0)
    annotate(c, x - 12, y + h / 2.0, "flow down", align="r")
    x, y, w, h = f.rect(2, 1)
    annotate(c, x + w / 2.0, y - 15, "flow right, inside the same diagram", align="c")


def fig_group_edge(c, f):
    node(c, f, 0, 0, "Collector")
    node(c, f, 0, 1, "Normalizer")
    arrow(c, [f.port(0, 0, "S"), f.port(0, 1, "N")])
    node(c, f, 2, 0, "Index writer")
    node(c, f, 2, 1, "Object store", kind="io")
    arrow(c, [f.port(2, 0, "S"), f.port(2, 1, "N")])

    g1 = region(c, f, 0, 0, 0, 1, "INGEST")
    g2 = region(c, f, 2, 0, 2, 1, "STORAGE")
    y = (g1[1] + g1[3] / 2.0)
    arrow(c, [(g1[0] + g1[2], y), (g2[0], y)], color=ACCENT, lw=1.3)
    elabel(c, (g1[0] + g1[2] + g2[0]) / 2.0, y + 5, "batches", color=ACCENT)
    annotate(c, f.x0 + f.width(3) / 2.0, f.rect(0, 1)[1] - 22,
             "the arrow is about the subsystems, not about any node inside them",
             align="c")


def fig_selfloop(c, f):
    node(c, f, 1, 0, "Seed URL", kind="io")
    node(c, f, 1, 1, "Fetch page")
    node(c, f, 1, 2, "Parse")
    node(c, f, 1, 3, "Store", kind="end")
    a = f.port(1, 0, "S")
    b = f.port(1, 1, "N", 0, 2)
    arrow(c, [a, (a[0], b[1] + f.v / 2.0), (b[0], b[1] + f.v / 2.0), b])
    arrow(c, [f.port(1, 1, "S"), f.port(1, 2, "N")])
    arrow(c, [f.port(1, 2, "S"), f.port(1, 3, "N")])

    x, y, w, h = f.rect(1, 1)
    out = f.port(1, 1, "E", 0, 1)
    back = f.port(1, 1, "N", 1, 2)
    lane = x + w + f.g / 2.0 + f.cw * 0.42
    band = y + h + f.v / 2.0
    arrow(c, [out, (lane, out[1]), (lane, band), (back[0], band), back], color=ACCENT)
    elabel(c, lane + 30, out[1] - 3, "retry", color=ACCENT)
    annotate(c, lane + 8, band + 4, "a lane in this gutter", color=ACCENT)
    annotate(c, f.x0 + f.width(3) / 2.0, f.rect(1, 3)[1] - 22,
             "one edge, two port slots on two different sides, and a lane it has to share",
             align="c")


def fig_parallel(c, f):
    node(c, f, 1, 0, "Run job")
    node(c, f, 1, 1, "Failed", kind="end", color=ACCENT)
    a0, b0 = f.port(1, 0, "S", 0, 2), f.port(1, 1, "N", 0, 2)
    a1, b1 = f.port(1, 0, "S", 1, 2), f.port(1, 1, "N", 1, 2)
    arrow(c, [a0, b0], color=ACCENT)
    arrow(c, [a1, b1], color=ACCENT)
    elabel(c, a0[0] - 26, (a0[1] + b0[1]) / 2.0 - 3, "timeout", color=ACCENT)
    elabel(c, a1[0] + 30, (a1[1] + b1[1]) / 2.0 - 3, "cancelled", color=ACCENT)

    y = a0[1] - 5.5
    c.setStrokeColorRGB(*MUTED)
    c.setLineWidth(0.6)
    c.setDash([2, 2], 0)
    c.line(a0[0], y, a1[0], y)
    c.setDash()
    for x in (a0[0], a1[0]):
        c.line(x, y - 2, x, y + 2)
    annotate(c, f.x0 + f.width(3) / 2.0, f.rect(1, 1)[1] - 22,
             "two arrows on two slots, or one arrow carrying a joined label?", align="c")
    annotate(c, f.x0 + f.width(3) / 2.0, f.rect(1, 1)[1] - 34,
             "the slot spacing marked above comes from n, so the picture waits on the answer",
             color=MUTED, align="c")


# --------------------------------------------------------------------------- content

PAGES = [
    (1, "Swimlanes", "lane", fig_swimlanes, 5, 3,
     "Four steps, three actors. `lane` names a band of tracks running across the flow and "
     "lists what belongs in it; declaration order is lane order, so the file reads left to "
     "right the way the picture does. The compiler gives every lane the same width, the "
     "largest count any one lane needed, which is why the boundaries here are as regular as "
     "the box edges. Boundaries fall on gutter centre lines, so the gap between the last box "
     "of one lane and the first of the next is still exactly g, and I3 never notices a lane "
     "was drawn. One wide member widens every lane, so lint reports which member set the "
     "width.",
     [("box place     \"Place order\"", "ok"),
      ("box validate  \"Validate order\"", "ok"),
      ("box authorize \"Authorize card\"", "ok"),
      ("end confirm   \"Confirm to buyer\"", "ok"),
      ("", "ok"),
      ("place -> validate -> authorize", "ok"),
      ("authorize -> confirm", "ok"),
      ("", "ok"),
      ("lane customer \"Customer\" { place confirm }", "new"),
      ("lane system   \"System\"   { validate }", "new"),
      ("lane bank     \"Bank\"     { authorize }", "new")]),

    (2, "Roles a reader can see", "role", fig_classes, 4, 3,
     "The pipeline from section 5.1 with the failure path marked. `role` names what a thing "
     "is and takes both nodes and edges; what a role looks like is settled by a theme handed "
     "to quadc, so the source never carries a colour and a role lands on every member at once "
     "rather than one box at a time. I10 is the guard that keeps this from becoming the "
     "escape hatch rule 1 bans: a role changes ink and nothing else, and the compiler proves "
     "it by laying the diagram out a second time with every role dropped and requiring "
     "identical coordinates.",
     [("choice valid  \"Valid?\"", "ok"),
      ("box    reject \"Reject order\"", "ok"),
      ("valid -> reject : no", "ok"),
      ("", "ok"),
      ("role error {", "new"),
      ("  reject,", "new"),
      ("  valid -> reject", "new"),
      ("}", "new"),
      ("", "ok"),
      ("# the theme decides the ink;", "note"),
      ("# I10 decides it moves nothing", "note")]),

    (3, "Two straight paths", "along, between, apart", fig_two_paths, 5, 3,
     "A fork into two independent pipelines that rejoin, both reading as straight lines. The old "
     "rule allowed one aligned path per component, which was stricter than the geometry needs; they "
     "now only have to be node-disjoint, since a node named by two of them would have to sit on "
     "two tracks at once. The junctions are named by neither path, so `between` places them "
     "explicitly: each takes the track holding the centre of the two it names, and if that centre "
     "fell in a gutter it would be a compile error rather than a guess. `apart` sets how far the "
     "two branches are spread, in whole tracks, so every gutter in the picture is still exactly "
     "g.",
     [("ingest -> parse_a -> enrich_a", "ok"),
      ("ingest -> parse_b -> enrich_b", "ok"),
      ("", "ok"),
      ("along parse_a enrich_a score_a", "new"),
      ("along parse_b enrich_b score_b", "new"),
      ("apart parse_a parse_b: 2 tracks", "new"),
      ("between ingest: parse_a parse_b", "new"),
      ("between merge:  score_a score_b", "new"),
      ("", "ok"),
      ("# each path on its own line;", "note"),
      ("# ingest in both is the error", "note")]),

    (4, "Alignment without a path", "along", fig_column, 3, 3,
     "The two side nodes are fed from different steps and never touch each other, and they "
     "still belong on one line. `along` claims nothing about edges, which is the whole "
     "difference from `across`: one groups the boxes across the flow, the other along it, and "
     "neither says anything about what connects them. Where the boxes it names do form a path, "
     "the edges between them come out straight because they share a track, which is why there "
     "is no separate statement for a path.",
     [("box  audit   \"Audit log\"", "ok"),
      ("box  metrics \"Metrics sink\"", "ok"),
      ("receive -> audit", "ok"),
      ("publish -> metrics", "ok"),
      ("", "ok"),
      ("column audit metrics", "new"),
      ("", "ok"),
      ("# row  groups across the flow", "note"),
      ("# column groups along it", "note"),
      ("# along names the path", "note")]),

    (5, "A node as tall as what it serves", "covers", fig_rowspan, 3, 3,
     "One broker beside the three workers it feeds. The flow runs right here, which is what makes "
     "the broker tall: `covers` spans the cross axis, so it widens a node under `flow down` and "
     "heightens it under `flow right`, and either way it names the things rather than the count. "
     "Add a fourth worker and the box grows with nothing in the file edited. Section 4.1 already "
     "had the geometry, three tracks being 3q - v, and I2 carries the exception to uniform "
     "footprints. The slots on the broker's long side sit on the centres of the tracks it covers "
     "rather than on the general lattice, which is what keeps these three edges straight instead "
     "of jogging through the gutter.",
     [("diagram \"Fan out\" { flow right }", "new"),
      ("", "ok"),
      ("box broker   \"Message broker\"", "ok"),
      ("box worker_a \"Worker A\"", "ok"),
      ("# worker_b, worker_c alike", "note"),
      ("broker -> worker_a", "ok"),
      ("broker -> worker_b", "ok"),
      ("broker -> worker_c", "ok"),
      ("", "ok"),
      ("covers broker:", "new"),
      ("  worker_a worker_b worker_c", "new")]),

    (6, "A line break the author chose", "label lines", fig_linebreak, 2, 3,
     "On the left, greedy UAX #14 filling: the qualifier splits across both lines and the box "
     "reads as two half-thoughts. On the right, the break the author meant. A label is now one "
     "or more quoted strings and each string is a line, so no escape and no markup is "
     "involved; the compiler breaks a line further only where one still does not fit. This is "
     "not a cosmetic setting. Section 4.2 fits the text into the box and promotes the whole "
     "kind to the widest span any member needed, so where a label breaks helps decide how wide "
     "every box of that kind ends up.",
     [("box charge \"Charge card via Stripe\"", "ok"),
      ("", "ok"),
      ("box charge \"Charge card\"", "new"),
      ("           \"via Stripe\"", "new"),
      ("", "ok"),
      ("# each string is one line", "note"),
      ("# \\\" is a quote inside one", "note")]),

    (7, "Two directions in one diagram", "flow, in a group", fig_direction, 3, 4,
     "The main path runs down. The error handling runs right, because it is an aside rather "
     "than part of the sequence, and turning the corner is how a reader is told so. `flow` now "
     "sits in either block: in `diagram` it sets the diagram, in `group` it sets that group "
     "and nothing outside it. Both directions land on the same grid, so I4 is stated per axis "
     "rather than per diagram, with ranks at pitch q where the flow runs down and pitch p "
     "where it runs right. Every gap in the picture is still g or v.",
     [("box log    \"Log failure\"", "ok"),
      ("box notify \"Notify buyer\"", "ok"),
      ("box hold   \"Hold order\"", "ok"),
      ("log -> notify -> hold", "ok"),
      ("", "ok"),
      ("group recovery \"Recovery\" {", "new"),
      ("  flow right", "new"),
      ("  log notify hold", "new"),
      ("}", "new"),
      ("", "ok"),
      ("charge -> recovery : declined", "ok")]),

    (8, "An edge between two groups", "group endpoint", fig_group_edge, 2, 3,
     "Two subsystems and one arrow between them, and the arrow is about the subsystems: "
     "ingest hands batches to storage, and no single node inside either group owns that "
     "statement. A group is now declared with a name and a label, like a node, and the name "
     "may be either end of an edge. The edge attaches to the group's boundary and takes a slot "
     "on the group's own port lattice; it implies no edge between members. Groups nest, and a "
     "member belongs to exactly one of them.",
     [("group ingest  \"Ingest\"", "new"),
      ("  { collector normalizer }", "new"),
      ("group storage \"Storage\"", "new"),
      ("  { writer objects }", "new"),
      ("", "ok"),
      ("ingest -> storage : batches", "new"),
      ("", "ok"),
      ("# the name is an endpoint, so", "note"),
      ("# the edge says what it means", "note")]),

    (9, "A self-loop", "a -> a", fig_selfloop, 4, 3,
     "A retry arc, which most real flowcharts have. It is one edge with both endpoints on one "
     "node, on two different sides: it leaves the outward side, east under flow down and "
     "mirrored by `side`, and re-enters the leading side. It takes one slot on each of those "
     "two sides and is counted once on each, so the seed edge arriving at the north side "
     "shares that side's lattice with it and both stay evenly spaced. Routing treats it like "
     "any other edge, claiming a channel in each gutter it runs along, including the one it "
     "doubles back through.",
     [("box fetch \"Fetch page\"", "ok"),
      ("seed -> fetch", "ok"),
      ("", "ok"),
      ("fetch -> fetch : retry", "new"),
      ("", "ok"),
      ("# one edge, two endpoints,", "note"),
      ("# two sides, counted once on", "note"),
      ("# each side's lattice", "note"),
      ("", "ok"),
      ("side fetch left", "ok"),
      ("#   mirrors which way it goes", "note")]),

    (10, "Parallel edges", "two edges", fig_parallel, 2, 3,
     "Two distinct reasons for the same transition, each carrying its own label. Two edges "
     "between one pair of nodes are two edges: two slots, two label bands, never merged into "
     "one arrow and never split into two. That is what makes n in section 4.3's spacing "
     "formula well defined, since n counts endpoints on a side and the count is settled before "
     "any geometry exists. Where another statement has to pick one of them out, the edge is "
     "declared with a name in the same shape as a node declaration.",
     [("job -> failed : timeout", "new"),
      ("job -> failed : cancelled", "new"),
      ("", "ok"),
      ("# two slots, two label bands", "note"),
      ("", "ok"),
      ("edge timeout job -> failed", "new"),
      ("  \"Timed out\"", "new"),
      ("role error { timeout }", "new"),
      ("", "ok"),
      ("# naming one is how role or", "note"),
      ("# order picks it out", "note")]),
]


def cover(c):
    c.setFillColorRGB(*MUTED)
    c.setFont(BOLD, 8)
    c.drawString(M, PH - M - 2, "COMPANION TO DESIGN.MD")
    c.setFillColorRGB(*INK)
    c.setFont(BOLD, 26)
    c.drawString(M, PH - M - 42, "Ten diagrams and the source that draws them")
    c.setStrokeColorRGB(*FAINT)
    c.setLineWidth(0.6)
    c.line(M, PH - M - 58, PW - M, PH - M - 58)

    y = para(c, M, PH - M - 84,
             "These ten pictures were the ones the language could not ask for. Each is drawn "
             "here beside the source that now produces it, with the statement that carries it "
             "marked. Eight of them are why the intent vocabulary went from six statements to "
             "ten; the last two are cases the syntax already let you type and the document did "
             "not answer, so section 4.3 answers them. Every figure is on quad's own modular "
             "grid at u = 4pt rather than the default 8pt, so a page fits: cell 24u x 8u, "
             "gutter 3u, rhythm 4u. Boxes are uniform within their kind, box edges land on "
             "column grid lines, every gutter is the same gutter, ranks are equidistant, and "
             "ports sit on the lattice of section 4.3. The faint dotted lattice behind each "
             "figure is the track grid it was placed on.",
             PW - 2 * M - 210, size=10, leading=14.4)

    y -= 14
    c.setFillColorRGB(*MUTED)
    c.setFont(BOLD, 7.4)
    c.drawString(M, y, "CONTENTS")
    y -= 16
    for n, title, tag, _, _, _, _, _ in PAGES:
        c.setFillColorRGB(*MUTED)
        c.setFont(MONO, 9)
        c.drawString(M, y, "%2d" % n)
        c.setFillColorRGB(*INK)
        c.setFont(BODY, 10)
        c.drawString(M + 22, y, title)
        c.setFillColorRGB(*ACCENT)
        c.setFont(MONO, 8.4)
        c.drawString(M + 250, y, tag)
        y -= 15.5

    c.setFillColorRGB(*MUTED)
    c.setFont(BODY, 8.4)
    c.drawString(M, 46, "Drawn from DESIGN.md at /src. Sections cited are that document's.")
    c.showPage()


OUTPUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "quad-examples.pdf")


def main():
    c = canvas.Canvas(OUTPUT, pagesize=landscape(A4))
    c.setTitle("Ten diagrams and the source that draws them")
    c.setAuthor("companion to DESIGN.md")
    cover(c)
    for n, title, tag, fig, nrows, ncols, prose, code in PAGES:
        page(c, n, title, tag, fig, prose, code, nrows, ncols)
    c.save()
    print(f"wrote {OUTPUT}")


main()
