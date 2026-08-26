//! The box-drawing backend, for a diagram read in a terminal.
//!
//! A character cell is a second, coarser grid: one column is half a gutter wide and one row half
//! a rhythm deep. Half rather than whole is what leaves a free row between two ranks and a free
//! column between two tracks, so a run between them has a line of its own to be drawn on. This is
//! the one place a coordinate is quantised a second time, and it happens here at the edge rather
//! than upstream, where I1 would lose its meaning.
//!
//! At this resolution a shape is its cell. A diamond eight columns wide by two rows deep cannot
//! be drawn as a diamond, so every node is a rule round its footprint and the label inside says
//! what it is.

use crate::backend::{Backend, Target};
use crate::scene::{walk, Painted, Painter};
use quad_geom::{PagePoint, PageRect, Points, Units};
use quad_model::{Outline, Path};
use quad_theme::{Color, Ink};

pub struct Text;

impl Backend for Text {
    fn name(&self) -> &'static str {
        "text"
    }

    fn extension(&self) -> &'static str {
        "txt"
    }

    fn emit(&self, target: &Target<'_>) -> Vec<u8> {
        let layout = target.verified.layout();
        let (width, height) = layout.size();
        // The cell is a group's clearance, so a region's rule always lands a cell clear of what
        // it holds rather than on the same row as a member's own border.
        let (clear_x, clear_y) = layout.flow.clearance(&layout.grid);
        let (across, down) = (clear_x.get().max(1), clear_y.get().max(1));
        let mut canvas = Canvas {
            columns: width.get().div_euclid(across) + 1,
            rows: height.get().div_euclid(down) + 1,
            across,
            down,
            unit: layout.grid.unit.get().max(1),
            cells: Vec::new(),
            marks: Vec::new(),
        };
        canvas.cells = vec![Cell::Blank; (canvas.columns * canvas.rows) as usize];
        walk(target, &mut canvas);
        canvas.finish().into_bytes()
    }
}

/// A character grid, written into and then read out row by row.
struct Canvas {
    columns: i32,
    rows: i32,
    /// Grid units per character column, and per character row.
    across: i32,
    down: i32,
    /// The grid unit, in thousandths of a point, which reads a text position back into units.
    unit: i32,
    cells: Vec<Cell>,
    /// The marks stamped last. A head shares its cell with the rule round the node it points at,
    /// and a label shares its row with a box on a grid this coarse, so both would be erased by
    /// the rules drawn after them.
    marks: Vec<(i32, i32, String)>,
}

/// The contents of one cell of the grid.
///
/// A line is kept as the directions it reaches rather than as the character it will become, so
/// a second run through the cell joins what is already there. Reading the directions back off a
/// character cannot do that: a corner and a straight run are the same glyph seen from one side.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cell {
    Blank,
    Line(Joins),
    Mark(char),
}

/// The four ways a line leaves a cell, which is what decides the character drawn there.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Joins {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
}

impl Joins {
    /// Records that the line in this cell reaches toward the neighbor in that direction.
    fn reach(&mut self, dx: i32, dy: i32) {
        self.left |= dx < 0;
        self.right |= dx > 0;
        self.up |= dy < 0;
        self.down |= dy > 0;
    }
}

impl Canvas {
    fn column(&self, x: Units) -> i32 {
        x.get().div_euclid(self.across)
    }

    fn row(&self, y: Units) -> i32 {
        y.get().div_euclid(self.down)
    }

    fn units(&self, length: Points) -> Units {
        Units(length.get().div_euclid(self.unit))
    }

    fn set(&mut self, column: i32, row: i32, cell: Cell) {
        if column >= 0 && row >= 0 && column < self.columns && row < self.rows {
            self.cells[(row * self.columns + column) as usize] = cell;
        }
    }

    fn put(&mut self, column: i32, row: i32, character: char) {
        self.set(column, row, Cell::Mark(character));
    }

    fn get(&self, column: i32, row: i32) -> Cell {
        if column < 0 || row < 0 || column >= self.columns || row >= self.rows {
            return Cell::Blank;
        }
        self.cells[(row * self.columns + column) as usize]
    }

    fn joins_at(&self, column: i32, row: i32) -> Joins {
        match self.get(column, row) {
            Cell::Line(joins) => joins,
            _ => Joins::default(),
        }
    }

    /// Draws a run of line, joining it to whatever already meets each cell.
    ///
    /// A cell in the middle of the run reaches both ways along it; the two ends reach only
    /// inward, so a rule's corner is a corner rather than a cross.
    fn line(&mut self, from: (i32, i32), to: (i32, i32)) {
        let (dx, dy) = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs());
        for step in 0..=steps {
            let (column, row) = (from.0 + dx * step, from.1 + dy * step);
            let mut joins = self.joins_at(column, row);
            if step > 0 {
                joins.reach(-dx, -dy);
            }
            if step < steps {
                joins.reach(dx, dy);
            }
            self.set(column, row, Cell::Line(joins));
        }
    }

    /// A rule round a footprint, in whichever characters the caller draws rules with.
    fn frame(&mut self, rect: PageRect, dashed: bool) {
        let (left, right) = (self.column(rect.x), self.column(rect.right()));
        let (top, bottom) = (self.row(rect.y), self.row(rect.bottom()));
        if dashed {
            for column in left..=right {
                self.put(column, top, '·');
                self.put(column, bottom, '·');
            }
            for row in top..=bottom {
                self.put(left, row, '·');
                self.put(right, row, '·');
            }
            return;
        }
        for column in left..=right {
            for row in top..=bottom {
                self.set(column, row, Cell::Blank);
            }
        }
        self.line((left, top), (right, top));
        self.line((right, top), (right, bottom));
        self.line((right, bottom), (left, bottom));
        self.line((left, bottom), (left, top));
    }

    /// Where a run starts, placed by its own middle: the left edge is measured in points the
    /// terminal cannot honor, but the middle of the run is the middle of the cell either way.
    fn middle_of(&self, line: &Painted<'_>) -> (i32, i32) {
        let middle = self.units(Points(line.left.get() + line.run.width.get() / 2));
        let width = line.text().chars().count() as i32;
        (self.column(middle) - width / 2, self.row(self.units(line.baseline)))
    }

    fn write(&mut self, column: i32, row: i32, text: &str) {
        for (at, character) in text.chars().enumerate() {
            self.put(column + at as i32, row, character);
        }
    }

    fn finish(mut self) -> String {
        for (column, row, mark) in std::mem::take(&mut self.marks) {
            self.write(column, row, &mark);
        }
        let mut out = String::new();
        for row in 0..self.rows {
            let line: String = (0..self.columns)
                .map(|column| match self.get(column, row) {
                    Cell::Blank => ' ',
                    Cell::Line(joins) => character_for(joins),
                    Cell::Mark(character) => character,
                })
                .collect();
            out.push_str(line.trim_end());
            out.push('\n');
        }
        out
    }
}

impl Painter for Canvas {
    /// A lane is a band of background, and a character grid has none.
    fn panel(&mut self, _rect: PageRect, _fill: Color) {}

    fn region(&mut self, rect: PageRect, _ink: Color, _width: Points, _dash: Points) {
        self.frame(rect, true);
    }

    fn shape(&mut self, outline: &Outline, ink: &Ink) {
        self.frame(outline.rect(), ink.dashed);
    }

    fn text(&mut self, line: &Painted<'_>, _ink: &Ink) {
        // Placed by its own middle: the left edge is measured in points the terminal cannot
        // honor, but the middle of the run is the middle of the cell either way. Stamped last,
        // like every other mark, so a rule drawn after it does not erase a character of it.
        let (column, row) = self.middle_of(line);
        self.marks.push((column, row, line.text().to_string()));
    }

    fn route(&mut self, path: &Path, _ink: &Ink, _dashed: bool) {
        // A character cell is a coarser grid than the unit, so a terminal draws the corners a
        // curve eased: a diagram reads the same there whatever share a theme asked for.
        for pair in path.corners().windows(2) {
            self.line(
                (self.column(pair[0].x), self.row(pair[0].y)),
                (self.column(pair[1].x), self.row(pair[1].y)),
            );
        }
    }

    fn head(&mut self, corners: [(Points, Points); 3], _ink: &Ink) {
        let [tip, left, right] = corners.map(|(x, y)| PagePoint {
            x: self.units(x),
            y: self.units(y),
        });
        let character = if left.y == right.y {
            if left.y < tip.y {
                'v'
            } else {
                '^'
            }
        } else if left.x < tip.x {
            '>'
        } else {
            '<'
        };
        self.marks.push((self.column(tip.x), self.row(tip.y), character.to_string()));
    }

    /// A character grid draws no curve, so the loop is the path that holds the arc.
    fn arc(&mut self, turn: quad_model::Turn, points: &[PagePoint], ink: &Ink, dashed: bool) {
        self.route(&Path::straight(&turn.hull(points)), ink, dashed);
    }

    fn text_on_panel(&mut self, line: &Painted<'_>, _ink: &Ink, _behind: Color) {
        let (column, row) = self.middle_of(line);
        self.marks.push((column, row, line.text().to_string()));
    }
}

/// The box-drawing character for a cell a line leaves in these directions.
fn character_for(joins: Joins) -> char {
    match (joins.up, joins.down, joins.left, joins.right) {
        (true, true, false, false) | (true, false, false, false) | (false, true, false, false) => {
            '│'
        }
        (false, false, true, true) | (false, false, true, false) | (false, false, false, true) => {
            '─'
        }
        (false, true, false, true) => '┌',
        (false, true, true, false) => '┐',
        (true, false, false, true) => '└',
        (true, false, true, false) => '┘',
        (true, true, false, true) => '├',
        (true, true, true, false) => '┤',
        (false, true, true, true) => '┬',
        (true, false, true, true) => '┴',
        (true, true, true, true) => '┼',
        (false, false, false, false) => ' ',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(source: &str) -> String {
        crate::tests_support::text_of(&Text, source)
    }

    /// A character grid has no curve, so it draws the corners the curve was eased from and a
    /// diagram reads the same in a terminal whatever the theme asks for.
    #[test]
    fn a_character_grid_draws_the_corners_however_the_theme_eases_them() {
        let source = "a -> b\na -> c";
        assert_eq!(crate::tests_support::eased_text_of(&Text, source), drawn(source));
    }

    #[test]
    fn a_box_is_drawn_as_a_rule_round_its_footprint() {
        let out = drawn("box a \"A\"");
        assert!(out.contains('┌') && out.contains('┐'), "{out}");
        assert!(out.contains('└') && out.contains('┘'), "{out}");
        assert!(out.contains('A'), "and the label inside it");
    }

    #[test]
    fn a_route_joins_the_two_it_runs_between() {
        let out = drawn("box a \"A\"\nbox b \"B\"\na -> b");
        assert!(out.contains('│'), "a run down the page: {out}");
        assert!(out.contains('v'), "and a head where it arrives: {out}");
    }

    #[test]
    fn a_group_is_ruled_apart_from_the_nodes_it_holds() {
        let out = drawn("box a \"A\"\nbox b \"B\"\na -> b\ngroup pair \"Pair\" { a b }");
        assert!(out.contains('·'), "{out}");
    }

    #[test]
    fn nothing_is_drawn_past_the_page() {
        let out = drawn("box a \"A\"\nbox b \"B\"\na -> a\na -> b");
        let width = out.lines().map(|line| line.chars().count()).max().unwrap_or(0);
        assert!(width <= 40, "a two-node diagram fits a terminal: {width}");
    }

    #[test]
    fn emitting_twice_gives_the_same_bytes() {
        assert_eq!(drawn("a -> b -> c"), drawn("a -> b -> c"));
    }
}
