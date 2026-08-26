# quadc — the compiler design

`DESIGN.md` specifies the language and the contract. This document specifies the program that
honors it: the models, the interfaces, the module boundaries, and the tests. Section numbers
below refer to `DESIGN.md`.

The design rests on one idea carried down a level. Section 4 makes untidy diagrams
unrepresentable by choosing a coordinate model that cannot express them. This compiler does the
same thing to itself: wherever an invariant can be made unrepresentable in the type system, it
is, and only what is left over is checked at runtime.

## 1. The two structural decisions

**Layout has no floating point.** A coordinate is an integer count of grid units, and the type
that holds one has no fractional constructor:

```rust
pub struct Units(i32);    // an integer multiple of u
pub struct Tracks(i32);   // a whole span across the flow
pub struct Ranks(i32);    // a whole span along the flow
```

Points exist only at emission, where `Units` is multiplied by the grid's `u`. I1 is then a
property of the type rather than an assertion anyone has to remember to write, and the
half-pitch trap in section 8.1 — `p/2` being `13.5u` under the default grid — cannot be
expressed at all.

One place converts a measurement to `Units`: `measure`, turning font units into grid units by a
documented rounding rule. It is the only place a measurement from outside the grid crosses into
it, which is what makes I7 hold — a font metric is the one input that is neither the source text
nor a whole number of units. Arithmetic that stays in units divides too, and `Units`, `Tracks` and
`Ranks` carry no `Div`, so a quotient cannot be reached for by accident: it goes through `get()`,
where the rounding is written down beside it. The port lattice's `⌊w/(n+1)⌋`, a lane band's
half-gutter inset, the half point a run is shared at and the distance a corner reaches by are each
truncating integer division, which is reproducible; none of them is a second measurement.

**Layout is written once, in axis-relative space.** `flow` takes four values, and a group may
declare its own (section 5.4), so the direction is not a global constant and cannot be baked in.
Every stage works in `along` and `across` — the axis names, which are the compiler's and
never the source language's:

```rust
pub struct AxisSpan { pub along: Ranks, pub across: Tracks }
pub struct Flow(Direction);
impl Flow { pub fn to_page(&self, s: AxisSpan) -> PageRect { … } }
```

Direction appears in one function. Layering, track assignment, ports, lanes and `covers` are
each written once and hold for all four directions. Without this the compiler carries two
copies of every placement rule, which is the duplication that rots first: section 8.1's rule
that `covers` spans the cross axis would be two rules, and the two would drift.

## 2. The crate graph

Boundaries are crates rather than modules, because each one enforces a rule that a convention
would not survive.

```
quad-geom        Units, Tracks, Ranks, Axis, Flow, PageRect, PortSlot, isqrt
                 no diagrams, no I/O — the coordinate model and its arithmetic alone
quad-syntax      lexer, parser, AST, Span
                 no geometry types: a parse cannot compute a position
quad-model       Document, resolved names, the constraint sets, Conflict
quad-theme       grid, role map, the face the binary carries
quad-layout      measure → layer → place → route
quad-invariant   the invariant traits and I1–I12
                 depends on geom and model, never on layout
quad-emit        svg, pdf, tikz, text, behind one trait
quadc            the CLI: compile, fmt, lint, why, suggest
```

Two of those edges carry most of the weight.

`quad-invariant` does not depend on `quad-layout`. A checker that shares a helper with the code
it checks cannot fail: ask `place` and `verify` the same "is this gap `g`?" function and a bug in
that function hides itself in both. The check has to be an independent reading of the finished
geometry, and a crate boundary is what stops someone quietly importing the shortcut.

`quad-emit` receives the layout output type and nothing else. A backend cannot reach into
layout, so the four backends cannot drift apart: they render the same integers or they fail to
compile. Inside the crate they share more than the numbers. One `walk` visits the finished
geometry and hands each mark to a `Painter`, so a backend says how to make a mark and never what
to make or where. Anything a drawing needs but the geometry does not carry — a shape's outline,
a label's baseline, an arrowhead's triangle — is worked out once, above the trait. Stating any
of them twice is what drifted: two `height / 3`s, one rounded to whole units and one not, put a
port a third of a unit off the parallelogram it belonged on.

A curve is the one mark a backend draws with its own primitive rather than from points: SVG has an
arc and a quadratic, TikZ has an arc and a cubic, PDF has cubics only, and a character grid has
neither. So the circle a round loop runs on and the curve easing a corner are both handed down rather
than worked out again below.

The circle a round self-loop runs on is handed down as a circle — center, radius and which way
round — so every backend draws one circle rather than a polyline of its own that differs by where
it rounded. `Painter::arc` defaults to the path that holds the arc, which a backend with no curve of
its own draws.

`quad_model::Path` hands down every other line the same way: an edge's route and a note's fold
alike are a start and a list of steps, each step a straight run or the curve easing one corner.
`Path::of` is the one place the theme's `corners` share becomes geometry, so a backend, the JSON
output and label placement read one answer. `Path::corners` gives back the route's own corners,
which a coarser grid draws at every share. `Step::cubic` raises a quadratic to the cubic that PDF
and TikZ draw, and a cubic draws a quadratic exactly: its controls stand two thirds of the way to
the corner. `Path::curved` reports the room each curve takes. A label keeps out of that room, as it
keeps out of a round loop's circle.

An arrowhead is the one mark placed from a direction that need not be an axis, because `a ~> b`
may run at any slope. The triangle is set from the route's own heading rather than from the sign
of each axis: back along it by the head's length, and out either side square to it. Dividing by
that heading's own length is what turns it into a direction, so the divisor comes from the
geometry rather than from a constant: `quad_geom::isqrt` over the heading scaled to thousandths of
a unit, which is fine enough that a route one unit across and one along keeps its slope through
the root.

## 3. The pipeline is a chain of types

Each stage is a free function from the previous stage's output to the next. There is no shared
mutable context.

```rust
fn parse   (source: &str)                             -> Result<Ast, SyntaxError>;
fn resolve (ast: &Ast)                                -> Result<Resolved, Conflict>;
fn measure (doc: Document, theme, face: &dyn Metrics) -> Result<Sized, Conflict>;
fn layer   (sized: Sized)                             -> Result<Ranked, Conflict>;
fn place   (ranked: Ranked)                           -> Result<Placed, Conflict>;
fn route   (placed: Placed)                           -> Result<Layout, Conflict>;
fn verify  (layout: Layout)                           -> Result<Verified, Violation>;
```

`resolve` hands back `Resolved { document, roles }` rather than one value, and that is what
keeps the roles out of every type a layout stage receives.

The types are distinct and each carries only what its stage produced, which makes a whole class
of ordering mistake unwriteable. Section 8.1 step 3 cannot consult `covers`, because `covers` is
defined over tracks and `Sized` has no track in it — the circularity that had to be found by
hand and repaired in prose becomes a compile error here.

`Verified` is constructible only by `verify`. Every backend takes `&Verified`, so emitting
unverified geometry is not a discipline anyone has to maintain.

`route` is three steps behind one function, each with one owner. `plan` chooses a route for
every edge by weighing every legal one against a single lexicographic cost (section 8.1 step 6);
`ports` decides where on its side each end of those routes sits; the module around them turns
the two into the finished geometry. Keeping the choice and the slot apart is what makes both
tractable: a slot moves a port *along* its own side, so it cannot undo a crossing the routing
already weighed.

It can undo the routing's answer about a shared channel, though, so `ports` reads a cross side in
three steps. Endpoints are grouped by which side of the node their route comes from along that
side's own axis; within a group the one turning furthest out takes the port furthest from where
they all came, because any nearer port would send its run home across every rail it turned
outside of; and two turning the same distance out share a channel, so those are ordered by where
each runs along it. Reading the whole side by reach alone crossed two rails arriving from below,
and reading it by the far end alone put a route that turns further out on an inner slot.

A label is placed last of all, and where beside its run is only half the question: which run of
its own edge takes it is the other half. A route offers several, and one with another route
alongside is the wrong one, because the reader has two lines to hang the word on. The sweep along
the chosen run is that run's own length shared out rather than the label's width, so a stub
shorter than its label is read at whole units instead of offering its middle and then jumping
clear of the run.

`route` gives the diagram its margin last, and adds the band the diagram's name sits in at the
same time: the band goes on the page's vertical axis alone, above the margin, and every coordinate
moves down by it. `Layout::title_band` carries the band's height, so `size` adds it at the top once
rather than on both ends the way it adds the margin. Under `flow down` a lane's band is a column
that would otherwise run to the page edge, so it starts at the band's foot instead. The margin also
grows for a name wider than the drawing, the way it grows for a route that left the grid, because
the name is centered across what was drawn and would otherwise reach past both its sides.

An earlier version folded the name into the margin the flow runs along: that put the room beside
the drawing under `flow right` and left the name on one unit of air at the page's top edge, drawn
over the lane bands.

## 4. The models

**Document.** The graph and the intent, with every name resolved and every node carrying the
span that declared it. Nodes, edges and groups are index newtypes into flat vectors, so identity
is cheap and iteration order is the source order that section 6.3 makes binding.

**Constraint sets.** `resolve` sorts the twelve intent statements by the stage that consumes
them, and hands each stage only its own:

```rust
pub struct Constraints {
    pub ranks:   RankConstraints,    // samestep
    pub tracks:  TrackConstraints,   // sameline, side, lane, apart, between
    pub extents: ExtentConstraints,  // covers
    pub order:   OrderConstraints,   // order
}
pub struct RoleMap { … }             // role — deliberately not in Constraints
```

`RoleMap` is not reachable from any layout stage. That is I10 made structural: layout cannot let
a role move a box, because it is never given the roles. The differential test in section 7
confirms what the types already guarantee.

**Reading an endpoint.** An edge end is a node or a group, and the questions asked of it have
different right answers: which nodes it reaches, which node the line is drawn to, and which node
it names where it names one rather than a group. Each is a method on `Document` that matches
`Endpoint` with no wildcard arm. The answers differ on purpose, so a site that matches the enum
by hand chooses a reading without recording that it chose, and four sites did, each differently:
`layer` expanded a group to its members, `place` threw the edge away, `route` narrowed it to the
first member, and `suggest` skipped it. Every stage now calls a named reading. `place` converts
an endpoint into its own packing unit, which is the one conversion left outside `quad-model`.

`route` reads an endpoint a fourth way: a group named by an edge joins the nodes in the list of
footprints the router weighs, as the rule drawn round it, so the edge ends on the region. Those
entries are ends only and never obstacles — a rule is not ink a line can hide behind, and every
arrow into a group crosses one to reach what it holds — so the router counts a route as cutting
through a footprint only for the shapes actually drawn.

That conversion is what let `place` treat a group as one thing. Track assignment is keyed on the
unit the packer packs rather than on nodes, and it runs once per nesting level, the way
`pack_within` packs: a group is one unit to what is outside it and a level of its own to what is
inside. Outermost first, so a level starts from the block the level above gave the group it sits
in and refines it; a level that ran the other way round would hand a member of a group a track
the group had not been given yet.

**The theme.** `Theme` holds the grid, the face, the leading, the ink of each role and the ink of
the diagram's own furniture, and `Theme::from_toml` is the one place a written value becomes one
of those. A color is a `Color` rather than a string, so a malformed one is refused where it is
read instead of reaching three backends that each parsed it again — one of which wrote it through
unchanged while the other two quietly drew black. Nothing in `quad-emit` holds a color or a dash
length of its own: `walk` hands each one down, so changing the house gray is one line in one file.

**The face.** quadc carries `DejaVu Sans` in the binary — `include_bytes!` in `quad-theme`, its
license beside it — and never reads a font from the machine. I7 says the source and the grid
decide the layout, and a font found on the machine makes the machine part of the input: two
copies of one family differ between releases and between platforms, so the same file would draw
differently on a laptop and on a build server, silently, because a box measured a hair wider is
still a legal diagram. Carrying the bytes also means quadc runs where no font package does; the
compiler reading `/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf` failed on macOS at the first
diagram. A theme naming another family is refused rather than measured with this one.

**Shaped text.** `measure` shapes each label once, with the pinned face, and the positioned
glyphs travel through the pipeline to the backends. Nothing re-measures. Section 8.2's rule —
whatever paints the text has to be what measured it — is then a fact about the data flow rather
than a promise each backend keeps separately.

**Provenance.** `Placed` records, for every node, the statement that decided its rank and its
track. `quadc why` reads that map. Deciding it now costs a field; retrofitting it means
re-deriving every placement decision after the fact.

## 5. The home of each invariant

| | Enforced by | How |
| --- | --- | --- |
| I1 Grid | type | `Units` has no fractional constructor |
| I2 Uniform size | type and check | `Tracks` for whole spans; checked for one footprint per kind |
| I3 Constant gutters | check | the multiset of gaps on each axis has exactly one value |
| I4 Rhythm | check | every rank position is a whole multiple of its axis pitch from the first |
| I5 Straightness | check | same-track edges are one segment; every other run is axis-parallel |
| I6 Ports | check | per side, slot offsets form an arithmetic sequence centered on the side |
| I7 Determinism | differential | two runs in one process and one in a fresh process, compared byte for byte |
| I8 All or nothing | corpus | every conflicting source fails with a named conflict and two spans |
| I9 Lanes | check | the bands running end to end and covering the diagram, boundaries on gutter centers, no footprint across one, every band holding its own members |
| I10 Ink is not geometry | type and differential | layout never receives `RoleMap`; confirmed by laying out twice |
| I11 Groups | check | nothing outside a group overlaps the region drawn round it |
| I12 The title band | check | a named diagram reserves a band, the name sits inside it, and nothing else does; an unnamed one reserves none |

The checks are one crate with two traits, because the invariants have two shapes:

```rust
pub trait Invariant             { fn check(&self, d: &Layout) -> Result<(), Violation>; }
pub trait DifferentialInvariant { fn check(&self, a: &Layout, b: &Layout) -> Result<(), Violation>; }
```

`verify` runs the registry. The property tests run the same registry. Adding an invariant is one
file, and it lands in the compiler and the test suite at once.

## 6. Diagnostics

I8 is worth only as much as its messages. Every AST node carries a `Span`, and every conflict
names the rule and both statements that cannot hold together:

```rust
pub struct Conflict { pub rule: ConflictKind, pub first: Span, pub second: Span }
```

`miette` renders it against the source. A `Violation` from `verify` is a different type on
purpose: a failed invariant is a compiler bug, not a user error, and it says so.

## 7. Tests

Five layers, in the order they catch things.

**Property tests over generated graphs.** A strategy generates arbitrary sources — random DAGs,
random kinds and labels, random intent statements, all four flow directions, lanes and groups —
and asserts one property:

> For any generated source, `compile` either returns a diagram satisfying every invariant, or
> fails with a conflict naming two spans.

That single property exercises I1 through I6, I9 and I8 together, and it is the one test that
finds what nobody thought to write a case for. `proptest` shrinks a failure to the smallest
graph that still fails, which is what makes a report from it actionable.

The line a route is drawn along is checked by a property rather than by an invariant. A round
loop's circle rides on the `Layout`, so `verify` checks it; an eased path does not, because it is
worked out at emission from the corners and the share, leaving nothing on the `Layout` for a
checker to read. The property asserts what `Path::of` owes, over the same generated diagrams, at
every share and under both loop styles: every point it hands a backend stands on the route, each
curve's control point is a corner the route turns at, the corners it runs through are the route's
own, and it draws a curve exactly where the route turns and has room to turn in.

**Differential properties.** I7 compiles the same source twice in one process and once in a
fresh one, comparing bytes. I10 compiles with roles and again with every `role` statement
stripped, comparing coordinates.

**The pinned figures.** Sources from the corpus, chosen to cover lanes, roles, groups,
`covers`, self-loops, parallel edges and eased corners, each with the compiler's own SVG committed
beside the test, and against the theme the figure names where that is not the house one. This is the acceptance suite: it ties the compiler to the examples the design document
argues from, so a change that moves figure 5 breaks a test. The same test runs `quadc` again in
a new process and compares the bytes, which is the half of I7 no in-process test can reach.

**The conflict corpus.** One source per conflict shape named in section 4.5 — a node in two lanes, a group across two lanes, a group written inside itself, a `covers`
its subject cannot reach, a `between` whose center falls in a gutter, a node a `sameline` pulls out
of its lane, a loop whose two named sides face the same way, an edge naming a group that holds
no node, a group named where a statement takes nodes — each asserting the exact diagnostic.

**The prose that carries examples.** `examples/` is the book's content and `plugins/` is the skill
an agent reads, and both teach by printing a source beside what it draws. A source that no longer
compiles teaches the reader to write a file the compiler refuses, so both are walked and compiled:
every `.quad` under `examples/`, and every fenced `quad` block and every fenced `toml` theme under
`plugins/`. What keeps the second honest is that only a whole file carries a
language on its fence — a fragment carries none and is not checked, because checking it would mean
either weakening the test or padding the fragment into something the page did not want to show.

Tests are written against the stage signatures in section 3 before the stages are filled in,
which is possible because those signatures are the contract and nothing in them depends on how a
stage works inside.

## 8. Dependencies

Each was checked against its current release rather than recalled.

| Crate | Version | For |
| --- | --- | --- |
| `ttf-parser` | 0.25 | face metrics and per-character advances |
| `icu_segmenter` | 2.3 | UAX #14 line breaking, actively maintained, unlike `unicode-linebreak` |
| `indexmap` | 2.14 | deterministic iteration; `HashMap` is banned in anything reaching layout |
| `toml` | 1.1 | reading the theme file |
| `proptest` | 1.11 | the generated-graph properties |

Five things are written rather than pulled in. The graph is a pair of vectors with index
newtypes, because what `petgraph` offers is algorithms and the layering here is custom, while
the iteration-order guarantee I7 needs is not something it promises. SVG, TikZ and terminal
emission is writing text from integers, where a document builder would add a dependency and take
away control of the bytes. Layout uses nothing: section 8.2 already rules out a solver.

The PDF backend is the fifth, and it revises the call this document first made for `pdf-writer`.
A page here is one content stream of lines and filled paths, plus the face that measured carried
whole, plus a cross-reference table — three hundred lines against a library whose value is the
parts of PDF this backend never reaches for. The snapshot of the whole file is what holds it to
its format, and writing the bytes directly is what keeps I7 a property of this compiler rather
than of a dependency's release notes.

The parser is the last of them, and it revises the call this document first made for `winnow`. Once
names cannot be keywords the grammar of section 5 is LL(1) on a token stream, and a statement
ends simply at the next keyword. A hand-written recursive descent is then a few hundred lines
with no library between a malformed source and the message it produces, which is what I8 is
worth. `miette` was dropped with it: `Conflict` already carries the two spans, and rendering
them against the source is a dozen lines.

**Measurement carries its own positions.** `TrueTypeFace` returns a `ShapedRun` holding where
every character sits, and the PDF backend paints from those offsets rather than handing the
string to another engine. That satisfies section 8.2's rule directly — what paints the text is
what measured it — and it is why a shaping engine is not needed for correctness here. Adding one
changes the numbers in the run, not the contract around it.

SVG and TikZ cannot paint from those offsets: both name a face and leave the drawing to whatever
text engine reads them. So `Painted` carries an `Anchor` beside its left edge, and those two
backends place a run by the point the anchor names — `text-anchor="middle"` at a box's center
line, `anchor=base` at the same point — rather than by an edge computed from a width the text
engine's face may not share. A run set in a substituted face still comes out at the wrong width,
but it stays centered.

## 9. The state of it

The pipeline runs end to end and nothing in this document is owed. `quadc build`, `quadc fmt`,
`quadc lint`, `quadc suggest` and `quadc why` work; all four backends of section 8.1 step 8
write; `quad-invariant` enforces I1 to I6 and I9 to I12 on the finished geometry, the same
registry the property tests call; and the pinned figures are golden files checked in a
process of their own. `cargo test --workspace` is the whole check scope.

## 10. Left alone by this design

The JSON backend is a fifth format `DESIGN.md` does not ask for: it
writes the finished geometry rather than a drawing, for a tool that draws it itself, and it
carries the outline, the baselines, the heads and the ink each thing resolved to, so that tool
draws quad's marks in the theme quadc was handed rather than working out either for itself.
`tools/book/build_book.py` is the tool it exists for, and it holds no color of its own. It reads
the corpus as it stands: one directory per part, named by that part's `PART.md`, in the order the
language is learned in — shapes, then two boxes, then placing, arrows, branching and kinds, then
the structure statements, then the grid and themes, and the whole diagrams last. Examples that
follow one another share a page where they fit, so a pair a reader is comparing lands in one
view; the pagination is decided before anything is drawn, which is how the contents can name the
page a part opens on. There is no divider page between parts: the running head names the part on
every page and the contents names where each one starts, so a page carrying nothing but a list of
what follows earns none of the paper it costs. Each example carries its heading in comments the compiler ignores: `# title:`
and `# note:` on every one, `# about:` on the one that introduces a keyword — a paragraph saying
what that word is and when to reach for it, which the note above it has no room for — and
`# theme:` where the picture was compiled against something other than the house theme. `# without:` names one line of the source, and the page then draws the diagram twice — as
written, and with that line taken out — so a statement can be seen doing something rather than
described doing it. The line is printed like the rest of the source, so both drawings still come
from text the page shows. Those five are all the book reads, and two tests hold them: one refuses
a sixth spelling, the other refuses a `# without:` naming a line the source does not have. `quadc suggest` reads the layout and writes a source diff, and nothing
in the compiler depends on it. `fmt` works on the AST with spans and never on the layout.
Incremental and animated re-layout stay out, as section 9 of `DESIGN.md` says.

## 11. In plain English

The compiler is a chain of seven functions, each taking the last one's output. The types are
built so that most of the contract cannot be broken: a coordinate is a whole number of grid
units, a footprint is a whole number of tracks, and the layout code is never handed the colors,
so it cannot let a color move a box. The rest is checked by one module that both the
compiler and the tests call, so there is one copy of every rule. Layout is written once for all
four flow directions by working in "along the flow" and "across the flow" rather than in x and
y, and a group that declares a direction of its own is laid out along that one while the diagram
places the group. The backends share a walk for the same reason the checks share a registry:
whatever two of them would otherwise decide separately is decided once above both. The main test
generates random diagrams and asserts that each one either satisfies every invariant or fails
with a named conflict, and the pinned figures are snapshot tests, so a change that moves any of
them goes red rather than passing unread.
