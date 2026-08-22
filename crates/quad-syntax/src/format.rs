//! Canonical source formatting (section 5.6).
//!
//! Two rules decide everything here. The graph keeps the order it was written in, because
//! section 6.3 makes that order the layout hint and reordering it would redraw the diagram. The
//! intent section is sorted, by keyword and then by the order the author wrote them, which moves
//! statements about one thing together without moving any of them past another of its own kind.

use crate::ast::{
    Ast, DiagramBlock, EdgeDecl, GridBlock, GroupDecl, Intent, Item, KindDecl, Label, LaneDecl,
    Name, NodeDecl, RoleMember, SideChoice, SideWord,
};
use crate::lexer::Comment;
use crate::span::Span;

/// The intent statements in the order `fmt` writes them.
const KEYWORD_ORDER: [&str; 10] = [
    "samestep", "sameline", "order", "side", "between", "apart", "covers", "group", "lane",
    "role",
];

/// Rewrites a parsed file in its canonical form.
pub fn format(ast: &Ast) -> String {
    let mut out = Writer { comments: ast.comments.clone(), written: 0, out: String::new() };

    if let Some(grid) = &ast.grid {
        out.comments_before(grid.span);
        out.block(&grid_block(grid));
    }
    if let Some(diagram) = &ast.diagram {
        out.comments_before(diagram.span);
        out.block(&diagram_block(diagram));
    }

    let graph: Vec<&Item> =
        ast.items.iter().filter(|item| !matches!(item, Item::Intent(_))).collect();
    let column = graph
        .iter()
        .filter_map(|item| match item {
            Item::Edge(edge) => Some(edge_head(edge).chars().count()),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    for item in graph {
        out.comments_before(item_span(item));
        match item {
            Item::Kind(kind) => out.line(&kind_decl(kind)),
            Item::Node(node) => out.line(&node_decl(node)),
            Item::Edge(edge) => out.line(&edge_decl(edge, column)),
            Item::Intent(_) => unreachable!("filtered above"),
        }
    }

    let mut intent: Vec<&Intent> = ast
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Intent(intent) => Some(intent),
            _ => None,
        })
        .collect();
    intent.sort_by_key(|statement| {
        KEYWORD_ORDER.iter().position(|word| *word == statement.keyword()).unwrap_or(usize::MAX)
    });
    if !intent.is_empty() {
        out.blank();
    }
    for statement in intent {
        out.comments_before(statement.span());
        out.line(&intent_statement(statement));
    }

    out.remaining_comments();
    out.out
}

/// Writes lines, putting each comment back before the statement it was written above.
struct Writer {
    comments: Vec<Comment>,
    written: usize,
    out: String,
}

impl Writer {
    fn comments_before(&mut self, span: Span) {
        while self.written < self.comments.len()
            && self.comments[self.written].span.start < span.start
        {
            let text = self.comments[self.written].text.clone();
            self.written += 1;
            self.out.push_str(&text);
            self.out.push('\n');
        }
    }

    fn remaining_comments(&mut self) {
        while self.written < self.comments.len() {
            let text = self.comments[self.written].text.clone();
            self.written += 1;
            self.out.push_str(&text);
            self.out.push('\n');
        }
    }

    fn line(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push('\n');
    }

    fn block(&mut self, text: &str) {
        self.line(text);
        self.blank();
    }

    /// One blank line, and never two, so formatting twice gives the same file.
    fn blank(&mut self) {
        if !self.out.is_empty() && !self.out.ends_with("\n\n") {
            self.out.push('\n');
        }
    }
}

fn item_span(item: &Item) -> Span {
    match item {
        Item::Kind(kind) => kind.span,
        Item::Node(node) => node.span,
        Item::Edge(edge) => edge.span,
        Item::Intent(intent) => intent.span(),
    }
}

fn grid_block(grid: &GridBlock) -> String {
    let mut parts = Vec::new();
    if let Some(unit) = grid.unit {
        parts.push(format!("unit {}pt", thousandths(unit)));
    }
    if let Some((width, height)) = grid.cell {
        parts.push(format!("cell {width} x {height}"));
    }
    if let Some(gutter) = grid.gutter {
        parts.push(format!("gutter {gutter}"));
    }
    if let Some(rhythm) = grid.rhythm {
        parts.push(format!("rhythm {rhythm}"));
    }
    if let Some((family, size)) = &grid.face {
        parts.push(format!("face \"{}\" {}pt", escape(family), thousandths(*size)));
    }
    format!("grid {{ {} }}", parts.join("; "))
}

fn diagram_block(diagram: &DiagramBlock) -> String {
    let title = diagram
        .title
        .as_ref()
        .map_or(String::new(), |title| format!("\"{}\" ", escape(title)));
    let flow = diagram
        .flow
        .map_or(String::new(), |flow| format!("{{ flow {} }}", direction(flow.direction)));
    format!("diagram {title}{flow}").trim_end().to_string()
}

fn kind_decl(kind: &KindDecl) -> String {
    let spans: Vec<String> = kind.spans.iter().map(i32::to_string).collect();
    format!(
        "kind {} {} spans [{}]",
        kind.name.text,
        shape_word(kind.shape),
        spans.join(", ")
    )
}

fn node_decl(node: &NodeDecl) -> String {
    let kind = node.kind.as_ref().map_or(String::new(), |kind| format!("{} ", kind.text));
    let label = node.label.as_ref().map_or(String::new(), |label| format!(" {}", quoted(label)));
    format!("{kind}{}{label}", node.name.text)
}

/// Everything before an edge's label, which is what the arrows are aligned on.
fn edge_head(edge: &EdgeDecl) -> String {
    let name = edge.name.as_ref().map_or(String::new(), |name| format!("edge {} ", name.text));
    format!(
        "{name}{} {} {}",
        end(&edge.from, edge.from_side),
        edge.arrow,
        end(&edge.to, edge.to_side)
    )
}

fn edge_decl(edge: &EdgeDecl, column: usize) -> String {
    let head = edge_head(edge);
    let Some(label) = &edge.label else { return head };
    let pad = " ".repeat(column.saturating_sub(head.chars().count()));
    // A named edge carries its label straight after the target; only an unnamed one takes a
    // colon, because there the colon is what tells the label from another statement.
    let colon = if edge.name.is_some() { "" } else { ": " };
    format!("{head}{pad} {colon}{}", quoted(label))
}

fn end(name: &Name, side: Option<SideWord>) -> String {
    match side {
        Some(side) => format!("{}.{}", name.text, SideWord::word(side.side)),
        None => name.text.clone(),
    }
}

fn intent_statement(intent: &Intent) -> String {
    match intent {
        Intent::SameStep { members, .. } => format!("samestep {}", names(members)),
        Intent::SameLine { members, .. } => format!("sameline {}", names(members)),
        Intent::Order { parent, successors, .. } => {
            format!("order {}: {}", parent.text, names(successors))
        }
        Intent::Side { node, choice, .. } => format!(
            "side {} {}",
            node.text,
            match choice {
                SideChoice::Left => "left",
                SideChoice::Right => "right",
            }
        ),
        Intent::Group(group) => group_decl(group),
        Intent::Lane(lane) => lane_decl(lane),
        Intent::Covers { subject, members, .. } => {
            format!("covers {}: {}", subject.text, names(members))
        }
        Intent::Between { subject, members, .. } => {
            format!("between {}: {}", names(members), subject.text)
        }
        Intent::Apart { first, second, tracks, .. } => {
            format!("apart {} {}: {tracks} tracks", first.text, second.text)
        }
        Intent::Role { name, members, .. } => {
            let members: Vec<String> = members
                .iter()
                .map(|member| match member {
                    RoleMember::Named(name) => name.text.clone(),
                    RoleMember::Edge { from, to, .. } => format!("{} -> {}", from.text, to.text),
                })
                .collect();
            format!("role {} {{ {} }}", name.text, members.join(", "))
        }
    }
}

fn group_decl(group: &GroupDecl) -> String {
    let label = group.label.as_ref().map_or(String::new(), |label| format!(" {}", quoted(label)));
    let flow = group
        .flow
        .map_or(String::new(), |flow| format!("flow {}; ", direction(flow.direction)));
    format!("group {}{label} {{ {flow}{} }}", group.name.text, names(&group.members))
}

fn lane_decl(lane: &LaneDecl) -> String {
    let label = lane.label.as_ref().map_or(String::new(), |label| format!(" {}", quoted(label)));
    format!("lane {}{label} {{ {} }}", lane.name.text, names(&lane.members))
}

fn names(members: &[Name]) -> String {
    members.iter().map(|name| name.text.clone()).collect::<Vec<_>>().join(" ")
}

fn quoted(label: &Label) -> String {
    label.lines.iter().map(|line| format!("\"{}\"", escape(line))).collect::<Vec<_>>().join(" ")
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

/// A length written back the way it was read: `8pt` rather than 8000 thousandths.
fn thousandths(value: i32) -> String {
    quad_geom::Points(value).to_pt_string()
}

fn shape_word(shape: crate::ast::Shape) -> &'static str {
    use crate::ast::Shape;
    match shape {
        Shape::Box => "box",
        Shape::Choice => "choice",
        Shape::End => "end",
        Shape::Io => "io",
        Shape::Mark => "mark",
        Shape::Note => "note",
    }
}

fn direction(direction: quad_geom::Direction) -> &'static str {
    use quad_geom::Direction;
    match direction {
        Direction::Down => "down",
        Direction::Right => "right",
        Direction::Up => "up",
        Direction::Left => "left",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    fn formatted(source: &str) -> String {
        format(&parse(source).expect("parses"))
    }

    #[test]
    fn a_named_edge_keeps_its_label_written_without_a_colon() {
        let out = formatted("box a\nbox b\nedge slow a -> b \"Slow\"");
        assert!(out.contains("edge slow a -> b \"Slow\""), "{out}");
        assert_eq!(formatted(&out), out);
    }

    #[test]
    fn arrows_line_up_in_a_column() {
        let out = formatted("box alpha\nbox b\nalpha -> b : yes\nb -> alpha : no");
        let columns: Vec<usize> =
            out.lines().filter(|l| l.contains(':')).map(|l| l.find(':').unwrap_or(0)).collect();
        assert_eq!(columns.len(), 2);
        assert_eq!(columns[0], columns[1], "{out}");
    }

    #[test]
    fn the_intent_section_is_sorted_and_the_graph_is_not() {
        let out = formatted("box a\nbox b\nrole error { a }\nb -> a\nsameline a b");
        let lines: Vec<&str> = out.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(lines, ["box a", "box b", "b -> a", "sameline a b", "role error { a }"]);
    }

    #[test]
    fn a_comment_stays_above_the_statement_it_was_written_above() {
        let out = formatted("# title: A\nbox a\n# why\nsameline a a");
        assert!(out.starts_with("# title: A\nbox a"), "{out}");
        assert!(out.contains("# why\nsameline a a"), "{out}");
    }

    #[test]
    fn formatting_twice_changes_nothing() {
        let source = "grid { unit 8pt }\ndiagram \"T\" { flow right }\nbox a \"A\"\na -> a\n";
        let once = formatted(source);
        assert_eq!(formatted(&once), once, "{once}");
    }

    #[test]
    fn a_side_written_on_an_edge_survives_the_round_trip() {
        assert!(formatted("box a\nbox b\na.right -> b.left").contains("a.right -> b.left"));
    }

    #[test]
    fn a_quoted_label_keeps_its_escapes() {
        let out = formatted(r#"box a "say \"hi\"""#);
        assert!(out.contains(r#""say \"hi\"""#), "{out}");
        assert_eq!(formatted(&out), out);
    }

    #[test]
    fn a_grid_block_is_written_with_its_lengths() {
        let out = formatted("grid { unit 8pt; cell 24 x 8; gutter 3; rhythm 4 }\nbox a");
        assert!(out.contains("unit 8pt"), "{out}");
        assert!(out.contains("cell 24 x 8"), "{out}");
    }
}
