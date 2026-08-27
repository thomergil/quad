# Releases

What changed in each release, written as the change lands rather than on the day it ships.

## v0.1.0

The first release.

- `quadc build` writes a diagram as SVG, PDF, TikZ, JSON or plain text. The face it measures
  with is in the binary, so a diagram compiles the same on a machine with no fonts installed.
- `quadc fmt` rewrites a file in its canonical form, `quadc lint` counts what is worth reducing,
  `quadc suggest` offers an order that crosses fewer arrows, and `quadc why` names the statement
  that decided where a box sits.
- The language draws boxes, arrows, lanes and groups on a grid, under any of four flows, with no
  coordinate anywhere in the source. `DESIGN.md` is what it promises and `docs/quad-book.pdf`
  teaches it from the corpus in `examples/`.
- Homebrew installs it: `brew install thomergil/quad/quad`.
- The repository is a Claude Code plugin marketplace, and the `/quad:draw` skill teaches an agent
  to write a `.quad` file and compile it.
