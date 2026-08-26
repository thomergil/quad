# quad — a flow-diagram language whose layout is typeset, not optimized

Working name: **quad** (a quad is the blank spacing unit of metal typesetting). Source files
are `.quad`; the compiler is `quadc`. The name is a label and can change without touching
anything below.

This document is the source of truth for the language. `IMPLEMENTATION.md` is the compiler
design that honors it. `docs/quad-design.md` is the same argument as an illustrated document, with figures the
prose cannot carry: the same graph in both output models, why a second box size still aligns,
and port spacing. Edit both when the design changes, or delete that document rather than let it
disagree with this file.

## 1. Verdict of the survey

No existing system makes typographic layout a guarantee.

Every property asked for here — one box size, aligned box edges, constant gaps, evenly
spaced arrows — exists somewhere as an *option*, a *constraint you write by hand*, or a
*soft objective among twenty others*. In no system is it a property the output is
**required** to have.

The survey below is the evidence. Section 3 explains why the mainstream tools produce uneven
output: it follows from their coordinate model.

## 2. The systems that already exist

### 2.1 Tools that lay out automatically and treat alignment as an objective

| System | Uniform box size | Alignment | Equal spacing |
| --- | --- | --- | --- |
| [Graphviz `dot`](https://graphviz.org/doc/info/attrs.html) | `fixedsize=true` with explicit `width`/`height`, set per node | `rank=same` puts nodes on one rank; [`group=`](https://graphviz.org/docs/attrs/group/) straightens edges between nodes sharing a group | `nodesep` and `ranksep` are **minimums**; `ranksep=equally` equalizes rank gaps only |
| [Mermaid](https://github.com/mermaid-js/mermaid) | none. Open requests since [#653](https://github.com/mermaid-js/mermaid/issues/653), [#838](https://github.com/mermaid-js/mermaid/issues/838), [#3773](https://github.com/mermaid-js/mermaid/issues/3773), [#4136](https://github.com/mermaid-js/mermaid/issues/4136) | none. [#3723](https://github.com/mermaid-js/mermaid/issues/3723) asks for same-rank | none |
| [D2](https://d2lang.com) | inside a [grid](https://d2lang.com/tour/grid-diagrams/) only: one width per column, one height per row | grid, plus `near` for absolute-ish placement | `grid-gap`, `vertical-gap`, `horizontal-gap` |
| [ELK layered](https://eclipse.dev/elk/reference/algorithms/org-eclipse-elk-layered.html) | node size options, never equalized across nodes | Brandes–Köpf placement with [`bk.edgeStraightening`](https://eclipse.dev/elk/reference/options/org-eclipse-elk-layered-nodePlacement-bk-edgeStraightening.html), [`priority.straightness`](https://eclipse.dev/elk/reference/options/org-eclipse-elk-layered-priority-straightness.html), `LINEAR_SEGMENTS` | spacing options are minimums |
| [yFiles](https://docs.yworks.com/yfiles-html/api/AlignmentStage.html) | no | `AlignmentStage` snaps nodes onto shared x or y coordinates to get a grid-like result; hierarchical layout has a grid mode | partly |
| [HOLA](https://ialab.it.monash.edu/~dwyer/papers/hola2015.pdf) | no | grid alignment introduced by local opportunistic improvement after orthogonalization | node distribution in a refinement pass |
| [PlantUML](https://plantuml.com) | no | `together` groups weakly | no |

`dot` and ELK are the strongest of these, and their documentation states the limit: they
*prefer* straight edges and *bound* spacing from below. Neither can express "every gap in
this picture is the same gap", because that sentence is not in their output model.

HOLA is the closest research result to the goal. It came from user studies of how people
lay out orthogonal diagrams by hand, and its pipeline is: decompose into a biconnected
core plus peripheral trees, stress-minimize the core to expose symmetry, orthogonalize
onto a grid, re-attach trees into faces, then refine with local alignment and node
distribution. [ARCOL](https://arxiv.org/abs/2603.29618) (2026) extends it with aspect-ratio
control. It is still a sequence of heuristics whose result you accept rather than specify.

### 2.2 Tools where the geometry is exact because you write it yourself

| System | Model |
| --- | --- |
| [Pikchr](https://pikchr.org/home/doc/trunk/doc/userman.md) / PIC | Every shape has default dimensions and is placed relative to a previous shape's compass anchor. Uniform size is idiomatic: size the first shape, then reset the default. No graph layout at all. |
| [TikZ](https://tikz.dev/gd) | `matrix`, `chains`, `positioning`, `minimum width` give exact control; the Lua [`graphdrawing`](https://tikz.dev/gd-layered) library adds automatic layered layout, which then behaves like the engines above. |
| [Bluefish](https://vis.csail.mit.edu/pubs/bluefish/) (UIST 2024) | Diagrams built from composable *relations*: `Align`, `Distribute`, `Stack`, `Background`, `Arrow`, `Line`. Solved by one-pass local propagation, not a solver. Conflicts are reported as errors through dimension ownership. Cannot express circular constraints. |
| [SetCoLa](https://jhoffswell.github.io/website/resources/papers/2018-SetCoLa-EuroVis.pdf) (EuroVis 2018) | A DSL for constraints over *sets* of nodes chosen by data properties, compiled to WebCoLa. Constraint types: alignment, position, order, circle, cluster, hull, padding, plus positional `guides`. |
| [Penrose](https://penrose.cs.cmu.edu/) | Substance/Style/Domain languages; Style declares objectives and constraints, and a numerical optimizer finds the diagram. You are programming a layout, not describing a flow. |
| [Adaptagrams](https://www.adaptagrams.org/) (libcola, libavoid) | The reference C++ implementation of constrained graph layout with separation and alignment constraints, plus orthogonal connector routing. The engine behind Dunnart. This is the library layer, not a language. |

These do produce exact alignment. The cost is that alignment is *your* work every time,
per diagram, and it does not survive an edit: add a node and your hand-written relations
are wrong again.

### 2.3 Tools that already discretize, and therefore already look tidy

Two old, small, little-known systems get the visual result right by construction:

- **[blockdiag](http://blockdiag.com/en/)** places every node in a grid cell and gives every
  node the same size by default (`node_width = 128`, `node_height = 40`). Boxes are uniform,
  edges are orthogonal, gaps are equal. Its weakness is the graph half: placement is a simple
  sweep with almost no control over it.
- **[Graph::Easy](https://metacpan.org/pod/Graph::Easy)** has a Manhattan-grid layouter and
  renders to ASCII, box-drawing characters, HTML tables, or SVG. Same story: tidy because it
  is discrete, weak at deciding arrangement.

**Every system that reliably produces even spacing does it by discretizing the output space,
and every system that fails at it uses continuous coordinates.** Section 4 turns this into the
coordinate model, and section 5 into the language.

### 2.4 Theory worth knowing before promising anything

- Minimizing bends in a planar orthogonal drawing is solvable by network flow for a *fixed*
  embedding and NP-hard over all embeddings; the exact method is an
  [ILP](https://link.springer.com/chapter/10.1007/3-540-45655-4_52).
- Taking an existing drawing and snapping it to a grid optimally is
  [NP-hard for several objectives](https://arxiv.org/abs/1608.08844), also attacked by ILP.
- Crossing minimization between two layers is NP-hard; the standard barycenter and median
  heuristics decide ties arbitrarily, which is where version-to-version layout churn comes from.
- Empirically, edge crossings dominate readability, while bends, symmetry, and
  [fixing nodes to an orthogonal grid](https://www.dcs.gla.ac.uk/~johnson/talks/16.10.97.helen.html)
  had no statistically significant effect on comprehension. Yet when the same group watched
  people [lay out graphs by hand](https://research.monash.edu/en/publications/graph-drawing-aestheticscreated-by-users-not-algorithms/),
  grid alignment was one of the things those people worked at. Section 6.2 turns that pair of
  results into a design decision.

The consequence for this design: do not try to optimize your way to a tidy picture. Choose
an output space in which untidy pictures cannot be expressed, and the compiler never has to
solve the problems above.

## 3. The fault in the mainstream tools

Three causes, all in the output model rather than the algorithm.

1. **Box size is derived from label text.** Longer label, wider box. Sizes therefore vary
   across the diagram with no relation to meaning.
2. **Spacing options are minimums, not values.** `nodesep`, `ranksep` and their equivalents
   say "at least this far apart". A layout that satisfies every minimum can still have a
   different gap between each pair of boxes, and normally does.
3. **Coordinates are continuous.** Node placement minimizes a quadratic or weighted objective
   over the reals. Two boxes end up 3 units apart and the next pair 3.4 units apart, because
   nothing in the model prefers the round number. Alignment is a term in a sum, so it loses
   whenever another term is heavier.

An eye reads unequal gaps as meaning. Three gaps of 3, 3.4 and 3 units look like a grouping
that isn't there.

## 4. The design: make untidiness unrepresentable

The diagram is typeset on a **modular grid**, the way a page is. Position and size are integer
counts of grid tracks. The compiler has no way to emit a 3.4-unit gap because no such gap exists
in the coordinate model.

### 4.1 The grid

Five numbers define the whole diagram's proportions, declared once and never per node:

- `u` — the base unit (default `4pt`). Every coordinate in the output is an integer
  multiple of `u`.
- `w`, `h` — the base cell width and height, in units (default `24u × 8u`).
- `g`, `v` — the horizontal gutter and vertical gutter, in units (default `6u` and `8u`);
  written `gutter` and `rhythm` in the `grid` block.

The unit and the face size are set together, because the cell is where the label goes. A cell of
`24u × 8u` at `u = 4pt` is `96 × 32pt`, which holds two lines of the default `9pt` face with air
around them and about twenty characters to a line. Raising `u` alone widens every box without
making the type any larger, and the label is then lost in the middle of it; a theme that wants
bigger boxes raises `size` too, which scales the face with them.

The gutters are set against the cell rather than against the unit. `g = 6u` is a quarter of the
cell's width and `v = 8u` is its whole height, which is the air an arrow between two ranks needs
to read as a line with two ends rather than as a join; narrower than that and two boxes with one
arrow between them look pushed together. Both divide the cell, which is what lets the terminal
backend put a whole number of characters in a cell, a gutter and a rank alike.

From these: the **column pitch** is `p = w + g` and the **row pitch** is `q = h + v`.
The diagram has one set of column tracks of pitch `p` and one set of row tracks of pitch `q`,
spanning the entire drawing.

A node's footprint is a whole number of tracks. A node spanning `k` columns is
`k·p − g` wide; spanning `m` rows it is `m·q − v` tall. That is the CSS-grid and
typographic-column rule, and it produces the property asked for:

> a wide box and a narrow box in different rows still have their left and right edges on
> column grid lines, so those edges line up vertically down the whole page.

It holds for every node without the author writing an alignment constraint between two named
nodes. That is the mechanism the existing tools lack.

### 4.2 Size classes, and text fitted to the box

Box size is chosen first and text is fitted into it, which is the inverse of the mainstream
tools in section 2.1.

Nodes are grouped into **kinds**. A kind declares the shape and the column spans it may
use, in ascending order — normally `[1]`, sometimes `[1, 2]`. For each node the compiler
measures the label with real font metrics, line-breaks it by UAX #14, and picks the smallest
allowed span that fits the shape's *inscribed* text rectangle. It then promotes every node
of that kind to the largest span any of them needed. The span a kind settles on is its
**size class**, so a diagram has one size class per kind.

Consequences:

- Within a kind, every box is identical, always.
- Shape and footprint are separate. A `box` and a `choice` that both settle on one track have
  the same footprint, so the default across a whole diagram is one cell size for everything,
  whatever mix of shapes it holds.
- When a single size cannot hold the text, the diagram gets a second size that is an exact
  multiple of the first, and its edges still land on grid lines.
- The inscribed rectangle matters: a diamond or a triangle drawn in a cell holds less text
  than a box in that cell, so those kinds promote to two tracks sooner. Where in the cell that
  rectangle sits is part of it. A diamond holds its about the center and a triangle holds its in
  the lower half, so the label block is dropped onto whichever half its shape offers rather than
  centered for all six.

### 4.3 Ports and channels

**An edge leaves by the side facing where it is going.** A successor standing under the node —
one whose tracks overlap its own — keeps the trailing side, so a path straight down stays
straight and an aligned path reads as one line. A successor standing off to the side leaves by that
side, because dropping into the row gutter and doubling back under the node is both a bend more
and a line the eye has to follow to understand. The arriving end is the leading side, so "into
the top" still means "the next rank". An edge that does not advance the flow reads the other way
round — out of a cross side and around, never up the gutter the path forward runs in — and an
author who wants a particular side says so on the edge (section 5.3).

An arrowhead is a triangle at the port, drawn back along the run it arrives on. Where a theme has
eased that run into a curve the head still points the way the route arrives, because a curve
leaves each run along that run — but a run shorter than the head itself has turned away before the
head's base, and the two part. A gutter is counted in units and a head is a length, so a theme
that sets one very small beside the other can draw a head longer than the run it stands on.

A port also lies on the shape's **drawn outline**, and that outline is one description read by
everything: the port is put on it, every backend draws it, and the geometry `quadc` hands a
drawing tool carries it. Two descriptions of one parallelogram, differing by a rounding, is
what puts a port beside a shape rather than on it.

The outline also decides how many ports one side can carry. A box meets its cell side along the
whole length, so that side takes a lattice. A diamond touches
its cell at four points, so each of its sides carries the one port at its center and anything
further spreads to the sides facing it — which is how a decision is drawn by hand, one way down
and the other out of the side. An edge sent out of a cross side either way is no longer
straight-through, which is the qualification I5 carries.

Each cell side carries a lattice of **port slots** at integer-unit offsets from the side's
center. For `n` edge endpoints on a side of width `w`, the slot spacing is `⌊w/(n+1)⌋` units
and the slots are centered on the side, which keeps every port on the grid and every gap
between adjacent ports identical. A straight-through edge takes the center slot; the rest fill
outward, each on the side it arrives from, so the edges sharing one side of a box are evenly
spaced and symmetric about it however many of them there are.

The spacing never falls to nothing. A short side carrying an even `n` rounded it away and handed
every port the side's center, and the routes leaving one point were then drawn along one line
whatever the router did with them, and no later stage could undo it. So the spacing floors
at the tightest each parity allows — one unit, or two where an even `n` needs its slots to
straddle the center — and a side seats as many slots as it reaches for.

That lattice is only as well defined as `n`, so the language fixes what counts as an endpoint
before any geometry exists:

- **Parallel edges are edges.** Two edges between the same pair of nodes take two slots and
  two label bands. The compiler never merges them into one arrow, and never splits one arrow
  into two. Neither of them claims the center slot: one of a pair dead center and the other
  beside it reads as a mistake, so the pair is spread evenly about the center like any other fan.
- **A covering node's long sides carry track-spaced slots.** Where `covers` set a node's
  extent, the slots on its leading and trailing sides sit at the centers of the tracks it
  covers, not on the ⌊w/(n+1)⌋ lattice. Tracks are evenly pitched, so those slots are
  equidistant too, and an edge from a covering node to something on a track it covers is
  straight rather than jogged.
- **A self-loop is one edge with both endpoints on one node**, on two sides facing different
  ways. It takes one slot on each of those sides and is counted once on each, exactly like any
  other edge arriving there. It leaves the node's outward side — east under `flow down`, mirrored
  by `side` and named outright by a side written on the edge — and re-enters the leading side,
  north under `flow down`.

  A second loop on one node takes the next corner, and the four after that go round again a
  gutter further out. Two loops drawn on one corner leave from the same place, turn in the same
  gutter and come back to the same place, so the second is the first drawn again; a side written
  on the edge, or a `side` statement, still says which corner outright.

  Between its two sides the route turns through three right angles. A theme may take those three
  turns in one sweep instead, as three quarters of a circle, by writing `loops = "round"`. The
  circle sits on the corner the two sides meet at, so it reaches its radius past each of them.
  Half a cell is the size it wants to be, and it gives that up a unit at a time until it stands
  clear of every other box on the page: a node with room beside it gets the loop the drawing
  wants, and one hemmed in gets a smaller one rather than a circle touching its neighbor. Where
  even the smallest would touch, there is no round loop and it is drawn square.

Every gutter is a routing corridor holding a fixed number of **channels** at fixed offsets:
vertical channels in column gutters, horizontal channels in row gutters. Orthogonal edges run
in channels and turn only at channel intersections. A self-loop is routed like any other edge
and claims a channel in every gutter it runs along, including the one it doubles back through.

A theme may ease a route's turns into curves rather than draw them as corners. `corners` names
the share of a corner a route keeps: 100 is the right angle, and 0 leaves no straight part of a
route at all. The curve easing one corner is a quadratic on three whole-unit points — one back
along each of the two runs the corner joins, and the corner itself as the control point — so it
leaves each run along that run and the drawn line has no kink where the two meet. Every run is
halved at a grid point neither of its corners may reach past, so the two shares of a run add up to
its length and at 0 the curves meet on it exactly. A run ending on a node has one corner only, and
gives its whole length to it. A curve is drawn only where the route turns and has room on both
sides to turn in, so an edge I5 draws straight is straight under every share. Section 7 records
why the curve is a quadratic rather than a circle.

An edge label is set beside a run of its own edge rather than across it, in the gutter the run
passes through, so it keeps clear of every box, every other label and every other route — the
last of which a reader needs even though the first two are what the band is for: a label lying
across a line it does not belong to reads as that line's.

Which run of its own edge decides that as much as where beside it. A route offers several, and
the one to take is the one it has to itself: a run with another route alongside gives the reader
two lines to hang the word on, and keeping clear of both is not enough to say which it names.
Back edges are where this bites — several of them share one corridor, that corridor is the
longest run each of them has, and their stubs stand alone. So the emptiest run is tried first and
the longest only among equals, which puts the word where the line is still on its own. A label a unit clear of two runs can
still land on the curve easing the corner between them, so the room each curve takes is out of
bounds as well. Where a diagram is crowded enough that nothing is clear, the label goes beside its
own run anyway: this is the one place the compiler draws something it would rather not, because a
label a reader cannot tie to a line is worse than one that overlaps, and refusing the diagram
outright would refuse one that reads perfectly well everywhere else.

Boxes are drawn over routes, so the part of a run that passes under a shape is not there to the
reader, and a label beside that part reads as an annotation on the shape. A run is therefore
clipped to what is left visible of it, and the run with most of that is the one the label is
placed beside; the others follow, and on each one both sides and a few steps along it.

A self-loop the theme draws round has no run to sit beside, so its label reads the square its arc
is inscribed in and sits outside the circle.

### 4.4 Lanes and the title band

A **lane** is a named band of tracks running the length of the diagram across the flow: column
tracks under `flow down`, row tracks under `flow right`. A lane has no direction of its own —
ranks run the length of the diagram and every lane shares them, so one band cannot layer against
the rest. A band that has to read the other way holds a `group` carrying its own `flow`: the
group is placed as one unit on the diagram's ranks, and inside it the members run the way it
says. That is how one lane reads down while the next reads up. Lanes partition the cross axis in the
order they are declared, and each node or group belongs to at most one lane. This is the swimlane of a
process diagram, and it carries something the graph does not: which actor owns a step.

Each lane is as wide as its own members need, in whole tracks. This document said the opposite
for a while — every lane the widest count any one of them needed, on the grounds that the
compiler sizes lanes the way it sizes kinds — and building it showed the analogy was the weak
link. A size class exists so that two boxes *of one kind* are comparable, which is I2; two lanes
are two actors rather than two boxes of one kind, and there is no comparison to protect. The rule's cost was plain on the page: one lane holding a group of three forced three empty tracks on
every lane beside it, and half the diagram was band with nothing in it. Unequal bands are not a
local exception either — every lane is sized by the same rule, which is what section 4.5 asks
for; what it forbids is a nudge with no rule behind it.

The gap between the last box of one lane and the first box of the next is exactly `g`, like
every other horizontal gap, and I3 is untouched. The band drawn behind a lane is inset half a
gutter from its boxes — rounded down, and the same on both sides, so a band never stands closer
to what it holds on one side than the other. An even gutter halves exactly and the two bands
meet on one line; an odd one leaves a unit of bare page between them, and the *tracks* still
partition the cross axis because only the ink leaves a gap. Splitting an odd gutter unevenly
instead would close that line, and the price is a band that looks off-center around its own
contents, which is visible at a glance.

The rule round a group is drawn at that same inset, so a group filling its lane is exactly as
wide as the band. A band runs the length of the diagram rather than the length of its own
members, because a group's rule reaches past the last rank its members sit on and a band stopping
at the rank grid would end short of it. A theme may draw a rule on a boundary; nothing moves if
it does. Lane titles occupy a reserved band at the head of the diagram, the same device as the
edge label band: above the first rank under `flow down`, beside it under `flow right`, and each
title stands across from the band it names rather than over it.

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

### 4.5 The invariants

These are the compiler's contract. They hold for every diagram it emits, or it emits nothing.

- **I1 Grid.** Every coordinate in the output is an integer multiple of `u`.
- **I2 Uniform size.** All nodes of one kind have identical footprints, except a node whose
  extent across the flow is set by `covers`. Every footprint is a whole number of tracks on both
  axes, so all node edges lie on grid lines.
- **I3 Constant gutters.** Every horizontal gap between adjacent cells is exactly `g`; every
  vertical gap between adjacent rows is exactly `v`. These are values, not minimums, and they
  do not change at a lane or a group boundary.
- **I4 Rhythm.** Ranks sit at exact multiples of their axis pitch from the first rank — `q`
  where the flow runs down or up, `p` where it runs left or right — and consecutive ranks are
  equidistant. Measured from the first rank rather than from the page's corner, because the page
  carries a margin: a channel outside the last track is as much part of the drawing as a box, so
  the diagram is the track grid with room around it for the ones its routes used. That margin is
  one number for the whole diagram, never extra room on the side that needed it.
- **I5 Straightness.** An edge that is alone between two nodes on the same column track, whose
  ports face each other along the flow, is a single straight segment. A region stands on no track,
  so an edge ending on one is outside that clause and orthogonal like any other. All other edges are
  orthogonal, with bends only at channel intersections. A theme that eases a bend into a curve
  (section 4.3) does not move it: all three of the curve's points are whole units on the route's
  own runs. Diagonals exist only on edges the author writes `a ~> b`, and on the corners of a
  self-loop a theme draws round: that loop is three quarters of one circle rather than a run of
  segments, and what holds it to the grid is that every one of its corners is a quarter point of
  that circle. Two edges between one pair cannot
  both be a single segment, so neither is held
  to it: they take a slot each about the side's center, which is what section 4.3 means by
  parallel edges being edges.
- **I6 Ports.** Ports on one side of a node, or of the rule drawn round a group, sit on one
  evenly spaced, centered lattice at integer-unit offsets. Gaps between adjacent ports on a side are equal, and a fan with no
  straight-through edge is symmetric about the side's center, except on the long sides of a
  `covers` node, where slots sit on track centers and are equidistant for that reason. Parallel
  edges take one slot each; a self-loop takes one slot on each of the two sides it touches.
  A self-loop the theme draws round still takes its slot on each of its two sides, so turning the
  style on moves the loop and nothing else, but it stands at neither: its radius comes from the
  grid and the room beside the node, so both its ends are where that circle meets the two sides.
  Each one is held to standing on the side it names.
- **I7 Determinism.** Layout is a pure function of the source text and the grid it is compiled
  against, the theme's or the `grid` block's override, including the face that grid pins. Same input, same bytes out. No
  randomness, no iteration count, no version drift. `quadc` writes the resolved font's identity
  and checksum into every output that paints with it, so a byte difference can always be
  attributed to one or the other.
- **I8 All or nothing.** If the invariants cannot all hold, `quadc` fails with a diagnostic
  naming the conflict and the two statements that caused it. It never emits an untidy diagram.
- **I9 Lanes.** The bands run end to end across the tracks in declaration order, each a whole
  number of them, together covering the diagram; lane boundaries lie on gutter center lines; no
  footprint crosses one; and every band holds its own members. A lane naming a group holds that
  group's nodes.
- **I10 Ink is not geometry.** A `role` changes how its members are drawn and nothing else.
  Delete every `role` statement from a source and the diagram loses its coloring with every
  coordinate identical. This binds roles, not themes: a theme carries the grid as well as the
  role map, and changing the grid is meant to change the geometry — that is what a grid is.
- **I11 Groups.** A group's region holds its members and nothing else. Nothing outside the group
  overlaps the region drawn round it, on any rank the group reaches across.
- **I12 The title band.** The band at the head of the page holds the diagram's name and nothing
  else: the name's own line lies inside it, and no node, route, region, lane band or label reaches
  into it. A diagram that does not name itself has no band, so the page carries no room it does
  not use.

I8 separates this from everything in section 2. In every existing tool
the failure mode is an ugly picture. Here the failure mode is a compile error: `quadc` refuses
to emit a result that violates its own contract. The conflicts it names all have one shape,
two statements that cannot both hold: a node claimed by two
lanes, a group whose members are spread across two lanes, a group written inside itself, a
`covers` naming nodes its subject cannot reach, a node a `sameline` pulls out of the lane it
belongs to, a loop whose two named sides face the same way, an edge naming a group that holds no
node, a group named where a statement takes nodes.

**The compiler's only freedom is global.** It may widen every row gutter to fit more channels,
or promote a whole kind to two tracks. It may never adjust one node, one gap, or one lane,
because that is exactly the local exception that makes a diagram look hand-fixed.

## 5. The language

Two sections per file: the graph, then the intent. The graph is what the diagram *means*; the
intent is how it should *read*. Keeping them apart means a change to how the diagram reads
never touches the graph.

### 5.1 Worked example

```quad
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

The graph section is node declarations and edges, one per line, with an optional `: label` on
an edge. The intent section is four statements; `flow` is a fifth and sits in the `diagram`
block, because it applies to the diagram rather than to named nodes. The block is optional after
a title — `diagram "Order pipeline"` is a whole statement — because braces holding nothing say
nothing, and `fmt` writes it that way. Nothing in the file names a coordinate, a width, a gap, or
a color.

### 5.2 A second example: lanes, a group, and a group's own direction

```quad
diagram "Checkout" {
  flow down
}

box place     "Place order"
box validate  "Validate order"
box authorize "Authorize card"
box ship      "Ship"
end confirm   "Confirm to buyer"

box log       "Log failure"
box notify    "Notify buyer"
box hold      "Hold order"

place -> validate -> authorize
authorize -> ship : approved
authorize -> recovery : declined
ship -> confirm
log -> notify -> hold

group recovery "Recovery" { flow right; log notify hold }

lane customer "Customer" { place confirm }
lane system   "System"   { validate ship recovery }
lane bank     "Bank"     { authorize }

role error { recovery, authorize -> recovery }
```

Three lines in that file are worth naming. `authorize -> recovery` is an edge to a group, and
it says what it means: the whole recovery block is what happens when authorization is declined,
and no single node inside it owns that statement. `flow right` inside the group turns the
recovery block on its side without turning the diagram, so an aside reads as an aside. And the
lane each node belongs to is written once, beside the other lanes, rather than smeared across
the node declarations.

The recovery group is three tracks wide, so by section 4.4 the lane holding it is three tracks
wide and the lanes beside it are one each. The bands are unequal and the diagram is as narrow as
its contents; every band is sized by the same rule, which is what keeps that from being a nudge.

### 5.3 Statements of the graph

**Shapes.** Built-in kinds are `box`, `choice` (diamond), `end` (stadium), `io`
(parallelogram), `mark` (triangle), and `note` (rectangle with a folded corner). A kind
declaration overrides or adds one:

```quad
kind stage box    spans [1, 2]      # may promote to two tracks
kind gate  choice spans [1]         # never promotes; a long label is an error
```

**Nodes.** `<kind> <name> "<label>"`. The name is the identifier used in edges; the label is
what is drawn. A bare name with no declaration is a `box` labeled with its own name, and a
name that appears only as an edge endpoint is the same shorthand: `a -> b` on its own declares
both. Explicit declarations are read first, so an edge may name a node or a group declared
further down the file without introducing a second one.

**Labels.** A label is one or more quoted strings, and each string is one line:

```quad
box charge "Charge card" "via Stripe"
```

The author's breaks are kept. The compiler breaks a line further, by UAX #14, only where one
still does not fit. Inside a string, `\"` is a quote and `\\` a backslash. Breaks are not
cosmetic: section 4.2 fits the text into the box and promotes the whole kind to the widest span
any member needed, so where a label breaks helps decide how wide every box of that kind is.

**Edges.** `a -> b`, `a -> b : label`, `a <-> b`, `a --> b` (dashed), `a -> b -> c` chained.
`a -> a` is a self-loop, placed by the rule in section 4.3. Two edges between the same pair are
two edges. Either endpoint may be the name of a group. The group is placed as one unit, so what
points at it reserves the room the whole region needs and stands at the center of it, exactly as
it would over one box, and every member ranks after it. The line ends on the rule drawn round the
region rather than on a member: an arrow naming a group is about the group, and one that reached
past the rule for the box declared first would say something the author did not. A group holding
no node is a conflict rather than a line drawn to some node the author never named, and an edge
whose two ends name one group is another, because a loop leaves one side of a node and comes back
by another and a region is not a node.
`a ~> b` releases the edge from I5: the
compiler may bend or slant it freely. Every other edge is orthogonal and, where the two nodes
share a column track, straight.

**Sides.** Either end of an edge may name the side it uses: `ok.right -> try.right`. The four
words are `left` and `right`, the two sides across the flow, and `in` and `out`, the side ranks
arrive from and the side successors leave by. An end that names none is the router's, which is
the default and costs no syntax. A side names a side, never a position, which is why rule 1 of
section 5.5 lets it in where an `at` or an `x` stays out; it is the same thing `side x left`
already says about a self-loop, said about one edge instead of every edge on a node. A loop
whose two named sides face the same way is a conflict rather than a shape: it has to leave by
one side and come back by another.

**Named edges.** An edge another statement has to name is declared like a node:

```quad
edge timeout job -> failed "Timed out"
```

which is what lets `role` pick out one of several edges between the same two nodes.

**Grid.** The grid is house typography rather than a property of one diagram — the same unit,
cell, gutter and face should hold across every diagram in a project, the way a house grid holds
across every page of a book. So it lives in the theme handed to `quadc`, beside the role map, and
a file that says nothing about it inherits it. The in-file block is an override, for the one
diagram that needs its own proportions:

```quad
grid { unit 4pt; cell 24 x 8; gutter 6; rhythm 8; face "DejaVu Sans" 9pt }
```

Optional, once, at the top of the file and before the `diagram` block. This is the only place in
a source file where a length may appear. `face` pins the font: size classes are measured with it
and the whole geometry follows from them, so I7 is a promise about a source *and* a grid.

Section 8.3 makes the compiler carry its face rather than resolve one on the machine, and that
settles what `face` may name: the face this build carries. Naming another is a conflict, not a
request — measuring `Inter` with the face at hand would draw a diagram nobody asked for, and
looking `Inter` up on the machine is the drift I7 refuses. A build carrying more than one face
would widen the list; nothing here promises one face forever, only that the list is the build's
and not the machine's.

### 5.4 The intent vocabulary

Every statement below names a **relation between named things**. None of them
names a position, a size, or a color.

There was a third alignment statement, `spine`, for `sameline` over a path. It placed its members
through the same code as `sameline`, `side` measured against either, and I5 drew a path straight
because its nodes shared a track rather than because a spine said so — so the only thing it added
was refusing two of them to share a node. A keyword whose whole contribution is a refusal is a
keyword to delete, and it is gone.

`between` is the one statement whose names come before the colon and whose subject comes after.
It is a preposition, so `between ingest: pa pb` read as English says `ingest` is one of the two
things being sat between, which is the opposite of what it means. `covers` and `order` are verbs
and read correctly with their subject in front. This also puts `between a b: x` in the same shape
as `apart a b: n lines`: the pair first, what is being asked for after the colon.

Two of these say outright what they do to the boxes they name: `samestep a b` puts them in the
same step, `sameline a b` on the same line. Both are flow-relative, so `samestep` draws a row of
the page under `flow down` and a column under `flow right`, and the statement reads the same
either way. This took two attempts to get right. The first spellings, `row` and `column`, were
page words for a flow concept and gave the wrong picture under two of the four flows. The second,
`across` and `along`, named the axis each one constrains — correct, and unreadable to anyone who
did not already hold the axes in their head.

| Statement | Meaning |
| --- | --- |
| `diagram "Title"` | Names the drawing. The name is set larger than a box's words, in a band of its own at the head of the page. At most one, and optional; a `{ … }` block after it carries the flow, and a file that leaves the statement out — or names the drawing nothing — gets no band. |
| `flow down` \| `right` \| `up` \| `left` | Direction of rank progression. In the `diagram` block it sets the diagram; in a `group` block it sets that group and nothing outside it. Default `down`. |
| `samestep a b c` | These nodes share one rank, whatever the layering would have said. |
| `sameline a b c` | These nodes share one track. It claims nothing about edges: nodes that never meet can still be told to line up. Where they do form a path, I5 draws the edges between them straight, because they share a track. |
| `order p: a b c` | Left-to-right order of `p`'s successors. Overrides source order locally. |
| `side x left` \| `right` | Which side of the first `sameline` `x` and its subtree fall on, and the side a self-loop on `x` leaves from. |
| `group g "Label" { a b }` | A region drawn around these; placed and aligned as one unit, members contiguous, which I11 holds it to. Groups nest, and a member of a nested group belongs to the innermost that names it. `g` may be an edge endpoint, and an arrow naming it ends on the rule drawn round the region rather than on a member. The rule stands two units off its members, which is air enough to read it as the region's own and little enough that the gap it sits in still holds an arrow between two regions; the terminal backend takes its character cell from that same clearance, so a rule is one cell clear of what it holds. A group carrying its own `flow` lays its members out along that flow and the diagram's layering places the group rather than the members; where the two flows run on different axes the members share one rank and read across the tracks instead. The innermost declaration governs. |
| `lane l "Label" { a b }` | A band of tracks across the flow holding these members, which may be nodes or groups. Lanes partition the cross axis in declaration order, each as wide as its own members need (section 4.4). A lane carries no direction of its own; a lane that reads the other way holds a `group` that declares one. |
| `covers x: a b c` | `x`'s footprint spans every track, across the flow, from the first to the last that the named nodes occupy. Under `flow right` that makes a box as tall as the three it serves; under `flow down` it makes it as wide as them. Either way, without writing "three". |
| `between a b: x` | `x` takes the track holding the center of the named nodes' combined extent. This is the explicit form of the default in section 8.1 step 5, and unlike the default it does not break a tie: if the center falls in a gutter, `quadc` fails naming the statement and the two outermost members. |
| `apart a b: n lines` | `a` and `b` sit exactly `n` lines apart across the flow. Either may be a node or a group. This is how far apart two paths, two branches or two groups are, and it is the only intent statement that carries a number. The unit is the word the manual uses: a line is what `sameline` puts boxes on. |
| `role r { a, b -> c }` | These nodes and edges play role `r`. A theme outside the source settles what a role looks like. |

### 5.5 The three rules that keep this a language

The vocabulary grew while the design was being written, and every addition had to pass these. They are what stops the list decaying into a drawing program, and a
proposal that fails one does not go in.

1. **A hint names things, or counts tracks — never lengths, never positions.** There is no
   `at`, no `x`, no `width`, no `nudge`. Every existing tool has a numeric escape hatch — `pos`
   in Graphviz, `at (2,3)` in TikZ, `style width` in Mermaid — and that hatch is how diagrams
   become hand-tuned drawings that break on the next edit. `covers x: a b c` is the rule doing
   real work: the same picture spelled `x rows [3]` names a number where a relation would do,
   is wrong the moment a fourth node is added, and is not in the language.

   The line falls at lengths and coordinates rather than at numbers, because a length is what
   leaves the grid. It is also why `side x left` and the side an edge may name in section 5.3 are
   in: a side is one of four named parts of a node, not a place on the page, and every invariant
   survives it. A track count is quantised and relative: it cannot express a 3.4-unit gap,
   it cannot put a box off a grid line, and every invariant survives it. `apart a b: 3 lines`
   is the one statement that carries a number. It ages the way any hand-written count does, and
   when it ages it fails as an I8 conflict rather than as a slightly wrong picture, which is the
   difference between it and `pos`.
2. **The default hint costs no syntax.** Source order is layout order. Section 6 explains why.
3. **The file is one diagram; the theme is the house.** `role` says what a node *is*, never how
   it looks, and the map from role to ink lives in the theme, so a role lands on every member at
   once and a diagram cannot be colored one box at a time. The grid is in the theme for the same
   reason: it is the typography of a whole project rather than of one picture. The file keeps
   what is true of this diagram and nothing else — its graph, its intent, its title and its
   flow.

   That also settles where a new thing goes. A **block** holds what is true of the whole document:
   `grid` its typography, `diagram` its title and flow, `group` the same two for a region. A
   **statement** holds what is true of named things. `apart a b: 3 lines` names two nodes, so it
   is a statement, and it stays one despite carrying a number — filing it under a block because of
   the number would sort the language by data type rather than by meaning, and split what is said
   about two nodes across two places.

### 5.6 The theme

The theme is the house: the typography and the ink every diagram in a project is drawn with,
handed to `quadc` as `--theme <file.toml>` and inherited by a file that says nothing about it.
Three kinds of table.

```toml
[grid]                          # the typography of section 4.1
unit = "4pt"; cell = [24, 8]; gutter = 6; rhythm = 8
face = "DejaVu Sans"; size = "9pt"; leading = "11.25pt"; label = "7.2pt"; title = "13.5pt"

[style]                         # how the drawing is made, other than by a role
lane = "#f4f5f7"; page = "#ffffff"; group = "#71757c"; rule = "0.7pt"; dash = "3pt"
loops = "square"                # or "round": a self-loop as three quarters of a circle
corners = 100                   # down to 0, where a route turns in a curve with no straight part

[role.default]                  # the ink everything falls back to
stroke = "#1c1e22"; fill = "#ffffff"; text = "#1c1e22"
width = "1pt"; dash = "4pt"; head = "6pt"; dashed = false   # dashes routes and outlines alike

[role.error]                    # and one role of its own
stroke = "#b82e24"; fill = "#fbf1f0"; text = "#b82e24"; width = "1.4pt"
```

Colors are `#rrggbb` and lengths are written the way a source writes one, `8pt` or `1.4pt`. A
value the file does not name keeps the house one, so a theme can be three lines; a value it names
wrongly is refused by name rather than guessed at, because a theme is edited by a person. Naming
a type size scales the leading, the size an edge label is set at and the size the diagram's name
is set at, unless the file names those too. The title's leading follows in the same ratio the
body's holds to the face, so a theme that opens its lines up grows the title's band with them.
Every length is greater than nothing and at most 144pt, and one outside that is refused by the key
that names it: a grid unit of nothing is a division by zero, and a type size of a thousand points
overflows the products the compiler measures text with.

An example in the book that names a theme carries it in a `# theme:` comment beside its title and
its note, and the book hands that file to `quadc`. A comment rather than a statement, because a
theme is the house's rather than one diagram's: the two pages at the end of part 9 are the same
source drawn twice.

The theme holds nothing that would move a box: the file decides the grid, and the
grid is geometry, but nothing here can shift one node without shifting every diagram in the
project the same way. That is I10 from the other side — a role carries ink and no position, and
the theme is where the ink lives.

### 5.7 Tooling

- `quadc fmt` — canonical source formatting: one edge per line, arrows aligned in a column,
  intent section sorted. The graph keeps the order it was written in, because section 6.3 makes
  that order the layout hint; only the intent section moves, and only between keywords, so two
  statements of one kind keep their order. Comments are kept where the author put them.
- `quadc suggest` — the source reordering that would cross fewer edges, printed as a diff. It
  searches the one thing the language lets an author say about order, an `order` statement over a
  parent's successors, and it compiles every candidate rather than predicting it. Section 6.3
  has the machine propose and the file decide, so it writes nothing.
- `quadc lint` — the counts worth reducing: edge crossings, pairs of runs drawn on one line,
  total bends, aligned edges that are not straight, size classes in use, ranks whose fill differs
  from the rank before, unreachable nodes, edges reaching past the next rank, and roles with one
  member, which usually means the author wanted one thing drawn differently rather than a
  category named. Two runs on one line are drawn as one, so the reader cannot see the second edge
  at all: that count is the one to drive to zero first.
- `quadc why <node>` — prints the derivation of that node's placement: its rank and the
  statement or edge that put it there, its track and why, its lane, and any role it carries.

Every one of them takes `--theme <file.toml>`, because the grid is geometry: the counts `lint`
reports and the tracks `why` names are the ones the theme's grid produces.

## 6. Can this be fully automatic, or does it need hints?

The layout problem splits into the combinatorial arrangement and the geometry, and the two
halves have opposite answers.

- *Arrangement*: which row each node is in, the left-to-right order within a row, which side
  of a branch each subtree takes.
- *Geometry*: the actual sizes and coordinates, given the arrangement.

### 6.1 Geometry is fully automatic, and must never be a hint

Once the arrangement is fixed, there is exactly one tidy geometry, and computing it needs no
solver and no heuristic: sizes come from size classes, positions come from track assignment,
gaps are constants. It is arithmetic.

The evidence that this is the right cut is in section 2.3. Every system that reliably produces
even spacing gets it by discretizing. Every system that fails gets its coordinates from
continuous optimization. Discretizing also avoids the hard theory in section 2.4: snapping an
existing drawing to a grid is NP-hard, so do not draw first and snap after — never leave the
grid.

So alignment, uniform size, equal gaps and even arrow spacing are **guarantees**: the language
has no option, hint, or setting for any of them. If a user of this language ever has to ask for
alignment, the language has failed.

### 6.2 Arrangement cannot be fully automatic, and should not be

Four independent reasons:

1. **It is intractable in the general case.** Crossing minimization is NP-hard. Practical
   engines use barycenter or median heuristics whose tie-breaks are arbitrary.
2. **It is underdetermined.** Many arrangements have identical crossing counts and different
   meanings. Which branch is the happy path, which two nodes are peers, whether failure goes
   left or right: the graph does not carry that, and no computation extracts information the
   input does not contain.
3. **The published metric is not this goal.** The two empirical results in section 2.4 both
   hold: grid alignment does not make a reader answer questions about a graph faster, and
   people laying graphs out by hand work at it anyway. An optimizer tuned on comprehension
   scores is aiming at the first and will not deliver the second. HOLA exists because of that
   gap, and it still does not match a person on every graph.
4. **Re-optimizing destroys stability.** An engine that re-derives the arrangement reshuffles
   the whole picture when you add one node. That forces the author to re-read the whole
   diagram, which costs more than a diagram that is merely imperfect.

### 6.3 Source order is the hint, and it costs nothing to write

The arrangement defaults to **the order the author already typed**. Declaration order fixes
row order; the order of a node's outgoing edges fixes its successors' left-to-right order.
Move a line, move a box. This is the *model order* idea from the Kiel work on
[controllable Sugiyama layouts](https://arxiv.org/pdf/2406.11393), where source order
propagates through layering, crossing reduction, and node placement to make layouts
predictable and stable, at the cost of sometimes accepting more crossings than an
unconstrained optimizer would.

Accepting that cost is the right trade here, and it buys three things at once:

- **Control with no syntax.** The author steers the arrangement without learning a hint.
- **Stability.** A one-line edit moves one thing.
- **Determinism (I7).** No tie-breaks to be arbitrary about.

Crossing reduction still runs, but only as an *advisor*. Crossings are the one aesthetic with
strong empirical support, so they are the number `quadc lint` leads with: binding the order
must not leave the author blind to the thing that measurably matters. `quadc suggest` prints
the source reordering that would reduce the count, as a diff the author accepts or ignores.
**The machine proposes; the file decides.** That is the reverse of the usual split, where the
engine derives the order and the author can change it only through per-node attributes.

The statements in section 5.4 then cover what source order cannot express: nodes that belong
on one rank against the layering, nodes that must line up across the flow, which paths are
which nodes line up, which side a branch takes, which nodes form a group or a lane, how tall a covering node
is, and what role a thing plays.

### 6.4 The summary answer

| Property | Who decides | Mechanism |
| --- | --- | --- |
| Box sizes uniform | compiler, always | size classes, text fitted to box |
| Box edges aligned | compiler, always | whole-track footprints |
| Gaps equal | compiler, always | constant gutters, not minimums |
| Arrow spacing even | compiler, always | centered port lattice |
| Bend positions | compiler, always | channels in gutters |
| Ranks / layering | compiler, author overrides | longest-path layering; `samestep` |
| Where a node sits over its successors | compiler, author overrides | center of their extent, ties to source order; `between` |
| How far apart two columns are | **author** | `apart` |
| Order within a row | **author**, no syntax | source order; `order` to override |
| Which path is straight | **author** | `sameline` |
| Which side a branch takes | **author** | `side` |
| Which side an edge leaves by | compiler, author overrides | the side facing where it is going; `a.right -> b` |
| Grouping | **author** | `group` |
| Which lane a node is in | **author** | `lane` |
| Lane widths | compiler, always | each lane as wide as its own members need |
| Nodes lined up along the flow | **author** | `sameline` |
| How far a covering node spans | **author**, by naming what it covers | `covers` |
| Direction inside a group | **author** | `flow` in a `group` block |
| A role's appearance | theme, uniformly | `role` plus a theme file |
| Typographic scale | author, once per diagram | `grid` block |

**The compiler owns the geometry; the author owns the meaning.** The tools in section 2 do the
reverse: they derive the arrangement and bound the spacing only from below.

## 7. Alternatives rejected

These forks were live during this design. Each is recorded with the reason, so they are not
reopened by accident.

**A typographic mode on an existing language** — a `--typographic` flag on D2, or a
post-processing pass over Graphviz output. Rejected. The invariants are properties of the
coordinate model, and both hosts have a continuous model with minimum-based spacing, so the
mode would have to replace layering, placement and routing and would share only the parser.
A pass that snaps the finished drawing is the NP-hard problem in section 2.4. And I8 cannot be
bolted onto a host whose contract is to always render something: refusing to emit has to be
the compiler's own decision, taken before any geometry exists.

**A constraint layer over a solver** — SetCoLa-style set constraints compiled to WebCoLa, or
alignment constraints handed to libcola. Rejected for the reason in section 2.2: alignment
becomes something the author states per diagram and restates after every edit. A solver also
returns real-valued coordinates, which puts the grid back on the far side of a snapping step.

**Crossing minimization on by default, with source order only as a tie-break** — the
conventional arrangement, and what ELK does. Rejected in favor of binding source order
(section 6.3). Tie-break-only ordering means an edit to the source can leave the picture
unchanged while an unrelated edit reshuffles it, which loses the property that makes the
default hint worth having. Crossing reduction survives as `quadc suggest`.

**Per-node appearance attributes** — `reject.fill = red`, or a `style` block keyed by node
name. Rejected in favor of `role` plus a theme. A per-node attribute is the numeric escape
hatch of section 5.5 rule 1 in a different coat: written once per node, saying nothing about
why, and leaving the next reader unable to tell a meaningful red from a decorative one. Naming
the role instead means one statement covers every member, the reason survives in the file, and
I10 can promise that no appearance change ever moves a box.

**One `config` block for everything numeric** — folding `grid`, and any statement that carries a
count, into a single settings section. Rejected. The split is between what is true of the whole
document and what is true of named things, not between what has numbers in it and what does not.
`apart` names two nodes and belongs beside the other statements about those nodes; `grid` names
nothing and belongs in a block. Sorting by data type would put two statements about one pair of
nodes in different sections of the file, which is the thing the graph and intent split exists to
avoid.

**Gaps in length units** — `apart a b: 3u`, or a per-edge `gap`. Rejected, and this is the one
rejection the whole document rests on. I3 says every horizontal gap is exactly `g` and every
vertical gap exactly `v`, as values rather than minimums, and section 3 is the argument for why:
an eye reads unequal gaps as meaning, so three gaps of 3, 3.4 and 3 units look like a grouping
that is not there. A language that can set one gap can produce that picture, and no invariant
survives being optional. Distance across the flow is available as `apart a b: n lines`, which
moves a column by whole tracks and leaves every gap in the diagram equal to every other.

Distance *along* the flow is not offered in any form. A rank is what the edges say it is, so
separation along the flow belongs to the graph and not to the intent section; `samestep` is there for
the one case where the layering is wrong about which nodes are peers.

**A circle at each corner** — easing a corner with a circular fillet, the way a rounded rectangle
is drawn, rather than with a quadratic curve. Rejected. A circle has one radius, so it eats the
same length off both runs it joins, and two runs of different lengths keep a straight remainder on
the longer one however tight a theme asks for — `corners = 0` would then not do what it says. A
quadratic takes each of its two ends from its own run, so every run is spent whole.

**Row spans as a number** — `kind broker box rows [3]`, to match the column `spans` list.
Rejected in favor of `covers`. A column span is a number the *compiler* picks by measuring
text; a row span written by hand is a number the *author* picks and then has to maintain. The
picture wanted is always "as tall as the things it serves", so that is what the language says.

## 8. Implementation

### 8.1 Pipeline

1. **Parse** to a graph plus declarations plus intent statements. Resolve every name here,
   group and lane names used as edge endpoints included, and reject a node claimed by two lanes
   naming both lines that claimed it.
2. **Kinds and size classes.** Measure each label with the pinned face, keep the author's line
   breaks, break further by UAX #14 only where a line still does not fit, fit to the shape's
   inscribed rectangle, pick the smallest allowed span, then promote the kind to the maximum
   span used within it.
3. **Layering.** Break cycles first with a deterministic feedback-arc heuristic, using source
   order as the tie-break, then run longest-path layering over the resulting DAG, subject to
   `samestep`. `covers` is not a constraint here and cannot be: it is defined in terms of the tracks
   its named nodes occupy, and tracks are not assigned until step 5, so layering would be
   waiting on its own output. Self-loops are not cycles: lift them out
   before this step and restore them in routing. Back edges are sent round the outside rather
   than drawn as a diagonal, into a corridor reserved for them that holds channels the way any
   other gutter does, so several back edges nest instead of stacking on one line.
4. **Ordering.** Source order is binding. `order` overrides it. `side` partitions a branch about
   its own line. Crossings are counted here for `lint` and `suggest`, and never acted on silently.
5. **Lanes and track assignment.** Size every lane to the track count its own members need and
   lay the lanes across the cross axis in declaration order. Then accumulate subtree widths
   bottom-up in whole tracks and place each node on its tracks in a top-down pass inside its
   lane, holding each `sameline` on one track, and each `covers` node across the
   tracks its `covers` names turn out to occupy — resolved here, where those tracks are known,
   with the covering node's own rank coming from its edges as usual and an I8 conflict if that
   rank falls outside the block it must cover. A node whose successors are already placed takes
   the track holding the
   center of their combined extent; where that extent is an even number of tracks the center
   falls in a gutter, and the node takes whichever of the two tracks either side of it lies
   toward its first successor in source order — not that successor's own track, which would push
   a node to the end of a wide fan rather than the middle of it. A `between` statement overrides
   the whole rule, and is exact or an error. That
   center is quantised to a track and never to half a pitch: `p` is `27u` under the
   default grid, so a footprint offset by `p/2` is not an integer multiple of `u` and I1 would
   fail — and a rule that divided the pitch would make the arrangement depend on whether the
   author's gutter happened to be even. Rows are centered on a single diagram axis, and the axis
   is fixed once per diagram as either a grid line or a track center, so cross-row alignment
   holds for rows with both even and odd track counts.
6. **Routing.** Which side an edge leaves by, which side it arrives at, where it turns and what
   shape it takes are one decision rather than four, because a rule that picks a side cannot know
   whether the route it implies runs through a node. So for each edge, in source order, weigh
   every route it could take — each pair of sides the two shapes can carry a port on, and for the
   routes that turn twice, each channel in the gutter between them — and take the best.

   The weighing is lexicographic, not a weighted sum: a route that cuts through a node loses to
   one that does not however many bends it saves; then the one that keeps out of the corridor the
   flow itself runs through; then the one sharing less of a channel; then the one crossing fewer
   already-routed edges; then the one with fewer bends; then the one that does not join a
   side whose middle a straight-through edge has already taken; then the one closer to the shape
   its direction is read in; then the shorter; then, where the two cross sides would do equally
   well, the outward one; and last, the channel nearest the middle of the gutter it turns in. Ordering
   the terms rather than weighting them keeps every rule in one place and leaves no coefficient
   to retune when a diagram looks wrong.

   Sharing outranks crossing, and the two were the other way round until a diagram with three
   back edges drew them as one line. A crossing is a point the reader passes over and both lines
   go on either side of it; a shared channel is a length over which one of the two lines is not
   drawn at all. The cheaper-looking answer was always to hide the second line inside the first,
   which is the one outcome a reader cannot recover from.

   The straight-side term — the one that avoids a side whose middle a straight-through edge has
   already taken — keeps a side from reading as one centered arrow and one pushed aside.
   I5 holds a straight-through edge to the track its two nodes share, so its port sits at the
   middle of the side it meets and cannot move; anything else arriving there fills outward and is
   the only thing off center. Sending it to another side instead leaves both of them centered on
   a side of their own. It charges only where that lattice is really in play: a route that is
   itself straight is held to its own track and is not pushed anywhere, two edges between one pair
   are spread about the center with neither of them on it (section 4.3), and a covering node's
   long sides carry a slot per track covered rather than the centered lattice.

   The term after it reads an edge that advances the flow out of the trailing side and into the
   leading one, because "into the top" is what tells a reader the rank advanced. A cross side is
   the second choice, and the along-flow side facing the wrong way is worse than either: a route
   into the trailing side has come up from under the box it ends on. Where a group declares a flow
   running back along the diagram's axis its members lie on the diagram's ranks in reverse, so the
   two along-flow sides swap and an edge advancing inside that group leaves by the leading one.

   The corridor term is what step 3 reserves the outer channel for. An edge that does not advance
   the flow — a back edge, or one between two nodes on a rank — has no business in the gutter
   between the ranks it joins: drawn there it runs beside the path forward and is read as part of
   it. The corridor is that gutter across the width the two footprints cover, and a route that
   lays a run inside it loses to one that goes round. The term after it reads the same way in
   both directions: an edge that advances the flow is read down out of one rank and into the top
   of the next, and one that runs back against it is read out of a side and around.

   Which flow that is depends on where the edge is. A group declaring its own flow along the
   diagram's axis lays its members on the diagram's ranks in reverse, so an edge reading forward
   inside the group counts down rather than up. Judged against the diagram it would look like a
   back edge and be sent round the outside, which is what once put a loop round a lane that reads
   upward; judged against the flow that governs both its ends, it is the path it looks like and
   is drawn straight.

   Every channel in one gutter gives a route of the same length with the same bends, so every
   term above the last one ties across all of them and the choice fell to whichever channel was
   enumerated first: the run between two turns was drawn hard against the footprint it left
   rather than midway between the two. A gutter of even width has one middle channel; an odd one
   has two equally near its middle, and the tie goes to the channel on the low side.

   A pair of sides with no room to turn between them is not a pair with no route: it turns clear
   of both instead, in the outer channel step 3 reserves. Dropping the pair leaves the router
   choosing among what is left, and what was left, for two nodes with a third between them, was a
   line straight through the third.

   Ports are placed once the routes are known, on the lattice of section 4.3, in the order the
   routes run: a slot moves a port along its own side, which changes no crossing the weighing
   already counted. An earlier draft of this section specified A* over the channel graph. It is
   not needed: the routes worth considering between two footprints are few enough to enumerate,
   and enumerating them keeps each rule visible as a term rather than buried in a heuristic.
7. **Verify.** Assert I1 to I6 and I9 to I12 on the finished geometry before emitting. I10 is
   checked by laying the diagram out a second time with every `role` statement dropped and
   requiring identical coordinates. A failed assertion is a compiler bug and says so.
8. **Emit** SVG, with a TikZ backend for LaTeX users, a PDF backend, and a
   box-drawing-character backend for terminals, all from the same integer coordinates and all
   over one walk of the finished geometry, so two of them cannot disagree about a diagram. A
   shape's outline, a label's baseline and an arrowhead's size are each decided once, upstream of
   every backend. The terminal is the one place a coordinate is quantised a
   second time, onto the character cell, and that happens at the edge rather than upstream.

### 8.2 Reused rather than written

- **Font metrics and shaping**: HarfBuzz via a binding, or `fontkit`/`opentype.js` in a JS
  implementation. Correct text measurement is the one place this design cannot approximate,
  because size classes depend on it.
- **Line breaking**: an existing UAX #14 implementation.
- **Nothing for layout.** No Cassowary/kiwi.js, no libcola, no ELK. A discrete grid makes
  placement a small combinatorial problem, and a continuous solver would return real-valued
  coordinates that then need snapping to the grid, which section 2.4 shows is NP-hard. The
  layered-graph part reduces to longest-path layering plus a two-pass track assignment, because
  binding the order takes crossing minimization out of the compiler; it runs only in
  `quadc suggest`.
- **Emission needs no library, and it is four formats rather than one.** Step 8 above names
  SVG, TikZ, PDF and box-drawing characters, and only one of those comes out of a PDF library.
  Every backend receives the same integer coordinates and writes them out; SVG is a few hundred
  lines and the rest are the same walk over the same structure. Keeping the backends thin is
  what keeps them agreeing with each other.
- **Whatever paints the text has to be what measured it.** This is the reason a drawing library
  is a backend and never the pipeline. Size classes come from measuring a label, so if one
  engine measures and another paints, two text engines decide one box and the box sized by the
  first is filled by the second. A backend either paints with the same shaping the measurement
  used, or it is handed positioned glyphs and paints those. ReportLab is a fair PDF backend on
  the second footing — it is the shortest path to a PDF and it draws this repository's book.
  (Its output also embeds a timestamp and a document ID, so byte-identical runs need
  `rl_config.invariant`. That is a one-line fix and not an argument against it.) `quadc`'s own
  PDF backend takes the same footing from the other side: it carries the face that measured
  inside the file and shows the glyphs the measurement chose, each at the offset it was measured
  at, so nothing in it asks a font for a width.
- **A backend that names a face rather than carrying it hands the text engine an anchor rather
  than a left edge.** SVG and TikZ give the string and the family to whatever draws them, so a
  text engine without that face sets the run in another and it comes out a width the measurement
  never produced. The width changes with the face and the anchor point does not: a label the
  compiler centered is handed the point it is centered on and stays centered in its box in any
  face, while one handed its left edge keeps that edge and slides by half the difference in
  width.
- **Do not measure text with a drawing library.** ReportLab's `stringWidth` sums per-glyph
  advances: no kerning, no ligature substitution, no shaping, and no complaint when handed a
  script the face cannot draw, since Helvetica returns a width for Thai text it has no glyphs
  for. Size classes are computed from these numbers, so an error there is an error in every box
  of the kind. This is what HarfBuzz is for.
- **libavoid** is not used either: its routing is continuous and object-avoiding, where this
  design needs a channel router over a fixed channel graph, which is both simpler and exact.

### 8.3 The implementation language

**Rust.** The choice follows from section 8.2 rather than from taste: the dependency that cannot
be approximated is text measurement, and Rust is the one ecosystem where that whole chain exists
without a C toolchain and was built to work together — `rustybuzz` for shaping, `ttf-parser` for
metrics and outlines, `unicode-linebreak` for UAX #14. These come from the `resvg` project, which
exists to render text correctly without a browser, which is this compiler's problem restated.

Four consequences of the design point the same way.

- **I7 wants a language with no ambient nondeterminism.** No GC, no hash seeding in the parts that
  matter — and the one real hazard, `HashMap`'s randomised iteration order, is removed by a rule
  the codebase can enforce: `BTreeMap` and `IndexMap` only, never `HashMap`, in anything that
  reaches layout.
- **I7 also wants a face the compiler ships**, which is `include_bytes!` and a static binary, not
  a font the user's machine happens to resolve.
- **`quadc` is a CLI in build pipelines**, so a single binary with no runtime is worth more than
  the convenience of a scripting language.
- **The web playground has to be the same compiler.** A language that cannot be tried in a browser
  is not adopted, and a second implementation in another language would be a second answer to I7.
  One `wasm32` target settles both.

The compiler itself is integer arithmetic, longest-path layering, a two-pass track assignment and
and a scored choice among the routes an edge could take — none of which asks for anything
exotic. `proptest` carries the
invariant suite of section 8.4.

Rejected: **Python**, whose `fontTools` is the best font library in any language, but which cannot
give a single binary and would make I7's golden-file test a promise about an interpreter as well;
and **TypeScript**, which wins the playground and loses the pipeline.

### 8.4 The test suite

The invariants are the test suite. Property tests over generated graphs assert I1 to I6 and I9
on every emitted diagram: all coordinates divisible by `u`, one footprint per kind but for
`covers` nodes, the multiset of horizontal gaps a single value, row pitches constant, aligned
edges with one segment, equal port gaps on every side, and no footprint across a lane
boundary. I10 is the second layout of step 7. I7 is a golden-file test
run twice in one process and once in a fresh one, so an emitter that leaks a timestamp into its
output fails it. I8 is a set of conflicting sources that must each fail with a named conflict
rather than a picture. Diagrams from the corpus are pinned as golden files of the
compiler's own SVG, so a change that moves anything in them fails the suite; the same test runs
`quadc` again in a new process and compares the bytes.

## 9. Scope of this document

This document covers the survey, the design of the grid model and the invariants, the surface
syntax, the automatic-versus-hints decision, and the implementation language. It does not cover
the repository layout, the theme file format, the diagnostic wording, sequence and state
diagrams as separate diagram types, interactive editing, or any incremental or animated
re-layout.
