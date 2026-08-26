# Every statement in quad

One entry per statement: what you write, what it does, what it is measured against, and what it
refuses. Read the entry for a statement before reaching for it the first time.

## Contents

- [The two blocks](#the-two-blocks) — `grid`, `diagram`
- [Declaring a box](#declaring-a-box) — the six shapes, labels, `kind`
- [Arrows](#arrows) — `->`, `-->`, `<->`, `~>`, chains, sides, `edge`
- [Saying what lines up](#saying-what-lines-up) — `sameline`, `samestep`, `order`, `side`, `apart`, `between`, `covers`
- [Structure](#structure) — `group`, `lane`
- [Coloring](#coloring) — `role`
- [Names](#names) — what is legal, and the reserved words

## The two blocks

Both go at the top of the file, once each, `grid` before `diagram`, and both before any
declaration. Anywhere else is a parse error.

### `grid`

```quad
grid { unit 4pt; cell 24 x 8; gutter 6; rhythm 8; face "DejaVu Sans" 9pt }
```

The typographic scale, and the only place in a source file where a length may appear. Set as few
values as you like; the rest keep the theme's.

| Key | Meaning | House value |
| --- | --- | --- |
| `unit 4pt` | the size every coordinate in the output is a whole multiple of | `4pt` |
| `cell 24 x 8` | one box, in units: width then height | `24 x 8` |
| `gutter 6` | the gap between boxes side by side, in units | `6` |
| `rhythm 8` | the gap between one step and the next, in units | `8` |
| `face "DejaVu Sans" 9pt` | the face the words are set in, and its size | `DejaVu Sans` at `9pt` |

The unit and the size go together. Raising `unit` alone makes every box bigger without making the
type any larger, and the label is then lost in the middle of it.

`face` may only name a face the compiler carries, which is `DejaVu Sans`. Naming another is
refused rather than measured with the one at hand — measuring with a face you are not drawing with
would produce a diagram nobody asked for.

Prefer a theme file over this block. The grid is the typography of a whole project, the way a house
grid holds across every page of a book; the block is the override for the one diagram that needs
its own proportions.

### `diagram`

```
diagram "Order pipeline"
diagram "Order pipeline" { flow down }
```

Names the drawing. The name is set larger than a box's words, in a band of its own at the head of
the page. At most one, and optional: a file that leaves it out, or names the drawing nothing, gets
no band and a page exactly as tall as it would be without the statement.

The block after the title carries the flow, and nothing else. Braces holding nothing say nothing,
so write the bare statement where there is no flow to set.

### `flow`

```
diagram "T" { flow right }
group g "G" { flow up; a b }
```

`down`, `right`, `up` or `left`. It is the direction steps progress in, and the default is `down`.

`flow` is never written on its own at the top level — it belongs inside a `diagram` or a `group`
block. Inside a group it sets that group and nothing outside it.

Because every other statement is written against the flow rather than against the page, changing
this one word turns the whole diagram and nothing else in the file has to change.

## Declaring a box

```
box    a "Words"
choice a "Words?"
end    a "Words"
io     a "Words"
mark   a "Words"
note   a "Words"
```

| Shape | Drawn as | Reach for it |
| --- | --- | --- |
| `box` | rectangle | a step. The default. |
| `choice` | diamond | a question with more than one answer coming out of it. |
| `end` | rounded box | where a diagram starts or stops. |
| `io` | slanted box | something going in or coming out: a form, a file, a message. |
| `note` | box with a folded corner | a remark rather than a step. |
| `mark` | triangle | pointing at something rather than doing something. |

All six take the same room, so a diamond and a rectangle in one diagram still line up. The shapes
differ in how much text they hold: a diamond's inscribed rectangle is about half a box's, and a
triangle's sits in the lower half of the cell.

**A name on its own is a box labeled with its own name**, and so is a name that appears only as an
end of an arrow. `a -> b` on its own declares both. Write the declaration only to give a box
different words or a different shape.

### Labels

Each quoted string is one line:

```quad
box charge "Charge card" "via Stripe"
```

Your breaks are kept. quad breaks a line further, by the Unicode line-breaking rules, only where
one still does not fit. Inside a string `\"` is a quote mark and `\\` a backslash.

Where a label breaks is not cosmetic. The text is fitted into the box and the whole kind is
promoted to the widest span any of its members needed, so a break decides how wide every box of
that kind comes out.

### `kind`

```quad
kind stage box    spans [1, 2]
kind gate  choice spans [1]
```

Names a sort of box: the shape it takes, and the widths it may use, counted in lines and written in
ascending order. Then write `stage build "Build"` where you would have written `box`.

Every box of one kind is drawn identically — if one member needs the wider size, all of them take
it. That is what makes two boxes of a kind comparable, and it is why a kind is worth declaring at
all: with no `kind` anywhere, every box in the diagram is one size.

With one width allowed, a label that does not fit is a compile error rather than a box that
overflows.

Refuses: spans that are not ascending; a label that does not fit the widest span the kind may take.

## Arrows

```
a -> b                      an arrow
a -> b : yes                one word on it
a -> b : "sends the batch"  more than one word — the quotes are required
a -> b -> c                 a chain, the same as writing each arrow out
a --> b                     dashed
a <-> b                     a head at both ends. One arrow, not two.
a ~> b                      released from the right angles: straight, at whatever angle that takes
a -> a : retry              a loop, leaving one side and returning by another
```

**Quote a label with a space in it.** `a -> b : sends the batch` compiles, labels the arrow
`sends`, and declares two boxes called `the` and `batch`.

Two arrows between the same pair stay two arrows. quad never merges them and never splits one, and
each takes its own place on the side of the box so both labels can be read.

An arrow pointing at an earlier box is drawn round the outside rather than back up between the
steps, where it would be read as part of the path forward.

Reach for `~>` where the right angles send an arrow a long way round to say something short.

### Sides

Either end may name the side it uses:

```quad
ok.left -> try.left
collect.out -> audit
a -> b.in
```

Four words: `left` and `right` are the two sides across the flow; `out` is the side steps leave by
and `in` the side they arrive from — the bottom and the top under `flow down`. An end that names no
side is the router's, which is the default and usually right: an arrow leaves by the side facing
where it is going.

A side names a side, never a position, which is why it is in the language where an `at` or an `x`
is not.

Refuses: a loop whose two named sides face the same way. It has to leave by one side and come back
by another.

### `edge`

```quad
edge timeout job -> failed "Timed out"
```

Names an arrow and gives it its own words, so a later statement — in practice `role` — can pick
that one out from several between the same pair.

### An arrow naming a group

Either end may be a group rather than a box:

```quad
authorize -> recovery : declined
```

The arrow is about the whole region: it ends on the rule drawn round it rather than on a box
inside, and the group is placed as one unit so the arrow reserves the room the whole region needs.

Refuses: an arrow naming a group that holds no box; an arrow whose two ends name one group, since a
loop leaves one side of a *box* and comes back by another.

## Saying what lines up

### `sameline a b c`

These boxes sit on one line in the direction the diagram runs — down the page under `flow down`,
across it under `flow right`. Other boxes fill in around them.

It claims nothing about arrows: boxes that never meet can still be told to line up. Where they do
form a path, the arrows between them come out straight, because straightness follows from sharing a
line.

You cannot pick which line they land on. That is the compiler's.

This is the statement to reach for first. Naming the main path with it is what makes a diagram read
as one thing with branches, rather than as a shape.

**It pulls against `lane`.** A lane is a band of lines, and `sameline` puts boxes on one line, so a
path that hands over from one lane to the next cannot also be straight. Handing over is what lanes
are for, so in a swimlane diagram the straight path is the one that stays inside a single lane.

Refuses: two boxes that cannot both take one line; a box a `sameline` would pull out of its lane.

### `samestep a b c`

These boxes share one step, whatever the arrows would have said. Reach for it when two things
happen at the same stage and no arrow says so.

When it moves a box to a later step, everything after that box moves a step later too.

Refuses: two `samestep` statements naming one box where each pushes the other later.

### `order p: a b c`

The left-to-right order of what comes out of `p`. It overrides source order for that one box and
leaves the rest of the diagram alone.

Without it, successors go in the order their arrows were written. Reach for `order` only where the
order you want in the picture is not the order you want in the file.

### `side x left` / `side x right`

Which side of the first `sameline` `x` and everything after it falls on, and the side a loop on `x`
leaves from.

**It is measured against the first `sameline` in the file**, so a diagram needs one for `side` to
mean anything.

### `apart a b: 2 lines`

`a` and `b` sit exactly that many lines apart across the flow. Either may be a box or a group.

This is how far apart two paths, two branches or two groups are, and it is the only intent
statement that carries a number. It counts the distance between them, not the space left between:
`apart a b: 1 lines` puts them next to each other. It is also how a box comes off a line something
else is on, which is what keeps a branch out of the way of a path you are holding straight. A line is what `sameline` puts boxes on — never a length. When the
count ages it fails as a named conflict rather than as a slightly wrong picture, which is the
difference between it and a coordinate.

Refuses: fewer than one line; a count that cannot hold alongside everything else asked of those two
boxes.

### `between a b: x`

`x` takes the line holding the middle of what the named boxes cover.

A box is already centered over its successors by default. Write this where the centering has to be
exact: unlike the default it breaks no tie, so if the middle falls in a gap rather than on a line
the compiler stops and names the statement. Writing it at both ends of a fork — over the box the
branches leave and the box they meet at — is what makes a diagram come out symmetrical.

Refuses: a subject naming itself; a middle that falls in a gutter.

### `covers x: a b c`

`x`'s footprint spans every line from the first to the last that the named boxes occupy. Under
`flow down` that makes a box as wide as the ones it serves; under `flow right`, as tall.

The point is that you never write how many. Add a fourth worker and the broker is still the right
size. The arrows from a covering box also come out straight rather than jogged, because its long
sides carry one port per line covered.

Refuses: a subject naming itself; boxes that sit outside the block the subject would span.

## Structure

### `group g "Label" { a b }`

A region drawn around these boxes, placed and aligned as one thing: nothing from outside lands
among its members, and moving it moves them all. The label is optional.

Groups nest, and a box belongs to the innermost group that names it. A group may declare its own
`flow`, which lays its members out that way while the diagram places the group:

```
group recovery "Recovery" { flow right; log notify hold }
```

That is how an aside reads as an aside, and how one band of a diagram reads the other way from the
rest.

The name may be an end of an arrow — see [An arrow naming a group](#an-arrow-naming-a-group).

Refuses: a group written inside itself; a box claimed by two groups; a group whose members are
spread across two lanes.

### `lane l "Label" { a b }`

A band of lines behind these members, running the length of the diagram across the flow: columns
under `flow down`, rows under `flow right`. Members may be boxes or groups.

This is the swimlane of a process diagram, and it carries what the graph does not: which actor owns
a step. Lanes lie across the diagram in declaration order, each box belongs to at most one, and
each band is as wide as its own members need — a wide lane does not widen its neighbors.

A lane has no direction of its own. A band that has to read the other way holds a `group` that
declares one. A lane may hold nothing, and then it reserves an empty band.

A lane and a `sameline` over a path that crosses it cannot both hold — see [`sameline`](#sameline-a-b-c).

Refuses: a box in two lanes; a group spread across two lanes; a box a `sameline` would pull out of
its lane.

## Coloring

### `role r { a, b -> c }`

These boxes and arrows play role `r`. Members are separated by commas, and an arrow is written the
way it is written anywhere else.

`role` says what a thing *is*, never how it looks. What a role looks like lives in a theme file
outside the source, so one statement covers every member, the reason survives in the file, and a
diagram cannot be colored one box at a time. Deleting every `role` statement from a source leaves
every coordinate identical.

The built-in theme knows `error`, `external` and `muted`. Any other name is yours to invent: a
theme that does not define your name draws those boxes like any other, so an unknown role is never
an error.

A role with one member is usually a nudge wearing a role's clothes, and `quadc lint` counts them.

## Names

A name is letters, digits and underscores. **A dash is read as the start of an arrow**, so
`my-node` is a parse error; write `my_node`.

These words are reserved and can never be a name:

```
apart between box cell choice covers diagram down edge end face flow grid group
gutter in io kind lane left lines mark note order out rhythm right role sameline
samestep side spans unit up
```

`end` and `in` are the two that catch people. Reserving them is what lets a list of names end at
the next keyword, so a statement can be wrapped across lines wherever it reads better.

A comment runs from `#` to the end of the line. Inside a quoted label a `#` is just a character.
