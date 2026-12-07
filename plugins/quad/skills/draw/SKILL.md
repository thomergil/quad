---
name: draw
description: Draw a flow diagram as a quad source file and compile it with quadc into SVG, PDF, TikZ, JSON, or terminal text. Use this skill whenever the user asks for a flow diagram, flowchart, pipeline, state machine, swimlane diagram, architecture diagram, decision tree, sequence of steps, or "a picture of how this works" — and whenever a .quad file is mentioned, opened, edited, or produced. Use it in preference to hand-written SVG, Mermaid, Graphviz, or ASCII art whenever the thing being drawn is steps that happen in an order, with branches, and the output has to stay in a repository and survive editing. It carries the whole language, the compile-and-look loop that catches a wrong picture before the user sees it, and every diagnostic the compiler emits with the fix for each.
---

# Draw a flow diagram with quad

quad is a language for diagrams whose layout is typeset rather than optimized. You write the
boxes, the arrows, and what should line up. The compiler decides every coordinate.

**Nothing in the language names a position, a length, or a color.** There is no `at`, no `x`, no
`width`, no `nudge`, no per-box fill. Reaching for one is the single most common way to write a
file that will not compile. If a diagram needs a box moved, the statement you want names *things* —
`sameline`, `apart`, `covers`, `order`, `side` — and the compiler works out where that puts them.

## When quad is the right tool

Use it for things that happen in an order: a pipeline, a release process, a request lifecycle, a
state machine, a decision tree, a process split across owners. Those are what it draws.

Use something else for an arbitrary graph — a dependency web, a call graph, a network topology, an
entity-relationship diagram. quad will not lay one out well, and Graphviz will.

## Get the compiler

Homebrew where there is one, cargo where there is a Rust toolchain instead. The first of the
three that works is the one that runs.

```sh
command -v quadc || brew install thomergil/quad/quad || cargo install --git https://github.com/thomergil/quad quadc
```

Every command below takes `--theme <file.toml>`; without one the built-in house theme is used, and
that is usually right.

## The loop

Write, compile, **look at the picture**, then fix. Skipping the looking step is how a diagram
that compiles cleanly still comes out wrong — every statement here is legal on its own, and what
goes wrong is two of them meaning something you did not intend together.

```sh
quadc build d.quad -f text -o d.txt && cat d.txt
```

The `text` backend draws the whole diagram in box-drawing characters. Read it. Check that the main
path runs straight, that the branch is on the side you meant, that nothing is in a step it does not
belong in. It is the same geometry the SVG gets, so **where a box sits** in the text is where it
sits everywhere.

**Its labels are not.** A character cell is a coarser grid than a unit, so the terminal quantises a
second time and a label that fits its box in the SVG can still overrun the border in text — around
eleven characters is what a default cell holds there. Judge placement from this output; never
shorten a label because of it. To see whether words really fit, compile it: a label that does not
fit is a compile error, not a picture with the words hanging out.

Then:

```sh
quadc lint d.quad
quadc build d.quad -o d.svg
```

`quadc lint` leads with the crossing count, which is the one aesthetic with real evidence behind
it. If that count is above zero, `quadc suggest d.quad` prints the source reordering that would
reduce it, as a diff to accept or ignore. The count beside it, pairs of runs drawn on one line, is
worth driving to zero first: two arrows drawn along one line read as one, so the second is not on
the page at all. The rest of what it counts is worth reducing rather than worth
eliminating — bends, bends in a path you asked to be straight, size classes in use, steps whose
fill differs from the step before, unreachable boxes, arrows reaching past the next step, and roles
with one member, which is usually a nudge wearing a role's clothes. None of them is an error, and a
diagram is not wrong for having one.

When a box is somewhere surprising, `quadc why d.quad <name>` prints which statement put it there.
It answers in the compiler's own words rather than the ones here: a **track** is a line and a
**rank** is a step.

Formats: `-f svg` (default), `pdf`, `tikz`, `text`, `json`. `-o -` writes a file literally named
`-`, so always give a real path.

## The shape of a file

Two sections, in this order. The graph is what the diagram *means*; the intent is how it should
*read*. Keeping them apart means changing how it reads never touches what it says.

```quad
diagram "Order pipeline" { flow down }

box    receive "Receive order"
choice valid   "Payload valid?"
box    charge  "Charge card"
box    reject  "Reject order"
end    done    "Done"

receive -> valid
valid   -> charge : yes
valid   -> reject : no
charge  -> done
reject  -> done

sameline receive valid charge done
samestep charge reject
order valid: charge reject
role  error { reject, valid -> reject }
```

`diagram` and an optional `grid` block go at the top, once each, `grid` first, before any
declaration. Everything else may appear in any order — the compiler reads the whole file before it
acts on it, so a statement may name a box declared further down.

## Source order is the layout

This is the part that has no syntax and does most of the work.

- **Arrows sort boxes into steps.** `a -> b` puts `b` one step after `a`. Every other statement
  arranges boxes the arrows have already sorted.
- **Declaration order fixes order within a step.**
- **The order of a box's outgoing arrows fixes its successors left to right.**

So move a line and you move a box. Write the happy path first and it lands on the left; write it
last and it lands on the right. Reach for `order` only when the order you want in the picture is
not the order you want in the file.

## Writing the graph

**Boxes.** `<kind> <name> "<label>"`. Six shapes:

| | |
| --- | --- |
| `box a "Step"` | rectangle, the default |
| `choice a "Valid?"` | diamond, for a question with more than one answer out of it |
| `end a "Done"` | rounded, for where a diagram starts or stops |
| `io a "Seed URL"` | slanted, for something going in or coming out |
| `note a "An aside"` | folded corner, for a remark rather than a step |
| `mark a "Here"` | triangle, for pointing at something |

A name on its own line is a box labeled with its own name, and a name that appears only in an
arrow is the same shorthand — `a -> b` declares both. Write the `box` line only to give a box
different words or a different shape.

**Labels.** Each quoted string is one line: `box charge "Charge card" "via Stripe"` sets two. Your
breaks are kept, and quad breaks a line further only where it still does not fit. Write `\"` for a
quote mark inside the words.

**Arrows.**

| | |
| --- | --- |
| `a -> b` | an arrow |
| `a -> b : yes` | one word on it |
| `a -> b : "sends the batch"` | more than one word — **the quotes are required** |
| `a -> b -> c` | a chain, the same as writing each out |
| `a --> b` | dashed |
| `a <-> b` | a head at both ends, one arrow rather than two |
| `a -> a : retry` | a loop leaving one side and returning by another |
| `a ~> b` | released from the right angles: drawn straight at whatever angle that takes |
| `edge timeout a -> b "Timed out"` | names an arrow, so `role` can pick it out |
| `a.left -> b.in` | either end may name its side: `left`, `right`, `in`, `out` |

Two arrows between the same pair stay two arrows, each with its own label and its own place on the
side of the box.

**Kinds.** A kind names a sort of box, so a diagram can tell two sorts apart:

```quad
kind stage box    spans [1, 2]
kind gate  choice spans [1]
```

`spans` is how many lines wide a box of that kind may be. Every box of one kind is drawn the same
size — if one needs the wider one, they all take it, which is what makes them comparable. With one
number allowed, a label that does not fit is a compile error rather than a box that overflows. A
diamond holds about half the words a rectangle does, so keep a `choice` label short.

## Writing the intent

| Statement | What it does |
| --- | --- |
| `flow down\|right\|up\|left` | which way the diagram runs. Inside `diagram { }` it sets the diagram; inside `group { }` it sets that group. Default `down`. |
| `sameline a b c` | these boxes sit on one line in the direction the diagram runs. Arrows between boxes on one line come out straight. |
| `samestep a b c` | these boxes share one step, whatever the arrows would have said. |
| `order p: a b c` | the left-to-right order of what comes out of `p`. |
| `side x left\|right` | which side of the first `sameline` `x` and everything after it falls on, and the side a loop on `x` leaves from. It binds nothing in a file with no `sameline`. |
| `apart a b: 2 lines` | the two boxes sit exactly that many lines apart. `1 lines` is next to each other, not one line of space between. The only statement carrying a number, and the way to take a box off a line something else is on. |
| `between a b: x` | `x` takes the middle of what the named boxes cover. Exact or an error. |
| `covers x: a b c` | `x` is as wide as the boxes named — without writing how many. |
| `group g "Label" { a b }` | a region drawn around these, placed as one thing. |
| `lane l "Label" { a b }` | a band behind these, running the length of the diagram. |
| `role r { a, b -> c }` | these boxes and arrows play role `r`; a theme says what that looks like. |

`references/statements.md` has each of these in full, with what it is measured against and what it
refuses.

## The pictures you will actually need

**Keep the main path straight.** Name the whole path:

```
sameline receive valid charge done
```

**Put a branch on the side you want.** Either write it in the order you want, or say so:

```
order valid: charge reject
```

**Hold two boxes in one step** when no arrow makes them peers: `samestep charge reject`.

**Make a fan-out box as wide as its workers**, without counting them:

```quad
box broker "Message broker"
broker -> wa
broker -> wb
broker -> wc
covers broker: wa wb wc
```

**Put a band behind each owner:**

```
lane customer "Customer" { place confirm }
lane system   "System"   { validate ship }
lane bank     "Bank"     { authorize }
```

Each box belongs to at most one lane, the bands lie in declaration order, and each is as wide as
its own boxes need.

**A lane and a straight path pull against each other, and you have to choose.** A lane is a band of
*lines* — columns under `flow down`, rows under `flow right` — and `sameline` puts boxes on one
line. So a path that hands over from one lane to the next cannot also be straight, and asking for
both is a conflict the compiler names:

```
d.quad: `edge` cannot sit where this puts it and stay in lane `cdn`
```

Handing over between lanes is what lanes are for, so in a swimlane diagram the straight path is the
one that stays inside a single lane. Decide which of the two the diagram is about before you write
either statement.

**Take a box off a line another box is on** with `apart`, which is what moves a branch out of the
way of a path you are keeping straight:

```
apart cached fill: 1 lines
```

**Run an aside sideways inside a diagram running down:**

```
group recovery "Recovery" { flow right; log notify hold }
```

A group is placed as one thing. An arrow may name the group itself, and then it ends on the region
rather than on a box inside it.

`references/recipes.md` has more, each with the source that draws it.

## Coloring

`role` says what a thing *is*. A theme file says what a role looks like, so one source can be drawn
for a slide and for print without editing it, and a diagram cannot be colored one box at a time.

```
role error { reject, valid -> reject }
```

The built-in theme knows three names: `error`, `external`, `muted`. Any other name is yours to
invent — a theme that does not define it draws those boxes like any other, so an unknown role is
never an error. `references/themes.md` is the theme file format.

## Traps

These are the mistakes worth knowing before you make them.

**An unquoted multi-word edge label silently draws extra boxes.** `a -> b : sends the batch` labels
the arrow `sends` and then declares two boxes called `the` and `batch`. It compiles. It is wrong.
Quote any label with a space in it.

**Reserved words cannot be names.** `apart between box cell choice covers diagram down edge end
face flow grid group gutter in io kind lane left lines mark note order out rhythm right role
sameline samestep side spans unit up`. `end`, `in` and `edge` catch people most, because all three
are ordinary words for the thing being drawn: an end state, an inbound step, an edge node.

**A name is letters, digits and underscores.** A dash in a name is read as the start of an arrow,
so `my-node` is a parse error. Write `my_node`.

**`grid` and `diagram` go at the top, once each, `grid` first.** Both are refused anywhere else.

**`flow` is never written on its own.** It belongs inside `diagram { }` or `group { }`.

**`side` is measured against the first `sameline` in the file.** Without one it has nothing to be
measured against, and the statement binds nothing. Where a box has to come off a line, `apart` is
what moves it.

**An arrow back to an earlier box is fine.** It is drawn round the outside rather than back up
between the steps, and a cycle is not an error — `a -> b -> c -> a` draws.

**A lane may hold nothing.** `lane spare "Spare" { }` compiles and reserves the band.

**`between` breaks no tie.** Where the middle falls in a gap rather than on a line, the compiler
stops and names the statement. Reach for it where the centering has to be exact; a box is centered
over its successors by default anyway.

**No coordinates, no lengths, no per-box color.** Covered above, and worth repeating because it is
what a diagram language usually offers. The one place a length may appear in a source file is the
`grid` block.

## When the compiler refuses

It refuses rather than drawing an untidy diagram, and the message names the rule and both
statements that cannot both hold:

```
d.quad: `a` belongs to two lanes
     4 | lane one "One" { a }
       | ^
     5 | lane two "Two" { a }
       | ^
```

Read both spans — the fix is almost always in the one you did not expect. Every message the
compiler can emit, and what to do about each, is in `references/diagnostics.md`.

A message that says a failed invariant is a compiler bug means exactly that: the source is fine
and the bug is quad's.

## References

Read these when the answer is not above.

- `references/statements.md` — every statement in full, and what each one refuses.
- `references/recipes.md` — worked pictures, each with the source that draws it.
- `references/diagnostics.md` — every diagnostic and its fix.
- `references/themes.md` — the theme file, every key and its default.
