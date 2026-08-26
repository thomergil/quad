Every statement, one line each. The book teaches these in order; this page is for looking one up
afterwards. A word in `code` is written exactly as it appears.

## Drawing something

box a "Words" | A box. The words are optional; without them the box is empty.
choice a "Words?" | A diamond, for a question with more than one answer coming out of it.
end a "Words" | A rounded box, for where a diagram stops.
io a "Words" | A slanted box, for something going in or coming out.
note a "Words" | A box with a folded corner, for a remark rather than a step.
mark a "Words" | A triangle, for drawing attention to something.
a -> b | An arrow from `a` to `b`. Either name may be one you have not declared, and the box appears.
a -> b : yes | The same arrow with a word on it.
a.right -> b | The same arrow, made to leave by the right side of `a`.
a ~> b | An arrow allowed to take any route, for the one that would otherwise go the long way round.
edge e a -> b | Names an arrow, so `role` can pick it out.

## Saying what lines up

sameline a b c | These boxes sit on one line in the direction the diagram runs.
samestep a b c | These boxes sit in the same step, whatever the arrows would have done.
order p: a b c | The order of what comes out of `p`, left to right.
side x left | Which side of the first `sameline` `x` and everything after it falls on. `right` is the other.
apart a b: 2 lines | Exactly how many lines sit between these two.
between a b: x | `x` sits at the middle of what the boxes before the colon cover.
covers x: a b c | `x` is as wide as the boxes named, without you writing how many.

## Grouping and coloring

group g "Words" { a b } | A region drawn around these, placed as one thing. Groups may hold groups.
lane l "Words" { a b } | A band behind these, running the length of the diagram.
role r { a, b -> c } | These boxes and arrows play role `r`. A theme says what that looks like.
kind k box spans [1, 2] | A new kind of box: its shape, and how wide it is allowed to grow.

## The diagram itself

diagram "Words" { flow down } | The name, set larger in a band at the head of the page, and which way the diagram runs.
flow down | Which way it runs: `down`, `right`, `up` or `left`. Inside a `group` it sets that group.
grid { unit 4pt } | The size everything else is a whole number of. The only place a length is written.
grid { cell 24 x 8 } | How wide and how deep one box is, counted in units.
grid { gutter 6 } | The gap between boxes side by side.
grid { rhythm 8 } | The gap between one step and the next.
grid { face "DejaVu Sans" 9pt } | The face the words are set in, and the size. Boxes are measured with it. quad carries this one face.

## Running it

quadc build f.quad -o f.svg | Draws it. `-f` picks svg, pdf, tikz, json or text.
quadc fmt f.quad | Writes the file back in its canonical form.
quadc lint f.quad | Counts what is worth reducing.
quadc suggest f.quad | Offers an order that crosses fewer arrows.
quadc why f.quad a | Says which statement decided where box `a` sits.
