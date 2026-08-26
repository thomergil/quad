//! Recursive descent over the token stream.
//!
//! The grammar of section 5 is small and LL(1) once names cannot be keywords, so this is a
//! plain hand-written parser: no combinator library sits between a malformed source and the
//! message it produces, which is what I8 is worth.

use crate::ast::*;
use crate::lexer::{lex_all, Arrow, Spanned, Token};
use crate::span::Span;
use quad_geom::{Direction, Points};

/// Something the source says that the grammar does not allow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub message: String,
    pub span: Span,
}

pub fn parse(source: &str) -> Result<Ast, SyntaxError> {
    let (tokens, comments) =
        lex_all(source).map_err(|e| SyntaxError { message: e.message, span: e.span })?;
    let mut ast =
        Parser { tokens, at: 0, end: Span::new(source.len(), source.len()) }.file()?;
    ast.comments = comments;
    Ok(ast)
}

struct Parser {
    tokens: Vec<Spanned>,
    at: usize,
    end: Span,
}

impl Parser {
    // ---------------------------------------------------------------- token handling

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at).map(|s| &s.token)
    }

    fn peek_at(&self, ahead: usize) -> Option<&Token> {
        self.tokens.get(self.at + ahead).map(|s| &s.token)
    }

    fn span(&self) -> Span {
        self.tokens.get(self.at).map_or(self.end, |s| s.span)
    }

    fn previous_span(&self) -> Span {
        self.tokens.get(self.at.saturating_sub(1)).map_or(self.end, |s| s.span)
    }

    fn error<T>(&self, wanted: &str) -> Result<T, SyntaxError> {
        let found = match self.peek() {
            Some(token) => format!("found {token}"),
            None => "the file ends".to_string(),
        };
        Err(SyntaxError { message: format!("expected {wanted}, but {found}"), span: self.span() })
    }

    fn eat_keyword(&mut self, word: &str) -> bool {
        if matches!(self.peek(), Some(Token::Keyword(w)) if w == word) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn eat(&mut self, token: &Token) -> bool {
        if self.peek() == Some(token) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: Token, wanted: &str) -> Result<Span, SyntaxError> {
        if self.peek() == Some(&token) {
            let span = self.span();
            self.at += 1;
            Ok(span)
        } else {
            self.error(wanted)
        }
    }

    fn keyword(&self) -> Option<&str> {
        match self.peek() {
            Some(Token::Keyword(w)) => Some(w.as_str()),
            _ => None,
        }
    }

    // ---------------------------------------------------------------- leaves

    fn name(&mut self) -> Result<Name, SyntaxError> {
        match self.peek().cloned() {
            Some(Token::Ident(text)) => {
                let span = self.span();
                self.at += 1;
                Ok(Name { text, span })
            }
            Some(Token::Keyword(word)) => Err(SyntaxError {
                message: format!("`{word}` is a reserved word, so it cannot be used as a name"),
                span: self.span(),
            }),
            _ => self.error("a name"),
        }
    }

    /// Reads names until something that is not one. A statement therefore ends at the next
    /// keyword, and may be wrapped across as many lines as reads well.
    fn name_list(&mut self, wanted: &str) -> Result<Vec<Name>, SyntaxError> {
        if !matches!(self.peek(), Some(Token::Ident(_))) {
            // Defer to `name`, whose message tells a reserved word from a missing one.
            return match self.peek() {
                Some(Token::Keyword(_)) => self.name().map(|n| vec![n]),
                _ => self.error(wanted),
            };
        }
        let mut names = Vec::new();
        while matches!(self.peek(), Some(Token::Ident(_))) {
            names.push(self.name()?);
        }
        Ok(names)
    }

    /// One or more adjacent quoted strings, each of them a line of the label.
    fn label(&mut self) -> Option<Label> {
        let mut lines = Vec::new();
        let mut span: Option<Span> = None;
        while let Some(Token::Text(line)) = self.peek().cloned() {
            span = Some(span.map_or(self.span(), |s| s.to(self.span())));
            lines.push(line);
            self.at += 1;
        }
        span.map(|span| Label { lines, span })
    }

    fn integer(&mut self, wanted: &str) -> Result<i32, SyntaxError> {
        match self.peek() {
            Some(&Token::Int(value)) => {
                self.at += 1;
                Ok(value)
            }
            _ => self.error(wanted),
        }
    }

    fn direction(&mut self) -> Result<FlowWord, SyntaxError> {
        let span = self.span();
        let direction = match self.keyword() {
            Some("down") => Direction::Down,
            Some("right") => Direction::Right,
            Some("up") => Direction::Up,
            Some("left") => Direction::Left,
            _ => return self.error("`down`, `right`, `up` or `left`"),
        };
        self.at += 1;
        Ok(FlowWord { direction, span })
    }

    fn arrow(&mut self) -> Option<Arrow> {
        match self.peek() {
            Some(&Token::Arrow(arrow)) => {
                self.at += 1;
                Some(arrow)
            }
            _ => None,
        }
    }

    // ---------------------------------------------------------------- the file

    fn file(mut self) -> Result<Ast, SyntaxError> {
        let mut ast = Ast::default();
        if self.keyword() == Some("grid") {
            ast.grid = Some(self.grid_block()?);
        }
        if self.keyword() == Some("diagram") {
            ast.diagram = Some(self.diagram_block()?);
        }
        while self.peek().is_some() {
            if let Some(word @ ("grid" | "diagram")) = self.keyword() {
                return Err(SyntaxError {
                    message: format!(
                        "the `{word}` block belongs once, at the top of the file, before any \
                         declaration"
                    ),
                    span: self.span(),
                });
            }
            let item = self.item()?;
            ast.items.extend(item);
        }
        Ok(ast)
    }

    fn grid_block(&mut self) -> Result<GridBlock, SyntaxError> {
        let open = self.span();
        self.at += 1;
        self.expect(Token::OpenBrace, "`{` to open the grid block")?;
        let mut grid = GridBlock::default();
        while !self.eat(&Token::CloseBrace) {
            match self.keyword() {
                Some("unit") => {
                    self.at += 1;
                    grid.unit = Some(self.length()?);
                }
                Some("cell") => {
                    self.at += 1;
                    let width = self.integer("the cell width in units")?;
                    if !matches!(self.peek(), Some(Token::Ident(x)) if x == "x") {
                        return self.error("`x` between the cell's width and height");
                    }
                    self.at += 1;
                    grid.cell = Some((width, self.integer("the cell height in units")?));
                }
                Some("gutter") => {
                    self.at += 1;
                    grid.gutter = Some(self.integer("the gutter in units")?);
                }
                Some("rhythm") => {
                    self.at += 1;
                    grid.rhythm = Some(self.integer("the rhythm in units")?);
                }
                Some("face") => {
                    self.at += 1;
                    let family = match self.peek().cloned() {
                        Some(Token::Text(family)) => {
                            self.at += 1;
                            family
                        }
                        _ => return self.error("a quoted font family"),
                    };
                    grid.face = Some((family, self.length()?));
                }
                _ => {
                    return self
                        .error("`unit`, `cell`, `gutter`, `rhythm` or `face`, or `}` to close")
                }
            }
            self.eat(&Token::Semicolon);
        }
        grid.span = open.to(self.previous_span());
        Ok(grid)
    }

    /// A length, held to the range a diagram can be drawn with.
    ///
    /// A grid unit of nothing is a division by zero in every stage downstream, and a type size of
    /// a thousand points overflows the products shaping and the head band take, so both are
    /// refused here where the span still points at what the file wrote.
    fn length(&mut self) -> Result<i32, SyntaxError> {
        match self.peek() {
            Some(&Token::Length(value)) if Points(value).is_drawable() => {
                self.at += 1;
                Ok(value)
            }
            Some(&Token::Length(_)) => self.error(&format!(
                "a length a diagram can be drawn with, between `0.001pt` and `{}pt`",
                Points::LONGEST.to_pt_string()
            )),
            _ => self.error("a length, such as `8pt`"),
        }
    }

    fn diagram_block(&mut self) -> Result<DiagramBlock, SyntaxError> {
        let open = self.span();
        self.at += 1;
        let mut block = DiagramBlock { title: None, flow: None, span: open };
        if let Some(Token::Text(title)) = self.peek().cloned() {
            self.at += 1;
            block.title = Some(title);
        }
        // Braces that hold nothing say nothing, so a diagram that only names itself leaves them
        // off. `fmt` already writes it that way, so demanding them here made a formatted file
        // one the parser refused.
        if !matches!(self.peek(), Some(Token::OpenBrace)) {
            if block.title.is_none() {
                return self.error("a title, or `{` to open the diagram block");
            }
            block.span = open.to(self.previous_span());
            return Ok(block);
        }
        self.expect(Token::OpenBrace, "`{` to open the diagram block")?;
        while !self.eat(&Token::CloseBrace) {
            if self.eat_keyword("flow") {
                block.flow = Some(self.direction()?);
                self.eat(&Token::Semicolon);
            } else {
                return self.error("`flow`, or `}` to close the diagram block");
            }
        }
        block.span = open.to(self.previous_span());
        Ok(block)
    }

    /// One statement. An edge chain yields several items, so this returns a list.
    fn item(&mut self) -> Result<Vec<Item>, SyntaxError> {
        if let Some(word) = self.keyword() {
            if let Some(shape) = Shape::from_keyword(word) {
                return Ok(vec![Item::Node(self.node_decl(Some(shape))?)]);
            }
            return match word {
                "kind" => Ok(vec![Item::Kind(self.kind_decl()?)]),
                "edge" => Ok(vec![Item::Edge(self.named_edge()?)]),
                "samestep" | "sameline" | "order" | "side" | "group" | "lane" | "covers"
                | "between" | "apart" | "role" => Ok(vec![Item::Intent(self.intent()?)]),
                "flow" => Err(SyntaxError {
                    message: "`flow` belongs in a `diagram` or `group` block".into(),
                    span: self.span(),
                }),
                _ => self.error("a declaration or an intent statement"),
            };
        }
        if matches!(self.peek(), Some(Token::Ident(_))) {
            if matches!(self.peek_at(1), Some(Token::Arrow(_)) | Some(Token::Dot)) {
                return Ok(self.edge_chain()?.into_iter().map(Item::Edge).collect());
            }
            return Ok(vec![Item::Node(self.node_decl(None)?)]);
        }
        self.error("a declaration or an intent statement")
    }

    fn kind_decl(&mut self) -> Result<KindDecl, SyntaxError> {
        let open = self.span();
        self.at += 1;
        let name = self.name()?;
        let shape_span = self.span();
        let Some(shape) = self.keyword().and_then(Shape::from_keyword) else {
            return self.error("a shape: `box`, `choice`, `end`, `io`, `mark` or `note`");
        };
        self.at += 1;
        let _ = shape_span;
        if !self.eat_keyword("spans") {
            return self.error("`spans`");
        }
        self.expect(Token::OpenBracket, "`[` to open the span list")?;
        let mut spans = vec![self.integer("a track count")?];
        while self.eat(&Token::Comma) {
            spans.push(self.integer("a track count")?);
        }
        self.expect(Token::CloseBracket, "`]` to close the span list")?;
        Ok(KindDecl { name, shape, spans, span: open.to(self.previous_span()) })
    }

    /// A node declaration.
    ///
    /// A shape keyword names the kind outright. A kind declared by name is only distinguishable
    /// from two bare names by the label that follows it, so the kind-name form requires one:
    /// `stage build "Build"` declares a node, while `alpha beta` declares two.
    fn node_decl(&mut self, shape: Option<Shape>) -> Result<NodeDecl, SyntaxError> {
        let open = self.span();
        let named_kind = matches!(self.peek_at(1), Some(Token::Ident(_)))
            && matches!(self.peek_at(2), Some(Token::Text(_)));
        let kind = match self.peek().cloned() {
            Some(Token::Keyword(word)) if shape.is_some() => {
                self.at += 1;
                Some(Name { text: word, span: open })
            }
            Some(Token::Ident(_)) if named_kind => Some(self.name()?),
            _ => None,
        };
        let name = self.name()?;
        let label = self.label();
        Ok(NodeDecl { kind, name, label, span: open.to(self.previous_span()) })
    }

    fn named_edge(&mut self) -> Result<EdgeDecl, SyntaxError> {
        let open = self.span();
        self.at += 1;
        let name = self.name()?;
        let (from, from_side) = self.edge_end()?;
        let Some(arrow) = self.arrow() else {
            return self.error("an arrow");
        };
        let (to, to_side) = self.edge_end()?;
        let label = self.label();
        Ok(EdgeDecl {
            name: Some(name),
            from,
            from_side,
            to,
            to_side,
            arrow,
            label,
            span: open.to(self.previous_span()),
        })
    }

    /// One end of an edge: a name, and the side the author sent it out of where they named one.
    fn edge_end(&mut self) -> Result<(Name, Option<SideWord>), SyntaxError> {
        let name = self.name()?;
        if !self.eat(&Token::Dot) {
            return Ok((name, None));
        }
        let span = self.span();
        let Some(side) = self.keyword().and_then(SideWord::from_keyword) else {
            return self.error("a side: `left`, `right`, `in` or `out`");
        };
        self.at += 1;
        Ok((name, Some(SideWord { side, span })))
    }

    fn edge_chain(&mut self) -> Result<Vec<EdgeDecl>, SyntaxError> {
        let open = self.span();
        let (mut previous, mut previous_side) = self.edge_end()?;
        let mut edges = Vec::new();
        while let Some(arrow) = self.arrow() {
            let (next, next_side) = self.edge_end()?;
            edges.push(EdgeDecl {
                name: None,
                from: previous,
                from_side: previous_side,
                to: next.clone(),
                to_side: next_side,
                arrow,
                label: None,
                span: open.to(self.previous_span()),
            });
            // A side named in the middle of a chain says how the edge before it arrived; the one
            // after it leaves by the side facing where it is going, like any unnamed end.
            (previous, previous_side) = (next, None);
        }
        if self.eat(&Token::Colon) {
            let label = self.edge_label()?;
            if edges.len() > 1 {
                return Err(SyntaxError {
                    message: "a label belongs to one edge; write this edge on a line of its own"
                        .into(),
                    span: open.to(self.previous_span()),
                });
            }
            edges[0].label = Some(label);
            edges[0].span = open.to(self.previous_span());
        }
        Ok(edges)
    }

    /// An edge label, written either bare or quoted.
    fn edge_label(&mut self) -> Result<Label, SyntaxError> {
        if let Some(label) = self.label() {
            return Ok(label);
        }
        match self.peek().cloned() {
            Some(Token::Ident(word)) => {
                let span = self.span();
                self.at += 1;
                Ok(Label { lines: vec![word], span })
            }
            _ => self.error("a label"),
        }
    }

    // ---------------------------------------------------------------- intent

    fn intent(&mut self) -> Result<Intent, SyntaxError> {
        let open = self.span();
        let word = self.keyword().expect("caller checked").to_string();
        self.at += 1;
        let intent = match word.as_str() {
            "samestep" => Intent::SameStep {
                members: self.name_list("the boxes sharing a step")?,
                span: open,
            },
            "sameline" => Intent::SameLine {
                members: self.name_list("the boxes sharing a line")?,
                span: open,
            },
            "order" => {
                let parent = self.name()?;
                self.expect(Token::Colon, "`:` after the parent")?;
                Intent::Order {
                    parent,
                    successors: self.name_list("the successors, in order")?,
                    span: open,
                }
            }
            "side" => {
                let node = self.name()?;
                let choice = match self.keyword() {
                    Some("left") => SideChoice::Left,
                    Some("right") => SideChoice::Right,
                    _ => return self.error("`left` or `right`"),
                };
                self.at += 1;
                Intent::Side { node, choice, span: open }
            }
            "covers" => {
                let subject = self.name()?;
                self.expect(Token::Colon, "`:` after the covering node")?;
                Intent::Covers {
                    subject,
                    members: self.name_list("the nodes it covers")?,
                    span: open,
                }
            }
            // `between` is a preposition, so the names it governs come first and the box being
            // placed follows the colon: `between pa pb: ingest` is read the way it is meant.
            // The other two statements taking a colon are verbs — `covers x: a b` and
            // `order p: a b` — and those read correctly with the subject in front.
            "between" => {
                let members = self.name_list("the nodes it sits between")?;
                self.expect(Token::Colon, "`:` before the node being placed")?;
                Intent::Between { subject: self.name()?, members, span: open }
            }
            "apart" => {
                let first = self.name()?;
                let second = self.name()?;
                self.expect(Token::Colon, "`:` before the track count")?;
                let tracks = self.integer("a whole number of lines")?;
                if !self.eat_keyword("lines") {
                    return self.error("`lines`, the unit `apart` is measured in");
                }
                Intent::Apart { first, second, tracks, span: open }
            }
            "group" => Intent::Group(self.group_decl(open)?),
            "lane" => Intent::Lane(self.lane_decl(open)?),
            "role" => self.role_decl(open)?,
            other => unreachable!("`{other}` is not an intent statement"),
        };
        Ok(self.with_span(intent, open))
    }

    fn with_span(&self, intent: Intent, open: Span) -> Intent {
        let full = open.to(self.previous_span());
        match intent {
            Intent::SameStep { members, .. } => Intent::SameStep { members, span: full },
            Intent::SameLine { members, .. } => Intent::SameLine { members, span: full },
            Intent::Order { parent, successors, .. } => {
                Intent::Order { parent, successors, span: full }
            }
            Intent::Side { node, choice, .. } => Intent::Side { node, choice, span: full },
            Intent::Covers { subject, members, .. } => {
                Intent::Covers { subject, members, span: full }
            }
            Intent::Between { subject, members, .. } => {
                Intent::Between { subject, members, span: full }
            }
            Intent::Apart { first, second, tracks, .. } => {
                Intent::Apart { first, second, tracks, span: full }
            }
            other => other,
        }
    }

    fn group_decl(&mut self, open: Span) -> Result<GroupDecl, SyntaxError> {
        let name = self.name()?;
        let label = self.label();
        self.expect(Token::OpenBrace, "`{` to open the group")?;
        let mut flow = None;
        let mut members = Vec::new();
        while !self.eat(&Token::CloseBrace) {
            if self.eat_keyword("flow") {
                flow = Some(self.direction()?);
            } else if matches!(self.peek(), Some(Token::Ident(_))) {
                members.push(self.name()?);
            } else {
                return self.error("a member name, `flow`, or `}` to close the group");
            }
            self.eat(&Token::Semicolon);
        }
        Ok(GroupDecl { name, label, flow, members, span: open.to(self.previous_span()) })
    }

    fn lane_decl(&mut self, open: Span) -> Result<LaneDecl, SyntaxError> {
        let name = self.name()?;
        let label = self.label();
        self.expect(Token::OpenBrace, "`{` to open the lane")?;
        let mut members = Vec::new();
        while !self.eat(&Token::CloseBrace) {
            if matches!(self.peek(), Some(Token::Ident(_))) {
                members.push(self.name()?);
            } else {
                return self.error("a member name, or `}` to close the lane");
            }
            self.eat(&Token::Semicolon);
        }
        Ok(LaneDecl { name, label, members, span: open.to(self.previous_span()) })
    }

    fn role_decl(&mut self, open: Span) -> Result<Intent, SyntaxError> {
        let name = self.name()?;
        self.expect(Token::OpenBrace, "`{` to open the role")?;
        let mut members = Vec::new();
        while !self.eat(&Token::CloseBrace) {
            let first = self.name()?;
            if self.arrow().is_some() {
                let to = self.name()?;
                members.push(RoleMember::Edge {
                    span: first.span.to(to.span),
                    from: first,
                    to,
                });
            } else {
                members.push(RoleMember::Named(first));
            }
            if !self.eat(&Token::Comma) {
                self.expect(Token::CloseBrace, "`,` between members, or `}` to close the role")?;
                break;
            }
        }
        Ok(Intent::Role { name, members, span: open.to(self.previous_span()) })
    }
}
