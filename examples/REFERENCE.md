Every statement, one line each. The book teaches these in order; this page is for looking one up
afterwards. Each line shows what you write, in full, and then what it does.

## Drawing something

box a "Words" | A box. The words are optional, and without them the box is empty.
box a "One" "Two" | The same box over two lines. Each set of words is one line, and quad breaks a line further only if it still does not fit.
a | A name on its own is a box labeled with its own name. So is a name that appears only in an arrow.
choice a "Words?" | A diamond, for a question with more than one answer coming out of it.
end a "Words" | A rounded box, for where a diagram stops.
io a "Words" | A slanted box, for something going in or coming out.
note a "Words" | A box with a folded corner, for a remark rather than a step.
mark a "Words" | A triangle, for drawing attention to something.
kind k box spans [1, 2] | A new kind of box: the shape it takes, and how wide it may grow. Any of the six shapes above.

## Arrows

a -> b | An arrow from `a` to `b`. Either name may be one you have not declared, and the box appears.
a -> b : yes | The same arrow with a word on it.
a -> b -> c | Two arrows, written as a chain.
a --> b | Dashed.
a <-> b | A head at both ends.
a -> a | From a box back to itself, drawn as a loop on one corner.
a ~> b | Allowed to take any route, for the one that would otherwise go the long way round.
edge e a -> b | Names an arrow, so `role` can pick it out.
a.left -> b | Made to leave by the left side of `a`.
a.right -> b | By the right side.
a.out -> b | By the side arrows leave from.
a -> b.in | Made to arrive at the side arrows come in on. Either end may name its side.

## Saying what lines up

sameline a b c | These boxes sit on one line in the direction the diagram runs.
samestep a b c | These boxes sit in the same step, whatever the arrows would have done.
order p: a b c | The order of what comes out of `p`, left to right.
side x left | `x` and everything after it falls on the left of the first `sameline`.
side x right | On the right.
apart a b: 2 lines | Exactly how many lines sit between these two.
between a b: x | `x` sits at the middle of what the boxes before the colon cover.
covers x: a b c | `x` is as wide as the boxes named, without you writing how many.

## Grouping and coloring

group g "Words" { a b } | A region drawn around these, placed as one thing. Groups may hold groups.
group g "Words" { flow up; a b } | The same, running its own way inside while the diagram places it as one thing.
lane l "Words" { a b } | A band behind these, running the length of the diagram.
role r { a, b -> c } | These boxes and arrows play role `r`. A theme says what that looks like.

## The diagram itself

diagram "Words" | The name, set larger in a band at the head of the page.
diagram "Words" { flow down } | The name, and which way the diagram runs.
flow down | It runs down the page. Inside a `group` block it sets that group instead.
flow right | It runs across the page.
flow up | It runs up the page.
flow left | It runs across the page, the other way.
grid { unit 4pt } | The size everything else is a whole number of. The only place a length is written.
grid { cell 24 x 8 } | How wide and how deep one box is, counted in units.
grid { gutter 6 } | The gap between boxes side by side.
grid { rhythm 8 } | The gap between one step and the next.
grid { face "DejaVu Sans" 9pt } | The face the words are set in, and the size. Boxes are measured with it, and quad carries this one face.

## The theme, a separate file

--theme f.toml | Hands the file below to any command. It holds what is true of every diagram in a project, so a source names none of it.
[grid] | Opens the measurements. A value left out keeps the built-in one; a value written wrongly is refused by name.
unit = "4pt" | The same five as the `grid` block above, written as TOML.
cell = [24, 8] |
gutter = 6 |
rhythm = 8 |
face = "DejaVu Sans" |
size = "9pt" | The type size. Naming it scales the three below unless you name those too.
leading = "11.25pt" | Line to line.
label = "7.2pt" | The size a word on an arrow is set at.
title = "13.5pt" | The size the diagram's name is set at.
[style] | Opens how the drawing is made, apart from the ink a role decides.
lane = "#f4f5f7" | The shade behind a lane band. Bands alternate between it and the page.
page = "#ffffff" | The page itself, which is also what a word on an arrow is set on.
group = "#71757c" | The rule drawn round a group.
rule = "0.7pt" | How wide that rule is drawn.
dash = "3pt" | How long each of its dashes.
loops = "square" | A loop on one box turns three corners.
loops = "round" | It is three quarters of a circle instead.
corners = 100 | Every arrow turns a square corner, which is the house value.
corners = 0 | Every arrow that turns is a curve with no straight part left. Anything between the two keeps that share of each corner.
[role.default] | Opens the ink everything falls back to.
stroke = "#1c1e22" | The line round a box, and the arrows.
fill = "#ffffff" | Inside a box.
text = "#1c1e22" | The words.
width = "1pt" | How wide a line is drawn.
dash = "4pt" | How long each dash, where something is dashed.
head = "6pt" | How long an arrowhead is.
dashed = false | Dashes the outlines and the arrows alike.
[role.error] | Opens the ink for one role. Any name you invent in a `role` statement can have a table here, and it keeps what it does not name.

## Running it

quadc build f.quad -o f.svg | Draws it.
quadc build f.quad -f pdf -o f.pdf | Draws it as PDF.
quadc build f.quad -f tikz -o f.tex | As TikZ, to set in a LaTeX document.
quadc build f.quad -f text -o f.txt | As box-drawing characters, to read in a terminal.
quadc build f.quad -f json -o f.json | As the finished geometry, for a tool that draws it itself.
quadc fmt f.quad | Writes the file back in its canonical form.
quadc lint f.quad | Counts what is worth reducing.
quadc suggest f.quad | Offers an order that crosses fewer arrows.
quadc why f.quad a | Says which statement decided where box `a` sits.
