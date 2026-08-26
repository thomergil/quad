# quad — a flow-diagram language that typesets its layout

Uniform boxes, aligned edges and equal gaps are not settings to tune. They are properties the output
should be unable to lack.

## 01 Verdict of the survey

> **No existing system makes typographic layout a guarantee.**
>
> Every property wanted here — one box size, aligned box edges, constant gaps, evenly spaced
> arrows — exists somewhere as an option, as a constraint you write by hand, or as one soft
> objective among twenty. In no system is it a property the output is *required* to have.

The two families below both come close, and each misses in the opposite direction. Automatic engines
decide the arrangement well and leave the geometry loose. Constraint systems get the geometry
exactly right and make you restate it by hand after every edit.

## 02 The systems that already exist

### Automatic layout, alignment as an objective

| System | Uniform box size | Alignment | Equal spacing |
| --- | --- | --- | --- |
| [Graphviz dot](https://graphviz.org/doc/info/attrs.html) | per node, via `fixedsize` + explicit width/height | `rank=same`; [`group=`](https://graphviz.org/docs/attrs/group/) straightens shared-group edges | `nodesep`/`ranksep` are minimums; `ranksep=equally` covers ranks only |
| [Mermaid](https://github.com/mermaid-js/mermaid) | none — open requests since [#653](https://github.com/mermaid-js/mermaid/issues/653), [#838](https://github.com/mermaid-js/mermaid/issues/838), [#3773](https://github.com/mermaid-js/mermaid/issues/3773) | none — [#3723](https://github.com/mermaid-js/mermaid/issues/3723) asks for same-rank | none |
| [D2](https://d2lang.com/tour/grid-diagrams/) | inside a grid: one width per column, one height per row | grid, plus `near` | `grid-gap`, `vertical-gap`, `horizontal-gap` |
| [ELK layered](https://eclipse.dev/elk/reference/algorithms/org-eclipse-elk-layered.html) | size options, never equalized across nodes | Brandes–Köpf placement, `bk.edgeStraightening`, `priority.straightness` | spacing options are minimums |
| [yFiles](https://docs.yworks.com/yfiles-html/api/AlignmentStage.html) | no | `AlignmentStage` snaps nodes onto shared coordinates; grid mode in hierarchical layout | partly |
| [HOLA](https://ialab.it.monash.edu/~dwyer/papers/hola2015.pdf) | no | grid alignment introduced by local improvement after orthogonalization | node distribution in a refinement pass |
| [PlantUML](https://plantuml.com) | no | `together`, weakly | no |

dot and ELK are the strongest here, and their documentation states the limit: they *prefer* straight
edges and *bound* spacing from below. Neither can express “every gap in this picture is the same
gap”, because that sentence is not in their output model.

[HOLA](https://ialab.it.monash.edu/~dwyer/papers/hola2015.pdf) is the closest research result to the
goal. It was built from user studies of how people lay out orthogonal diagrams by hand: decompose
into a biconnected core plus peripheral trees, stress-minimize the core to expose symmetry,
orthogonalize onto a grid, re-attach trees into faces, refine with local alignment and node
distribution. [ARCOL](https://arxiv.org/abs/2603.29618) (2026) adds aspect-ratio control. It remains
a sequence of heuristics whose result you accept rather than specify.

### Exact geometry, because you write it yourself

| System | Model |
| --- | --- |
| [Pikchr](https://pikchr.org/home/doc/trunk/doc/userman.md) / PIC | Every shape has default dimensions and is placed against a previous shape’s compass anchor. Uniform size is idiomatic: size the first shape, reset the default. No graph layout at all. |
| [TikZ](https://tikz.dev/gd) | `matrix`, `chains`, `positioning`, `minimum width` give exact control; the Lua `graphdrawing` library adds automatic layered layout, which then behaves like the engines above. |
| [Bluefish](https://vis.csail.mit.edu/pubs/bluefish/) `UIST ’24` | Diagrams from composable relations: Align, Distribute, Stack, Background, Arrow, Line. One-pass local propagation, not a solver. Conflicts surface as errors through dimension ownership; circular constraints are inexpressible. |
| [SetCoLa](https://jhoffswell.github.io/website/resources/papers/2018-SetCoLa-EuroVis.pdf) `EuroVis ’18` | A DSL for constraints over *sets* of nodes picked by data property, compiled to WebCoLa. Constraint types: alignment, position, order, circle, cluster, hull, padding, plus positional guides. |
| [Penrose](https://penrose.cs.cmu.edu/) | Substance / Style / Domain languages; Style declares objectives and constraints and a numerical optimizer finds the diagram. You are programming a layout, not describing a flow. |
| [Adaptagrams](https://www.adaptagrams.org/) | libcola and libavoid: the reference C++ implementation of constrained layout with separation and alignment constraints, plus orthogonal connector routing. A library layer, not a language. |

These do produce exact alignment. The cost is that alignment is your work, per diagram, and it does
not survive an edit: add a node and the hand-written relations are wrong again.

### Already discretized, and therefore already tidy

Two old, small systems get the visual result right by construction.
[blockdiag](http://blockdiag.com/en/) puts every node in a grid cell and gives every node the same
size by default (`node_width = 128`, `node_height = 40`).
[Graph::Easy](https://metacpan.org/pod/Graph::Easy) has a Manhattan-grid layouter and renders to
ASCII, box-drawing characters, HTML tables or SVG. Both are weak at deciding arrangement, and both
are tidy.

**Every system that reliably produces even spacing does it by discretizing the output space, and
every system that fails at it uses continuous coordinates.**

## 03 The fault in the mainstream tools

Three causes, all in the output model rather than the algorithm.

1. **Box size is derived from label text.** Longer label, wider box. Sizes vary across the diagram
   with no relation to meaning.
2. **Spacing options are minimums, not values.** A layout satisfying every minimum can still put a
   different gap between each pair of boxes, and normally does.
3. **Coordinates are continuous.** Placement minimizes a weighted objective over the reals. Two
   boxes land 3 units apart and the next pair 3.4 units apart, because nothing in the model prefers
   the round number. Alignment is one term in a sum, so it loses whenever another term is heavier.

An eye reads unequal gaps as meaning. Gaps of 15, 23 and 34 look like a grouping that isn’t there.

![The same five-node flow drawn twice. On the left, as a continuous-coordinate engine emits it: three different box widths, five diagonal edges, and row gaps of 15, 23 and 34 units. On the right, typeset on column tracks: one box size, row gaps all 26 units, the main path dead straight down one track, the branch routed orthogonally through a lane, and every box edge landing on a dashed grid line.](img/design-output-models.svg)

**One graph, two output models.** Left: three box widths, three different row gaps, five diagonal
edges. Right: one size class, one gap value, the main path dead straight down a single track, and
the branch routed through a lane in the row gutter. The dashed verticals are column grid lines —
every box edge lands on one, which is what makes edges line up between rows holding different
numbers of boxes.

## 04 The design: make untidiness unrepresentable

The diagram is typeset on a **modular grid**, the way a page is. Position and size are integer
counts of grid tracks. The compiler has no way to emit a 3.4-unit gap because no such gap exists in
the coordinate model.

### The grid

Five numbers set the whole diagram’s proportions, declared once and never per node: the base unit
`u` (default 4pt); the base cell `w × h` (default 24u × 8u); and the gutters `g` and `v`, written
`gutter` and `rhythm` in the `grid` block. From these, the column pitch is `p = w + g` and the row
pitch is `q = h + v`. One set of column tracks and one set of row tracks span the entire drawing.

A node’s footprint is a whole number of tracks: `k` columns wide is `k·p − g`, `m` rows tall is `m·q
− v`. That is the CSS-grid and typographic-column rule, and it produces the property asked for — a
wide box and a narrow box in different rows still have their left and right edges on column grid
lines, so those edges line up vertically down the whole page. It holds for every node without the
author writing an alignment constraint between two named nodes.

![A column track lattice of pitch p equals w plus g. The top row holds three single-track boxes; the bottom row holds a single-track box and a two-track box whose width is exactly two pitches minus one gutter, so its left and right edges land on the same grid lines as the boxes above it.](img/design-tracks.svg)

**Why a second size class still aligns.** The two-track box is `2p − g` wide, so its left edge sits
on the same grid line as the box above it and its right edge on the far grid line of the next track.
Track four is empty: tracks are a lattice, not a packing.

### Size classes, with text fitted to the box

Box size is chosen first and text is fitted into it, the inverse of the mainstream tools in section
02. Nodes belong to **kinds**; a kind declares its shape and the column spans it may use, normally
`[1]`, sometimes `[1, 2]`. For each node the compiler measures the label with real font metrics,
line-breaks it by UAX #14, and picks the smallest allowed span that fits the shape’s *inscribed*
text rectangle. It then promotes every node of that kind to the largest span any of them needed. The
span a kind settles on is its **size class**, so a diagram has one size class per kind.

So within a kind every box is identical, always. Shape and footprint are separate: a `box` and a
`choice` that both settle on one track have the same footprint, so the default across a whole
diagram is one cell size for everything, whatever mix of shapes it holds. When a single size cannot
hold the text, the second size is an exact multiple of the first. The inscribed rectangle of a
diamond holds roughly half a box’s text, so those kinds promote to two tracks sooner. Where in the
cell that rectangle sits is part of it: a diamond holds its about the center and a triangle holds
its in the lower half, so the label block is dropped onto whichever half its shape offers rather
than centered for all six.

### Ports and channels

Each cell side carries a lattice of port slots at integer-unit offsets from its center. For `n`
edges on a side of width `w`, the slot spacing is `⌊w/(n+1)⌋` units and the slots are centered, which
keeps every port on the grid and every gap between ports identical. The spacing never falls to
nothing: it floors at one unit, or two where an even `n` needs its slots to straddle the center,
so a short side never hands two ports one point. A straight-through edge takes
the center slot; the rest fill outward, each on the side it arrives from.

**An edge leaves by the side facing where it is going.** A successor standing under the node keeps
the trailing side, so a path straight down stays straight and an aligned path reads as one line; a
successor standing off to the side leaves by that side, because dropping into the row gutter and
doubling back under the node is a bend more and a line the eye has to follow. The arriving end is
always the leading side, so “into the top” still means “the next rank”. A port also lies on the
shape’s drawn outline: a box meets its cell side along the whole length and takes a lattice, while a
diamond touches its cell at four points, so each of its sides carries the one port at its center and
anything further spreads to the sides facing it.

![Left: four arrows leaving a box at uneven offsets of 18, 26 and 14 units, as a router places them. Right: the same four arrows on centered port slots 42 units apart, symmetric about the box center line.](img/design-ports.svg)

**Equidistant arrows, by construction.** Four edges on a side give slot spacing `⌊w/5⌋`, centered on
the dashed axis, so the fan is symmetric and evenly spaced whatever the fan-out.

That lattice is only as well defined as `n`, so the language settles what counts as an endpoint
before any geometry exists. **Parallel edges are edges**: two edges between one pair of nodes take
two slots and two label bands, never merged and never split. **A self-loop is one edge with both
endpoints on one node**, on two different sides, taking one slot on each and counted once on each;
it leaves the outward side, east under `flow down` and mirrored by `side`, and re-enters the leading
side. A second loop on one node takes the next corner, because two on one corner would be one loop
drawn twice. Between its two sides the route turns through three right angles, and a theme may take
them in one sweep instead — three quarters of a circle — by writing `loops = "round"`; that circle
sits on the corner and gives up radius until it stands clear of every other box. And on the long
sides of a `covers` node the slots sit on the centers of the tracks it covers rather than on the
`⌊w/(n+1)⌋` lattice, which is still equidistant because tracks are evenly pitched, and which keeps
those edges straight rather than jogged.

Every gutter is a routing corridor holding a fixed number of **channels**: vertical channels in
column gutters, horizontal channels in row gutters. Orthogonal edges run in channels and turn only
at channel intersections. A theme may ease those turns into curves instead. `corners` names the
share of a corner a route keeps: 100 is the right angle, and 0 leaves no straight part of a route
at all. The curve is a quadratic on three whole-unit points — one back along each of the two runs
the corner joins, and the corner as the control point — so it leaves each run along that run and
the line has no kink where the two meet. Every run is halved at a grid point neither of its corners
may reach past, so at 0 the curves meet on that point and nothing between them is straight. A run
ending on a node has one corner only, and gives its whole length to it. A curve is drawn only where
the route turns and has room on both sides to turn in, so an edge I5 draws straight is straight
under every share. An edge label is set beside a run of its own edge rather than across it, in the
gutter that run passes through, so it keeps clear of every box, every other label, every other
route, and the room each curve takes. Where nothing is clear it goes beside its own run anyway:
a label a reader cannot tie to a line is worse than one that overlaps. Which run of its own edge
it takes matters as much: the emptiest is tried first and the longest only among equals, because a
run with another route alongside gives the reader two lines to hang the word on. Boxes are drawn
over routes, so a run is first clipped to the part of it a shape does not hide: a label beside the
hidden part would read as an annotation on the shape.

### Lanes and the title band

A **lane** is a named band of tracks running the length of the diagram across the flow: column
tracks under `flow down`, row tracks under `flow right`. Lanes partition the cross axis in
declaration order, each node or group belongs to at most one, and this is the swimlane of a process
diagram — it carries what the graph does not, which actor owns a step.

Each lane is as wide as its own members need, in whole tracks. This page said the opposite for a
while — every lane the widest count any one of them needed, sized the way a kind is — and building
it showed the analogy was the weak link: a size class exists so two boxes of one kind are
comparable, and two lanes are two actors rather than two boxes of one kind. The cost was plain on
the page, a lane holding a group of three forcing three empty tracks on every lane beside it.
Boundaries lie on gutter center lines, so the gap between the last box of one lane and the first of
the next is still exactly `g` and I3 never notices a lane was drawn.

A diagram that names itself gets a band of its own at the head of the page, above the lane titles
and above the margin. It holds one line set at the theme's title size, with half a line of air
over it, and nothing else is drawn in it, a lane's band included. A line is never shorter than the
type set on it, so a theme whose leading is tighter than its face still gets a band its own name
fits inside. The band is on the page's vertical axis whatever the flow, because a name reads at
the top of a sheet: on the axis the flow runs along it would stand beside the drawing rather than
over it under `flow right`, where a name never goes. It is not the margin — the margin stays one
number for the whole diagram, and the band sits above it — though the margin does grow for a name
wider than the drawing, so a name is never cut off by the page edge. A diagram that does not name
itself, or names itself nothing, gets no band, and the page is exactly as tall as it would be
without the statement. The name is set larger than a box's words, so it does not read as another
box's label.

## 05 The invariants

These are the compiler’s contract. They hold for every diagram it emits, or it emits nothing.

- **I1 — Grid.** Every coordinate in the output is an integer multiple of `u`.
- **I2 — Uniform size.** All nodes of one kind have identical footprints, except a node whose extent
  across the flow is set by `covers`. Every footprint is a whole number of tracks on both axes, so
  all node edges lie on grid lines.
- **I3 — Constant gutters.** Every horizontal gap between adjacent cells is exactly `g`; every
  vertical gap between rows is exactly `v`. These are values, not minimums.
- **I4 — Rhythm.** Ranks sit at exact multiples of their axis pitch from the first rank — `q` where
  the flow runs down or up, `p` where it runs left or right — and consecutive ranks are equidistant.
  Measured from the first rank because the page carries a margin: a channel outside the last track
  is as much part of the drawing as a box, so the diagram is the track grid with room around it for
  the ones its routes used.
- **I5 — Straightness.** An edge between two nodes on the same column track is one straight segment.
  A region stands on no track, so an edge ending on one is outside that clause. Every other edge is
  orthogonal, bending only at channel intersections. A theme that eases a bend into a curve does
  not move it: all three of the curve's points are whole units on the route's own runs. A self-loop
  drawn round is the exception, and what holds it is that every corner is a quarter point of the
  circle it names.
- **I6 — Ports.** Ports on one side of a node, or of the rule drawn round a group, sit on one evenly
  spaced, centered lattice at integer-unit offsets. Gaps between adjacent ports on a side are equal, and a fan with no straight-through
  edge is symmetric about the side’s center, except on the long sides of a `covers` node, where
  slots sit on track centers. Parallel edges take one slot each; a self-loop takes one slot on each
  of the two sides it touches. A round one takes its slot on each side and stands at neither: both
  its ends are where its circle meets those sides.
- **I7 — Determinism.** Layout is a pure function of the source text and the grid it is compiled
  against, the theme’s or the `grid` block’s override, including the face that grid pins. Same
  input, same bytes out. No randomness, no iteration count, no version drift.
- **I8 — All or nothing.** If the invariants cannot all hold, `quadc` fails with a diagnostic naming
  the conflict and the two statements that caused it. It never emits an untidy diagram.
- **I9 — Lanes.** The bands run end to end across the tracks in declaration order, each a whole
  number of them, together covering the diagram; lane boundaries lie on gutter center lines; no
  footprint crosses one; and every band holds its own members. A lane naming a group holds that
  group's nodes.
- **I10 — Ink is not geometry.** A `role` changes how its members are drawn and nothing else. Delete
  every `role` statement from a source and the diagram loses its coloring with every coordinate
  identical. This binds roles, not themes: a theme carries the grid as well as the role map, and
  changing the grid is meant to change the geometry — that is what a grid is.
- **I11 — Groups.** A group's region holds its members and nothing else. Nothing outside the group
  overlaps the region drawn round it, on any rank the group reaches across.
- **I12 — The title band.** The band at the head of the page holds the diagram's name and nothing
  else: the name's own line lies inside it, and no node, route, region, lane band or label reaches
  into it. A diagram that does not name itself has no band, so the page carries no room it does
  not use.

I8 separates this from everything in section 02. In every existing tool the failure mode is
an ugly picture. Here it is a compile error: `quadc` refuses to emit a result that violates its own
contract. The conflicts it names all have one shape, two statements that cannot both hold: a node
claimed by two lanes, a group whose members are spread across two lanes, a group written inside
itself, a node a `sameline` pulls out of the lane it belongs to, a `covers` naming nodes its subject
cannot reach, a loop whose two named sides face the same way, an edge naming a group that holds no
node.

**The compiler’s only freedom is global.** It may widen every row gutter to fit more channels, or
promote a whole kind to two tracks. It may never adjust one node, one gap, or one channel — that
local exception is exactly what makes a diagram look hand-fixed.

## 06 The language

Two sections per file: the graph, then the intent. The graph is what the diagram *means*; the intent
is how it should *read*. Keeping them apart means a change to how the diagram reads never touches
the graph.

```
diagram "Order pipeline" {
  flow down
}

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

That source produces the right-hand panel of the first figure. Nothing in it names a coordinate, a
width, or a gap.

### The intent vocabulary

| Statement | Meaning |
| --- | --- |
| diagram "Title" | Names the drawing. The name is set larger than a box's words, in a band of its own at the head of the page. At most one, and optional; a `{ … }` block after it carries the flow, and a file that leaves the statement out — or names the drawing nothing — gets no band. |
| flow down \| right \| up \| left | Direction of rank progression. In the `diagram` block it sets the diagram; in a `group` block it sets that group and nothing outside it. Default `down`. |
| samestep a b c | These nodes share one rank, whatever the layering would have said. |
| sameline a b c | These nodes share one track. It claims nothing about edges: nodes that never meet can still be told to line up. Where they do form a path, I5 draws the edges between them straight, because they share a track. |
| order p: a b c | Left-to-right order of `p`’s successors. Overrides source order locally. |
| side x left \| right | Which side of the first `sameline` `x` and its subtree fall on, and the side a self-loop on `x` leaves from. |
| group g "Label" { a b } | A region drawn around these; placed and aligned as one unit, members contiguous, which I11 holds it to. Groups nest, and a member belongs to the innermost group that names it. `g` may be an edge endpoint, and an arrow naming it ends on the rule drawn round the region rather than on a member. A group carrying its own `flow` lays its members out along that flow while the diagram's layering places the group; where the two flows run on different axes the members share one rank and read across the tracks instead. |
| lane l "Label" { a b } | A band of tracks across the flow holding these members. Lanes partition the cross axis in declaration order, each as wide as its own members need. A lane carries no direction of its own; a band that reads the other way holds a `group` declaring one. |
| covers x: a b c | `x`’s footprint spans every track, across the flow, from the first to the last that the named nodes occupy. Under `flow right` that makes a box as tall as the three it serves; under `flow down`, as wide as them. |
| between a b: x | `x` takes the track holding the center of the named nodes’ combined extent. The explicit form of the default in the pipeline, and unlike the default it breaks no tie: if the center falls in a gutter, `quadc` fails naming the statement and the two outermost members. |
| apart a b: n lines | `a` and `b` sit exactly `n` lines apart across the flow. Either may be a node or a group. This is how far apart two paths, two branches or two groups are, and it is the only intent statement carrying a number. |
| role r { a, b -> c } | These nodes and edges play role `r`. A theme outside the source settles what a role looks like, and also carries the grid and the ink of the diagram's own furniture. |

The vocabulary grew while this design was being written, and every addition had to pass the
rules below. They are what keeps the list from decaying into a
drawing program, and a proposal that fails one does not go in.

1. **A hint names things, or counts tracks — never lengths, never positions.** There is no `at`, no
   `x`, no `width`, no `nudge`. Every existing tool has a numeric escape hatch — `pos` in Graphviz,
   `at (2,3)` in TikZ, a style width in Mermaid — and that hatch is how diagrams become hand-tuned
   drawings that break on the next edit. `covers x: a b c` is the rule doing real work: the same
   picture spelled `x rows [3]` names a number, is wrong the moment a fourth node is added, and is
   not in the language. The line falls at lengths and coordinates rather than at numbers, because a
   length is what leaves the grid: a track count is quantised and relative, cannot express a
   3.4-unit gap and cannot put a box off a grid line. `apart a b: 3 lines` is the one statement
   carrying a number, and when it ages it fails as an I8 conflict rather than as a slightly wrong
   picture, which is the difference between it and `pos`.
2. **The default hint costs no syntax.** Source order is layout order. Section 07 is the argument
   for it.
3. **The file is one diagram; the theme is the house.** `role` says what a node *is*, never how it
   looks, and the map from role to ink lives in the theme, so a role lands on every member at once
   and a diagram cannot be colored one box at a time. The grid is in the theme for the same reason:
   it is the typography of a whole project rather than of one picture, and the in-file `grid` block
   is an override for the diagram that needs its own proportions. The file keeps what is
   true of this diagram and nothing else. That also settles where a new thing goes: a **block**
   holds what is true of the whole document, a **statement** holds what is true of named things, so
   `apart a b: 3 lines` is a statement despite carrying a number.

### Tooling

- `quadc fmt` — canonical source formatting: one edge per line, arrows aligned in a column, intent
  section sorted.
- `quadc lint` — the counts worth reducing: crossings, total bends, aligned edges that are not
  straight, size classes in use, rows whose track fill differs from their neighbors, unreachable
  nodes, edges spanning more than *n* rows, the member driving the lane width, and roles with one
  member, which is usually a nudge wearing a role’s clothes.
- `quadc why <node>` — the derivation of that node’s placement: which row, which statement or edge
  put it there, which track and why, its lane, and any role it carries.

## 07 Automatic, or hints?

The problem splits into the **combinatorial arrangement** — which row each node is in, the order
within a row, which side of a branch a subtree takes — and the **geometry**: the sizes and
coordinates given that arrangement. The two halves have opposite answers.

### Geometry is fully automatic, and must never be a hint

Once the arrangement is fixed there is exactly one tidy geometry, and computing it needs no solver
and no heuristic: sizes come from size classes, positions from track assignment, gaps are constants.
It is arithmetic.

The evidence for this cut is in section 02: everything that reliably produces even spacing
discretizes, everything that fails optimizes over the reals. Discretizing also avoids the hard
theory — [snapping an existing drawing to a grid is NP-hard](https://arxiv.org/abs/1608.08844) for
several objectives, so never draw first and snap after. Never leave the grid.

So alignment, uniform size, equal gaps and even arrow spacing are **guarantees**: the language has
no option, hint, or setting for any of them. **If a user of this language ever has to ask for
alignment, the language has failed.**

### Arrangement cannot be fully automatic, and should not be

1. **It is intractable in general.** Crossing minimization is NP-hard, and the barycenter and median
   heuristics in real engines break ties arbitrarily.
2. **It is underdetermined.** Many arrangements have identical crossing counts and different
   meanings. Which branch is the happy path, which two nodes are peers, whether failure goes left or
   right: the graph does not carry that, and no computation extracts information the input does not
   contain.
3. **The published metric is not this goal.** Purchase’s validation studies found edge crossings
   dominate comprehension, while bends, symmetry and [fixing nodes to an orthogonal
   grid](https://www.dcs.gla.ac.uk/~johnson/talks/16.10.97.helen.html) had no statistically
   significant effect on task performance. Yet when the same group watched people [lay out graphs by
   hand](https://research.monash.edu/en/publications/graph-drawing-aestheticscreated-by-users-not-
   algorithms/), grid alignment was one of the things those people worked at. Both results hold:
   alignment does not make a reader answer questions faster, and people still want it. An optimizer
   tuned on comprehension scores is aiming at the first and will not deliver the second. HOLA exists
   because of that gap, and it still does not match a person on every graph.
4. **Re-optimizing destroys stability.** An engine that re-derives the arrangement reshuffles the
   whole picture when you add one node. That forces the author to re-read the whole diagram, which
   costs more than a diagram that is merely imperfect.

### So source order is the hint, and it costs nothing to write

The arrangement defaults to the order the author already typed. Declaration order fixes row order;
the order of a node’s outgoing edges fixes its successors’ left-to-right order. Move a line, move a
box. This is the *model order* idea from the Kiel work on [controllable Sugiyama
layouts](https://arxiv.org/pdf/2406.11393), where source order propagates through layering, crossing
reduction and node placement to make layouts predictable and stable, at the price of sometimes
accepting more crossings than an unconstrained optimizer would.

Paying that price buys three things at once: control with no syntax to learn, stability under edits,
and determinism (I7) with no tie-breaks to be arbitrary about.

Crossing reduction still runs, but only as an advisor. Crossings are the one aesthetic with strong
empirical support, so they are the number `lint` leads with: binding the order must not mean flying
blind on the thing that measurably matters. `quadc lint` reports the crossing count and `quadc
suggest` prints the source reordering that would reduce it, as a diff the author accepts or ignores.
**The machine proposes; the file decides.** That is the reverse of the usual split, where the engine
derives the order and the author can change it only through per-node attributes.

### The split, in one table

| Property | Who decides | Mechanism |
| --- | --- | --- |
| Box sizes uniform | compiler, always | size classes, text fitted to box |
| Box edges aligned | compiler, always | whole-track footprints |
| Gaps equal | compiler, always | constant gutters, not minimums |
| Arrow spacing even | compiler, always | centered port lattice |
| Bend positions | compiler, always | channels in gutters |
| Lane widths | compiler, always | each lane as wide as its own members need |
| Rows / layering | compiler, author overrides | longest-path layering; `samestep` |
| Where a node sits over its successors | compiler, author overrides | center of their extent, ties to source order; `between` |
| How far apart two columns are | **author** | `apart` |
| Order within a row | **author**, free | source order; `order` to override |
| Which path is straight | **author** | `sameline` |
| Which side a branch takes | **author** | `side` |
| Which side an edge leaves by | compiler, author overrides | the side facing where it is going; `a.right -> b` |
| Grouping | **author** | `group` |
| Which lane a node is in | **author** | `lane` |
| Nodes lined up along the flow | **author** | `sameline` |
| How far a covering node spans | **author** | `covers`, by naming what it covers |
| Direction inside a group | **author** | `flow` in a `group` block |
| A role's appearance | theme, uniformly | `role` plus a theme file: `[grid]`, `[style]` and `[role.<name>]` in TOML, handed to `quadc` as `--theme` |
| Typographic scale | author, once per project | the theme, or a `grid` block overriding it |

**The compiler owns the geometry; the author owns the meaning.** The tools in section 02 do the
reverse: they derive the arrangement and bound the spacing only from below.

## 08 Alternatives rejected

These forks were live during this design. Each is recorded with the reason, so they are not reopened
by accident.

### A typographic mode on an existing language

A `--typographic` flag on D2, or a post-processing pass over Graphviz output. The invariants are
properties of the coordinate model, and both hosts have a continuous model with minimum-based
spacing, so the mode would have to replace layering, placement and routing and would share only the
parser. A pass that snaps the finished drawing is the NP-hard problem above. And I8 cannot be bolted
onto a host whose contract is to always render something: refusing to emit has to be the compiler’s
own decision, taken before any geometry exists.

### A constraint layer over a solver

SetCoLa-style set constraints compiled to WebCoLa, or alignment constraints handed to libcola.
Rejected for the reason in section 02: alignment becomes something the author states per diagram and
restates after every edit. A solver also returns real-valued coordinates, which puts the grid back
on the far side of a snapping step.

### One config block for everything numeric

Folding `grid`, and any statement that carries a count, into a single settings section. Rejected.
The split is between what is true of the whole document and what is true of named things, not
between what has numbers in it and what does not. `apart` names two nodes and belongs beside the
other statements about those nodes; `grid` names nothing and belongs in a block. Sorting by data
type would put two statements about one pair of nodes in different sections of the file, which is
the thing the graph and intent split exists to avoid.

### Gaps in length units

`apart a b: 3u`, or a per-edge `gap`. Rejected, and this is the one rejection the whole document
rests on. I3 says every horizontal gap is exactly `g` and every vertical gap exactly `v`, as values
rather than minimums, and section 03 is the argument for why: an eye reads unequal gaps as meaning,
so gaps of 15, 23 and 34 look like a grouping that is not there. A language that can set one gap can
produce that picture, and no invariant survives being optional. Distance across the flow is
available as `apart a b: n lines`, which moves a path by whole lines and leaves every gap in the
diagram equal to every other. Distance *along* the flow is not offered in any form: a rank is what
the edges say it is, so separation along the flow belongs to the graph rather than to the intent
section.

### Per-node appearance attributes

`reject.fill = red`, or a style block keyed by node name. Rejected in favor of `role` plus a theme.
A per-node attribute is the numeric escape hatch of rule 1 in a different coat: written once per
node, saying nothing about why, and leaving the next reader unable to tell a meaningful red from a
decorative one. Naming the role instead means one statement covers every member, the reason survives
in the file, and I10 can promise that no appearance change ever moves a box.

### A circle at each corner

A circular fillet where a route turns, the way a rounded rectangle is drawn, rather than a
quadratic curve. Rejected. A circle has one radius, so it eats the same length off both runs it
joins, and two runs of different lengths keep a straight remainder on the longer one however tight
a theme asks for — `corners = 0` would then not do what it says. A quadratic takes each of its two
ends from its own run, so every run is spent whole.

### Row spans as a number

`kind broker box rows [3]`, to match the column `spans` list. Rejected in favor of `covers`. A
column span is a number the *compiler* picks by measuring text; a row span written by hand is a
number the *author* picks and then has to maintain. The picture wanted is always “as tall as the
things it serves”, so that is what the language says.

### Crossing minimization on by default, source order only as a tie-break

The conventional arrangement, and what ELK does. Rejected in favor of binding source order. Tie-
break-only ordering means an edit to the source can leave the picture unchanged while an unrelated
edit reshuffles it, which loses the property that makes the default hint worth having. Crossing
reduction survives as `quadc suggest`.

## 09 Building it

### Pipeline

1. **Parse** to a graph plus declarations plus intent statements. Unknown names are rejected here,
   with the line that used them.
2. **Kinds and size classes.** Measure each label with real font metrics, line-break by UAX #14, fit
   to the shape’s inscribed rectangle, pick the smallest allowed span, promote the kind to the
   maximum span used.
3. **Layering.** Break cycles first with a deterministic feedback-arc heuristic, using source order
   as the tie-break, then run longest-path layering over the resulting DAG, subject to `samestep`.
   `covers` is not a constraint here and cannot be: it is defined in terms of the tracks its named
   nodes occupy, and tracks are not assigned until step 5. Self-loops are not cycles: lift them out
   here and restore them in routing. Back edges are sent round the outside, never drawn as a
   diagonal, into a corridor that holds channels the way any other gutter does, so several of them
   nest instead of stacking on one line.
4. **Ordering.** Source order is binding. `order` overrides it; `side` partitions a branch about the
   first `sameline`. Crossings are counted for `lint` and `suggest`, never acted on silently.
5. **Lanes and track assignment.** Size every lane to the track count its own members need and lay
   the lanes across the cross axis in declaration order. Then accumulate subtree widths bottom-up in
   whole tracks and place each node on its tracks in a top-down pass inside its lane, holding each
   `sameline` on one track and each `covers` node across the tracks its `covers` names turn out to
   occupy, resolved here where those tracks are known, with an I8 conflict if the covering node’s
   own rank falls outside the block it must cover. A node whose successors are already placed takes
   the track holding the center of their combined extent; where that extent is an even number of
   tracks the center falls in a gutter, and the node takes the track on the side of its first
   successor in source order, unless a `between` statement named the placement, which is exact or an
   error. That center is quantised to a track and never to half a pitch, since `p` is `27u` under
   the default grid and a footprint offset by `p/2` is not an integer multiple of `u`. The diagram
   axis is fixed once as either a grid line or a track center, so cross-row alignment holds for rows
   with both even and odd track counts.
6. **Routing.** For each edge, in source order, weigh every route it could take — each pair of sides
   the two shapes can carry a port on, and for the routes that turn twice, each channel in the
   gutter between them — and take the best. The weighing is lexicographic rather than a weighted
   sum: a route cutting through a node loses to one that does not however many bends it saves; then
   the one that keeps out of the corridor the flow itself runs through, which is where a back edge
   drawn between the ranks would be mistaken for the path forward; then the one sharing less of a
   channel; then the one crossing fewer already-routed edges; then the one with fewer bends; then
   the one that does not join a side whose middle a straight-through edge has already taken; then
   the one closer to the shape its direction is read in; then the shorter; and last, where either cross side would do, the
   outward one. Ports are placed afterwards, on the lattice of section 04, in the order the routes
   run.
7. **Verify.** Assert I1–I6 and I9–I12 on the finished geometry before emitting; I10 by laying the
   diagram out a second time with every `role` dropped and requiring identical coordinates. A failed
   assertion is a compiler bug and says so.
8. **Emit** SVG, with a TikZ backend for LaTeX, a PDF backend, and a box-drawing-character backend
   for terminals, all from the same integer coordinates and all over one walk of the finished
   geometry. A shape's outline, a label's baseline and an arrowhead's size are each decided once, above
   every backend.

### Reused rather than written

**Reuse:** HarfBuzz or fontkit for font metrics and shaping, and an existing UAX #14 line breaker.
Correct text measurement is the one thing this design cannot approximate, because size classes
depend on it.

**Do not reuse a layout engine.** No Cassowary, no libcola, no ELK. A discrete grid makes placement
a small combinatorial problem, and a continuous constraint solver would fight the grid rather than
serve it. Binding the order removes crossing minimization from the path, which leaves longest-path
layering plus a two-pass track assignment. libavoid is out for the same reason: its routing is
continuous and object-avoiding, where this needs a channel router over a fixed lane graph, which is
both simpler and exact.

### The test suite

The invariants are the test suite. Property tests over generated graphs assert I1–I6 on every
emitted diagram: all coordinates divisible by `u`, one footprint per kind, the multiset of
horizontal gaps a single value, row pitches constant, aligned edges with one segment, equal port
gaps per side. I7 is a golden-file test. I8 is a set of conflicting sources that must each fail with
a named conflict rather than a picture.

---

This document covers the survey, the grid model and invariants, the surface syntax, and the
automatic-versus-hints decision. It does not cover the implementation language and repository
layout, the diagnostic wording, sequence and state diagrams as separate types, interactive editing,
or any incremental or animated re-layout.
