# Every diagnostic, and what to do about it

quad refuses rather than drawing an untidy diagram. There are two kinds of message and they mean
different things.

A **conflict** is yours: two statements that cannot both hold. It names the rule and both spans.
Read both — the fix is usually in the one you did not expect.

A **violation** is quad's: a failed internal check, which is a compiler bug, and the message says
so. The source is fine. Report it.

```
d.quad: `a` belongs to two lanes
     4 | lane one "One" { a }
       | ^
     5 | lane two "Two" { a }
       | ^
```

`quadc` exits non-zero on either.

## Contents

- [Parse errors](#parse-errors) — the file could not be read
- [Name errors](#name-errors) — a name is missing, doubled, or the wrong sort of thing
- [Fit errors](#fit-errors) — the words do not go in the box
- [Placement conflicts](#placement-conflicts) — two statements about where something sits
- [Group and lane conflicts](#group-and-lane-conflicts)
- [Arrow conflicts](#arrow-conflicts)
- [Theme errors](#theme-errors)

## Parse errors

These come from the shape of the text rather than from what it means.

**``expected <something>, but <what was found>``** — the general parse error. The caret is on the
token that broke it. Common causes:

| What you wrote | What went wrong |
| --- | --- |
| `box my-node "A"` | a dash starts an arrow. A name is letters, digits and underscores. |
| `box a "A` | no closing quote — the message says so outright. |
| `sameline a, b, c` | only `role` separates its members with commas. |
| `apart a b: 2` | `apart` is measured in `lines`, and the word is required. |
| `kind k box spans 1` | the spans are a list: `spans [1]`. |

**``` `<word>` is a reserved word, so it cannot be used as a name ```** — see the list in
`statements.md`. `end` and `in` are the two that catch people.

**``` `flow` belongs in a `diagram` or `group` block ```** — `flow` is never written on its own.

**``` the `diagram` block belongs once, at the top of the file, before any declaration ```** — and
the same message for `grid`. Both go at the top, once each, `grid` first.

**``` a label belongs to one edge; write this edge on a line of its own ```** — a chain carries no
label: `a -> b -> c : yes` would not say which arrow the word is on. Write that arrow out
separately. A label part-way along a chain, `a -> b : yes -> c`, is a plain parse error instead.

**``` a length a diagram can be drawn with, between `0.001pt` and `144pt` ```** — a `grid` value
outside what can be drawn. A unit of nothing is a division by zero and a size of a thousand points
overflows the products the compiler measures text with.

## Name errors

**``` nothing in this file is called `x` ```** — a typo, or a name only ever used in a statement
rather than in an arrow or a declaration. A name that appears in an arrow declares a box; a name
that appears only in `sameline`, `lane`, `role` or the like declares nothing.

**``` `x` is declared twice ```** — one name, two declarations. Each name belongs to one thing.

**``` `x` is <a group|a lane|an edge>, and this statement names nodes ```** — you named a group
where the statement takes boxes. `sameline`, `samestep`, `order`, `covers` and `between` take
boxes; `apart` takes a box or a group; `lane` and `role` take either.

## Fit errors

**``` the label on `x` does not fit the widest span kind `k` may take ```** — the words will not go
in the box at any width the kind allows. Three fixes, in order of preference:

1. Shorten the label. A box in a flow diagram is a name, not a sentence.
2. Break it yourself: `box charge "Charge card" "via Stripe"` sets two lines.
3. Let the kind grow: `kind k box spans [1, 2]`.

A `choice` runs out of room sooner than a `box` — a diamond's inscribed rectangle holds about half
as much — so a question that fits a rectangle may still need `spans [1, 2]` as a diamond.

**``` the spans of kind `k` are read in ascending order, smallest that fits first ```** — write
`spans [1, 2]`, not `spans [2, 1]`.

## Placement conflicts

**``` `a` and `b` cannot both take one track, so this `sameline` cannot hold ```** — the two boxes
are in the same step, or something else has already claimed the line for one of them. Two boxes in
one step cannot share a line; that is what `sameline` means. Check whether you wanted `samestep`.

**``` the `samestep` statements naming `x` cannot all hold: each pushes the other later ```** — two
`samestep` statements over overlapping sets, pulling `x` in both directions. Drop one.

**``` `a` and `b` cannot be fewer than one line apart ```** — `apart a b: 0` is not a picture. Two
boxes on one line is what `sameline` says.

**``` `a` and `b` cannot be exactly N lines apart and satisfy everything else asked of them ```** —
the count is fighting a `sameline`, a lane width, or the room the boxes between them need. Either
raise the count or drop whatever else is holding those two.

**``` the center of the nodes `x` sits between falls in a gutter, where there is no track to put it
on ```** — `between` is exact and breaks no tie. The named boxes cover an even number of lines, so
their middle is a gap rather than a line. Either add a line with `apart`, or drop the statement and
take the default centering, which does break the tie.

**``` `x` cannot be placed between itself and anything else ```** — the subject after the colon
appears in the list before it.

**``` `x` cannot cover itself ```** — the same, for `covers`.

**``` `x` cannot cover nodes that sit outside the block it would span ```** — the covering box's
own step comes from its arrows as usual, and the boxes it names sit somewhere it cannot reach
across. Usually the fix is an arrow: a broker that covers three workers points at all three.

## Group and lane conflicts

**``` `x` belongs to two lanes ```** — each box belongs to at most one lane. Both spans are shown;
delete the name from one.

**``` the group `g` is placed as one unit, so its members cannot be spread across two lanes ```** —
put the group itself in a lane, not its members: `lane two "Two" { pair }`.

**``` `x` cannot sit where this puts it and stay in lane `l` ```** — a `sameline` (or another
placement statement) is pulling a box out of its band. A lane is a partition; nothing crosses a
boundary. Either drop the statement or move the box to the other lane.

**``` `x` is claimed by two groups, and belongs to one ```** — a box named by two groups at the
same level. Nest one group inside the other instead, and the box belongs to the innermost that
names it.

**``` `g` is written inside itself ```** — directly or through a cycle of nested groups.

**``` `g` holds no nodes, so an edge naming it has nothing to reach ```** — an arrow points at an
empty group. Either fill the group or point the arrow at a box.

## Arrow conflicts

**``` a loop on `x` leaves by one side and comes back by another facing a different way; these two
face the same way ```** — `a.left -> a.left`, or any pair of named sides that face the same
direction. Name two sides that differ, or name neither and let the router choose.

**``` a loop leaves one side of a node and comes back by another, and `g` is a group rather than a
node ```** — an arrow whose two ends name one group. A region has no sides to leave and return by.

## Theme errors

A theme file is edited by a person, so a value written wrongly is refused by the key that names
it rather than guessed at:

```
bad.toml: role.error.stroke: `crimson` is not a color; write one as `#rrggbb`
```

The key is named in full. Colors are `#rrggbb`; lengths are written the way a source writes one,
`8pt` or `1.4pt`. A key the theme does not name keeps the house value, so a theme can be three
lines — but a key it names wrongly stops the build.

`face` may only name a face the compiler carries, which is `DejaVu Sans`. Another family is refused
rather than measured with the one at hand, because measuring with a face you are not drawing with
produces a diagram nobody asked for.
