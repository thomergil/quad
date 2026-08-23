//! The syntax tree, shaped like section 5: a grid, a diagram block, then items in source order.

use crate::lexer::{Arrow, Comment};
use crate::span::Span;

/// A name as it was written, with where it was written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

/// A label: one or more quoted strings, each of them a line (section 5.3).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Label {
    pub lines: Vec<String>,
    pub span: Span,
}

/// The shapes a kind may take (section 5.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Shape {
    Box,
    Choice,
    End,
    Io,
    Mark,
    Note,
}

impl Shape {
    pub fn from_keyword(word: &str) -> Option<Shape> {
        Some(match word {
            "box" => Shape::Box,
            "choice" => Shape::Choice,
            "end" => Shape::End,
            "io" => Shape::Io,
            "mark" => Shape::Mark,
            "note" => Shape::Note,
            _ => return None,
        })
    }

    /// The fraction of the cell, in hundredths, that this shape's inscribed rectangle offers.
    ///
    /// A diamond holds about half a box's text, so section 4.2 has it promote sooner.
    pub fn inscribed_width_percent(self) -> i32 {
        match self {
            Shape::Box => 100,
            Shape::Note => 96,
            Shape::End => 84,
            Shape::Io => 80,
            Shape::Choice => 52,
            Shape::Mark => 50,
        }
    }

    /// The distance below the cell's center this shape's label block sits, in hundredths of the cell
    /// height.
    ///
    /// A shape holds its widest rectangle about the center and wants nothing here. A triangle
    /// does not: its apex is at the top, so the rectangle `inscribed_width_percent` describes is
    /// in the lower half, and a block centered on the cell puts the topmost glyphs where the
    /// triangle is narrower than the fit allowed for. Dropping the block onto the center of that
    /// lower half is what keeps a mark's label inside its own outline.
    pub fn label_drop_percent(self) -> i32 {
        match self {
            Shape::Mark => 25,
            _ => 0,
        }
    }
}

/// The grid block: the diagram's typography, and the only place a length appears.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct GridBlock {
    pub unit: Option<i32>,
    pub cell: Option<(i32, i32)>,
    pub gutter: Option<i32>,
    pub rhythm: Option<i32>,
    pub face: Option<(String, i32)>,
    pub span: Span,
}

/// The diagram block: this diagram's title and its flow.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DiagramBlock {
    pub title: Option<String>,
    pub flow: Option<FlowWord>,
    pub span: Span,
}

/// A written `flow` direction, kept with its span so a conflict can name it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FlowWord {
    pub direction: quad_geom::Direction,
    pub span: Span,
}

/// A side of a node named in an edge, so an author can send one out the way they mean.
///
/// The four words are `left` and `right` — the two sides across the flow, the pair the `side`
/// statement already uses — and `in` and `out`, the side ranks arrive from and the side
/// successors leave by. They name a side rather than a position, which is why section 5.5 lets
/// them in where an `at` or an `x` stays out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SideWord {
    pub side: quad_geom::Side,
    pub span: Span,
}

impl SideWord {
    /// The side a written word names, or `None` where the word names no side.
    pub fn from_keyword(word: &str) -> Option<quad_geom::Side> {
        Some(match word {
            "left" => quad_geom::Side::CrossStart,
            "right" => quad_geom::Side::CrossEnd,
            "in" => quad_geom::Side::Leading,
            "out" => quad_geom::Side::Trailing,
            _ => return None,
        })
    }

    /// The word for a side, which is what `quadc fmt` writes.
    pub fn word(side: quad_geom::Side) -> &'static str {
        match side {
            quad_geom::Side::CrossStart => "left",
            quad_geom::Side::CrossEnd => "right",
            quad_geom::Side::Leading => "in",
            quad_geom::Side::Trailing => "out",
        }
    }
}

/// The side of the aligned path a subtree falls on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SideChoice {
    Left,
    Right,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KindDecl {
    pub name: Name,
    pub shape: Shape,
    pub spans: Vec<i32>,
    pub span: Span,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NodeDecl {
    /// The kind named before it, or `None` for the bare-name shorthand.
    pub kind: Option<Name>,
    pub name: Name,
    pub label: Option<Label>,
    pub span: Span,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EdgeDecl {
    /// Present when the edge was declared with a name, so another statement can pick it out.
    pub name: Option<Name>,
    pub from: Name,
    /// The side the author sent this end out of, where they named one: `a.right -> b`.
    pub from_side: Option<SideWord>,
    pub to: Name,
    /// The side the author brought this end in on, where they named one: `a -> b.right`.
    pub to_side: Option<SideWord>,
    pub arrow: Arrow,
    pub label: Option<Label>,
    pub span: Span,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GroupDecl {
    pub name: Name,
    pub label: Option<Label>,
    pub flow: Option<FlowWord>,
    pub members: Vec<Name>,
    pub span: Span,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LaneDecl {
    pub name: Name,
    pub label: Option<Label>,
    pub members: Vec<Name>,
    pub span: Span,
}

/// A member of a role: a name, or an edge written out.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RoleMember {
    Named(Name),
    Edge { from: Name, to: Name, span: Span },
}

impl RoleMember {
    pub fn span(&self) -> Span {
        match self {
            RoleMember::Named(n) => n.span,
            RoleMember::Edge { span, .. } => *span,
        }
    }
}

/// The twelve intent statements of section 5.4, less `flow`, which lives in a block.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Intent {
    SameStep { members: Vec<Name>, span: Span },
    SameLine { members: Vec<Name>, span: Span },
    Order { parent: Name, successors: Vec<Name>, span: Span },
    Side { node: Name, choice: SideChoice, span: Span },
    Group(GroupDecl),
    Lane(LaneDecl),
    Covers { subject: Name, members: Vec<Name>, span: Span },
    Between { subject: Name, members: Vec<Name>, span: Span },
    Apart { first: Name, second: Name, tracks: i32, span: Span },
    Role { name: Name, members: Vec<RoleMember>, span: Span },
}

impl Intent {
    pub fn span(&self) -> Span {
        match self {
            Intent::SameStep { span, .. }
            | Intent::SameLine { span, .. }
            | Intent::Order { span, .. }
            | Intent::Side { span, .. }
            | Intent::Covers { span, .. }
            | Intent::Between { span, .. }
            | Intent::Apart { span, .. }
            | Intent::Role { span, .. } => *span,
            Intent::Group(g) => g.span,
            Intent::Lane(l) => l.span,
        }
    }

    /// The statement as a person would name it in a diagnostic.
    pub fn keyword(&self) -> &'static str {
        match self {
            Intent::SameStep { .. } => "samestep",
            Intent::SameLine { .. } => "sameline",
            Intent::Order { .. } => "order",
            Intent::Side { .. } => "side",
            Intent::Group(_) => "group",
            Intent::Lane(_) => "lane",
            Intent::Covers { .. } => "covers",
            Intent::Between { .. } => "between",
            Intent::Apart { .. } => "apart",
            Intent::Role { .. } => "role",
        }
    }
}

/// One item of the file, kept in source order because section 6.3 makes that order binding.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Item {
    Kind(KindDecl),
    Node(NodeDecl),
    Edge(EdgeDecl),
    Intent(Intent),
}

/// A parsed source file.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Ast {
    pub grid: Option<GridBlock>,
    pub diagram: Option<DiagramBlock>,
    pub items: Vec<Item>,
    /// The comments the parser skipped, in source order, so `quadc fmt` can put them back.
    pub comments: Vec<Comment>,
}

impl Ast {
    pub fn nodes(&self) -> impl Iterator<Item = &NodeDecl> {
        self.items.iter().filter_map(|i| match i {
            Item::Node(n) => Some(n),
            _ => None,
        })
    }

    pub fn edges(&self) -> impl Iterator<Item = &EdgeDecl> {
        self.items.iter().filter_map(|i| match i {
            Item::Edge(e) => Some(e),
            _ => None,
        })
    }

    pub fn intents(&self) -> impl Iterator<Item = &Intent> {
        self.items.iter().filter_map(|i| match i {
            Item::Intent(t) => Some(t),
            _ => None,
        })
    }
}
