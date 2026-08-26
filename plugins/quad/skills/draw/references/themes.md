# The theme file

A theme is the house: the typography and the ink every diagram in a project is drawn with. Hand it
to any `quadc` command with `--theme <file.toml>`. A source file that says nothing about a value
inherits it.

```sh
quadc build d.quad --theme theme.toml -o d.svg
```

Write a theme when a project has more than one diagram, or when the same diagram has to be drawn
two ways — for a slide and for print, on a light page and a dark one. The source names none of it,
so neither drawing needs the file edited.

A value the theme does not name keeps the built-in one, so a theme can be three lines. A value it
names wrongly stops the build and is refused by the key that names it, because a theme is edited by
a person.

## Three kinds of table

```toml
[grid]                          # the typography
unit = "4pt"
cell = [24, 8]
gutter = 6
rhythm = 8
face = "DejaVu Sans"
size = "9pt"
leading = "11.25pt"
label = "7.2pt"
title = "13.5pt"

[style]                         # how the drawing is made, apart from the ink a role decides
lane = "#f4f5f7"
page = "#ffffff"
group = "#71757c"
rule = "0.7pt"
dash = "3pt"
loops = "square"
corners = 100

[role.default]                  # the ink everything falls back to
stroke = "#1c1e22"
fill = "#ffffff"
text = "#1c1e22"
width = "1pt"
dash = "4pt"
head = "6pt"
dashed = false

[role.error]                    # and one role of its own
stroke = "#b82e24"
fill = "#fbf1f0"
text = "#b82e24"
width = "1.4pt"
```

Colors are `#rrggbb`. Lengths are written the way a source writes one: `8pt`, `1.4pt`. Every length
is greater than nothing and at most `144pt`.

## `[grid]` — the typography

| Key | Meaning | Default |
| --- | --- | --- |
| `unit` | the size every coordinate in the output is a whole multiple of | `"4pt"` |
| `cell` | one box, in units: `[width, height]` | `[24, 8]` |
| `gutter` | the gap between boxes side by side, in units | `6` |
| `rhythm` | the gap between one step and the next, in units | `8` |
| `face` | the face the words are set in | `"DejaVu Sans"` |
| `size` | the type size | `"9pt"` |
| `leading` | line to line | `"11.25pt"` |
| `label` | the size a word on an arrow is set at | `"7.2pt"` |
| `title` | the size the diagram's name is set at | `"13.5pt"` |

Naming `size` scales `leading`, `label` and `title` with it, unless the file names those too. So a
theme that only wants bigger type writes one line.

The unit and the size go together: raising `unit` alone makes every box bigger without making the
type any larger, and the label is then lost in the middle of it.

`face` may only name a face the compiler carries, which is `DejaVu Sans`. quad carries its face in
the binary rather than reading one from the machine, because two copies of one family differ
between platforms and the same file would then draw differently on a laptop and a build server.

## `[style]` — the drawing's own furniture

| Key | Meaning | Default |
| --- | --- | --- |
| `lane` | the shade behind a lane band; bands alternate between it and the page | `"#f4f5f7"` |
| `page` | the page, which is also what a word on an arrow is set on | `"#ffffff"` |
| `group` | the rule drawn round a group | `"#71757c"` |
| `rule` | how wide that rule is drawn | `"0.7pt"` |
| `dash` | how long each of its dashes | `"3pt"` |
| `loops` | `"square"`, a loop turning three corners, or `"round"`, three quarters of a circle | `"square"` |
| `corners` | how much of each corner an arrow keeps: `100` is the right angle, `0` leaves no straight part of a turning route at all | `100` |

`loops = "round"` suits a state machine. `corners` takes anything between the two, so `50` keeps
half of each corner and every turning arrow has a straight run either side of its curve. Neither
moves a box.

## `[role.<name>]` — the ink

`[role.default]` is what everything falls back to, and what a role naming no ink of its own is
drawn in.

| Key | Meaning | Default |
| --- | --- | --- |
| `stroke` | the line round a box, and the arrows | `"#1c1e22"` |
| `fill` | inside a box | `"#ffffff"` |
| `text` | the words | `"#1c1e22"` |
| `width` | how wide a line is drawn | `"1pt"` |
| `dash` | how long each dash, where something is dashed | `"4pt"` |
| `head` | how long an arrowhead is | `"6pt"` |
| `dashed` | dashes the outlines and the arrows alike | `false` |

Any name a source invents in a `role` statement can have a table of its own, and it keeps whatever
it does not name. The built-in theme defines three:

| Role | For |
| --- | --- |
| `error` | the path that goes wrong |
| `external` | something outside the system: a service someone else runs, a step done by hand |
| `muted` | a step that is there but not the point: a fallback, an old path kept alive |

A theme that does not define a name draws those boxes like any other, so an unknown role is never
an error.

## What a theme cannot do

A theme carries the grid, so changing it changes the geometry — that is what a grid is. What it
cannot do is move one box. There is no key for it, and a `role` carries ink and nothing else:
delete every `role` statement from a source and the diagram loses its coloring with every
coordinate identical.

## Three worked themes

A dark page, changing only what has to change:

```toml
[grid]
size = "10pt"

[style]
lane = "#232733"
page = "#1a1d26"
group = "#8b93a7"

[role.default]
stroke = "#c8cedd"
fill = "#1a1d26"
text = "#e6eaf2"

[role.error]
stroke = "#ff7a85"
fill = "#3a222a"
text = "#ff7a85"
width = "1.4pt"
```

A diagram still being argued about — everything lighter, everything dashed:

```toml
[style]
lane = "#f7f4ee"
group = "#a89a80"

[role.default]
stroke = "#8a8172"
fill = "#fffdf8"
text = "#5c554a"
dash = "2pt"
dashed = true

[role.error]
stroke = "#b8763a"
fill = "#fdf3e8"
text = "#b8763a"
dashed = true
```

A state machine, where a loop reads better as a circle and arrows turn in curves:

```toml
[style]
loops = "round"
corners = 0
```
