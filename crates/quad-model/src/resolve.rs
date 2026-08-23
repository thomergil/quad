//! Binds every name and sorts the intent by the stage that will consume it.
//!
//! Everything a conflict can be found from without geometry is found here, which is what keeps
//! the layout stages free of name handling.

use crate::conflict::{Conflict, ConflictKind};
use crate::document::*;
use indexmap::IndexMap;
use quad_geom::{Direction, Flow};
use quad_syntax::{Ast, Intent, Item, Name, RoleMember, Shape, Span};

/// The thing a name refers to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Symbol {
    Kind(KindId),
    Node(NodeId),
    Edge(EdgeId),
    Group(GroupId),
    Lane(LaneId),
    Role,
}

/// The column spans a built-in kind may take when nothing says otherwise (section 4.2).
const DEFAULT_SPANS: [i32; 2] = [1, 2];

pub fn resolve(ast: &Ast) -> Result<Resolved, Conflict> {
    Resolver::new().run(ast)
}

struct Resolver {
    names: IndexMap<String, (Symbol, Span)>,
    kinds: Vec<Kind>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    groups: Vec<Group>,
    lanes: Vec<Lane>,
}

impl Resolver {
    fn new() -> Self {
        let kinds = [
            Shape::Box,
            Shape::Choice,
            Shape::End,
            Shape::Io,
            Shape::Mark,
            Shape::Note,
        ]
        .into_iter()
        .map(|shape| Kind {
            name: shape_keyword(shape).to_string(),
            shape,
            spans: DEFAULT_SPANS.to_vec(),
            span: Span::default(),
        })
        .collect::<Vec<_>>();

        let names = kinds
            .iter()
            .enumerate()
            .map(|(i, k)| (k.name.clone(), (Symbol::Kind(KindId(i as u32)), k.span)))
            .collect();

        Self { names, kinds, nodes: Vec::new(), edges: Vec::new(), groups: Vec::new(), lanes: Vec::new() }
    }

    fn run(mut self, ast: &Ast) -> Result<Resolved, Conflict> {
        self.declare(ast)?;
        self.declare_edge_endpoints(ast);
        self.bind_edges(ast)?;
        let constraints = self.bind_intent(ast)?;
        self.spread_lanes_into_groups();
        let roles = self.bind_roles(ast)?;
        self.check_exclusive_membership()?;
        self.check_edges_reach_a_box()?;

        Ok(Resolved { roles, document: Document {
            title: ast.diagram.as_ref().and_then(|d| d.title.clone()),
            flow: ast
                .diagram
                .as_ref()
                .and_then(|d| d.flow)
                .map_or(Flow(Direction::Down), |f| Flow(f.direction)),
            kinds: self.kinds,
            nodes: self.nodes,
            edges: self.edges,
            groups: self.groups,
            lanes: self.lanes,
            constraints,
        } })
    }

    // ---------------------------------------------------------------- declarations

    fn claim(&mut self, name: &Name, symbol: Symbol) -> Result<(), Conflict> {
        if let Some((_, first)) = self.names.get(&name.text) {
            return Err(Conflict::new(
                ConflictKind::DeclaredTwice { name: name.text.clone() },
                *first,
                name.span,
            ));
        }
        self.names.insert(name.text.clone(), (symbol, name.span));
        Ok(())
    }

    fn look_up(&self, name: &Name) -> Result<Symbol, Conflict> {
        self.names.get(&name.text).map(|(s, _)| *s).ok_or_else(|| {
            Conflict::new(
                ConflictKind::UnknownName { name: name.text.clone() },
                name.span,
                name.span,
            )
        })
    }

    /// The kind of thing a name was declared as, for a message that says why it cannot be used here.
    fn what(symbol: Symbol) -> &'static str {
        match symbol {
            Symbol::Node(_) => "a node",
            Symbol::Group(_) => "a group",
            Symbol::Lane(_) => "a lane",
            Symbol::Edge(_) => "an edge",
            Symbol::Kind(_) => "a kind",
            Symbol::Role => "a role",
        }
    }

    /// The node a statement names, refusing a name that is something else.
    ///
    /// A group, an edge or a kind is a name the file declares, so reporting it as unknown told
    /// the author to look for a typo in a name they had spelled right.
    fn node_id(&self, name: &Name) -> Result<NodeId, Conflict> {
        let (symbol, declared) = self.declaration(name)?;
        match symbol {
            Symbol::Node(id) => Ok(id),
            other => Err(Conflict::new(
                ConflictKind::NotANode { name: name.text.clone(), is: Self::what(other) },
                declared,
                name.span,
            )),
        }
    }

    fn member(&self, name: &Name) -> Result<Member, Conflict> {
        let (symbol, declared) = self.declaration(name)?;
        match symbol {
            Symbol::Node(id) => Ok(Member::Node(id)),
            Symbol::Group(id) => Ok(Member::Group(id)),
            other => Err(Conflict::new(
                ConflictKind::NotANode { name: name.text.clone(), is: Self::what(other) },
                declared,
                name.span,
            )),
        }
    }

    /// The symbol a name was declared as, and where.
    fn declaration(&self, name: &Name) -> Result<(Symbol, Span), Conflict> {
        self.names.get(&name.text).copied().ok_or_else(|| {
            Conflict::new(
                ConflictKind::UnknownName { name: name.text.clone() },
                name.span,
                name.span,
            )
        })
    }

    fn declare(&mut self, ast: &Ast) -> Result<(), Conflict> {
        let mut declared_edges = 0u32;
        for item in &ast.items {
            match item {
                Item::Kind(decl) => {
                    let ascending = decl.spans.windows(2).all(|w| w[0] < w[1]);
                    if decl.spans.is_empty() || !ascending || decl.spans[0] < 1 {
                        return Err(Conflict::new(
                            ConflictKind::SpansNotAscending { kind: decl.name.text.clone() },
                            decl.span,
                            decl.span,
                        ));
                    }
                    let id = KindId(self.kinds.len() as u32);
                    self.claim(&decl.name, Symbol::Kind(id))?;
                    self.kinds.push(Kind {
                        name: decl.name.text.clone(),
                        shape: decl.shape,
                        spans: decl.spans.clone(),
                        span: decl.span,
                    });
                }
                Item::Node(decl) => {
                    let id = NodeId(self.nodes.len() as u32);
                    self.claim(&decl.name, Symbol::Node(id))?;
                    let kind = match &decl.kind {
                        Some(named) => match self.look_up(named)? {
                            Symbol::Kind(kind) => kind,
                            _ => {
                                return Err(Conflict::new(
                                    ConflictKind::UnknownName { name: named.text.clone() },
                                    named.span,
                                    named.span,
                                ))
                            }
                        },
                        None => KindId(0),
                    };
                    let label = decl
                        .label
                        .as_ref()
                        .map_or_else(|| vec![decl.name.text.clone()], |l| l.lines.clone());
                    self.nodes.push(Node {
                        name: decl.name.text.clone(),
                        kind,
                        label,
                        group: None,
                        lane: None,
                        span: decl.span,
                    });
                }
                Item::Edge(decl) => {
                    // Only the name is claimed here. An edge is built in `bind_edges`, once
                    // every node and group name exists, so no half-built edge is ever readable.
                    if let Some(name) = &decl.name {
                        self.claim(name, Symbol::Edge(EdgeId(declared_edges)))?;
                    }
                    declared_edges += 1;
                }
                Item::Intent(Intent::Group(decl)) => {
                    let id = GroupId(self.groups.len() as u32);
                    self.claim(&decl.name, Symbol::Group(id))?;
                    self.groups.push(Group {
                        name: decl.name.text.clone(),
                        label: decl.label.as_ref().map_or_else(Vec::new, |l| l.lines.clone()),
                        flow: decl.flow.map(|f| Flow(f.direction)),
                        members: Vec::new(),
                        parent: None,
                        lane: None,
                        span: decl.span,
                    });
                }
                Item::Intent(Intent::Lane(decl)) => {
                    let id = LaneId(self.lanes.len() as u32);
                    self.claim(&decl.name, Symbol::Lane(id))?;
                    self.lanes.push(Lane {
                        name: decl.name.text.clone(),
                        label: decl.label.as_ref().map_or_else(Vec::new, |l| l.lines.clone()),
                        members: Vec::new(),
                        span: decl.span,
                    });
                }
                Item::Intent(Intent::Role { name, .. }) => self.claim(name, Symbol::Role)?,
                Item::Intent(_) => {}
            }
        }
        Ok(())
    }

    /// Declares any edge endpoint that names nothing yet.
    ///
    /// Section 5.2: a bare name with no declaration is a `box` labelled with its own name. This
    /// runs after every explicit declaration, so a name belonging to a group declared further
    /// down the file resolves to that group rather than becoming a node.
    fn declare_edge_endpoints(&mut self, ast: &Ast) {
        for decl in ast.edges() {
            for name in [&decl.from, &decl.to] {
                if self.names.contains_key(&name.text) {
                    continue;
                }
                let id = NodeId(self.nodes.len() as u32);
                self.names.insert(name.text.clone(), (Symbol::Node(id), name.span));
                self.nodes.push(Node {
                    name: name.text.clone(),
                    kind: KindId(0),
                    label: vec![name.text.clone()],
                    group: None,
                    lane: None,
                    span: name.span,
                });
            }
        }
    }

    fn bind_edges(&mut self, ast: &Ast) -> Result<(), Conflict> {
        self.edges = ast
            .edges()
            .map(|decl| {
                let (from, to) = (self.endpoint(&decl.from)?, self.endpoint(&decl.to)?);
                // A loop leaves by one side and comes back by another facing a different way
                // (section 4.3), so two sides facing the same way is a conflict rather than a
                // shape the router has to invent a third corner for.
                if let (true, Some(out), Some(back)) = (from == to, decl.from_side, decl.to_side) {
                    if out.side.runs_across_flow() == back.side.runs_across_flow() {
                        return Err(Conflict::new(
                            ConflictKind::SelfLoopNeedsTwoSides {
                                node: decl.from.text.clone(),
                            },
                            out.span,
                            back.span,
                        ));
                    }
                }
                Ok(Edge {
                    name: decl.name.as_ref().map(|n| n.text.clone()),
                    from,
                    to,
                    from_side: decl.from_side.map(|word| word.side),
                    to_side: decl.to_side.map(|word| word.side),
                    arrow: decl.arrow,
                    label: decl.label.as_ref().map(|l| l.lines.join(" ")),
                    span: decl.span,
                })
            })
            .collect::<Result<_, Conflict>>()?;
        Ok(())
    }

    /// Refuses an edge naming a group that holds no node.
    ///
    /// An edge ends on a node, so an edge naming a group that holds none has nothing to end on.
    /// It runs after `bind_intent`, because that is where a group's members are bound.
    fn check_edges_reach_a_box(&self) -> Result<(), Conflict> {
        for edge in &self.edges {
            if let (Endpoint::Group(from), Endpoint::Group(to)) = (edge.from, edge.to) {
                if from == to {
                    let group = &self.groups[from.index()];
                    return Err(Conflict::new(
                        ConflictKind::LoopOnAGroup { group: group.name.clone() },
                        group.span,
                        edge.span,
                    ));
                }
            }
            for endpoint in [edge.from, edge.to] {
                let empty = match endpoint {
                    Endpoint::Node(_) => continue,
                    Endpoint::Group(id) => (id, self.nodes_in(id).is_empty()),
                };
                if empty.1 {
                    let group = &self.groups[empty.0.index()];
                    return Err(Conflict::new(
                        ConflictKind::EdgeNamesAnEmptyGroup { group: group.name.clone() },
                        group.span,
                        edge.span,
                    ));
                }
            }
        }
        Ok(())
    }

    fn endpoint(&self, name: &Name) -> Result<Endpoint, Conflict> {
        Ok(match self.member(name)? {
            Member::Node(id) => Endpoint::Node(id),
            Member::Group(id) => Endpoint::Group(id),
        })
    }

    // ---------------------------------------------------------------- intent

    fn bind_intent(&mut self, ast: &Ast) -> Result<Constraints, Conflict> {
        let mut constraints = Constraints::default();
        for intent in ast.intents() {
            match intent {
                Intent::SameStep { members, span } => {
                    constraints.ranks.same_step.push(Rule::new(self.node_ids(members)?, *span));
                }
                Intent::SameLine { members, span } => {
                    constraints.tracks.same_line.push(Rule::new(self.node_ids(members)?, *span));
                }
                Intent::Side { node, choice, span } => {
                    let id = self.node_id(node)?;
                    constraints.tracks.sides.push(Rule::new((id, *choice), *span));
                }
                Intent::Order { parent, successors, span } => {
                    let parent = self.node_id(parent)?;
                    let successors = self.node_ids(successors)?;
                    constraints.order.orders.push(Rule::new((parent, successors), *span));
                }
                Intent::Apart { first, second, tracks, span } => {
                    if *tracks < 1 {
                        return Err(Conflict::new(
                            ConflictKind::ApartNeedsAtLeastOneLine {
                                first: first.text.clone(),
                                second: second.text.clone(),
                            },
                            *span,
                            *span,
                        ));
                    }
                    let pair = (self.member(first)?, self.member(second)?, *tracks);
                    constraints.tracks.apart.push(Rule::new(pair, *span));
                }
                Intent::Between { subject, members, span } => {
                    let id = self.node_id(subject)?;
                    let members = self.node_ids(members)?;
                    if members.contains(&id) {
                        return Err(Conflict::new(
                            ConflictKind::BetweenNamesItsSubject { subject: subject.text.clone() },
                            *span,
                            *span,
                        ));
                    }
                    constraints.tracks.between.push(Rule::new((id, members), *span));
                }
                Intent::Covers { subject, members, span } => {
                    let id = self.node_id(subject)?;
                    let members = self.node_ids(members)?;
                    if members.contains(&id) {
                        return Err(Conflict::new(
                            ConflictKind::CoversNamesItsSubject { subject: subject.text.clone() },
                            *span,
                            *span,
                        ));
                    }
                    constraints.extents.covers.push(Rule::new((id, members), *span));
                }
                Intent::Group(decl) => {
                    let id = match self.look_up(&decl.name)? {
                        Symbol::Group(id) => id,
                        _ => unreachable!("declared as a group"),
                    };
                    let mut members = Vec::with_capacity(decl.members.len());
                    for name in &decl.members {
                        let claimed = |member: &Name| {
                            Conflict::new(
                                ConflictKind::ClaimedByTwoGroups { member: member.text.clone() },
                                member.span,
                                decl.span,
                            )
                        };
                        match self.member(name)? {
                            Member::Node(node) => {
                                if self.nodes[node.index()].group.is_some() {
                                    return Err(claimed(name));
                                }
                                self.nodes[node.index()].group = Some(id);
                                members.push(Member::Node(node));
                            }
                            Member::Group(inner) => {
                                if inner == id || self.is_inside(id, inner) {
                                    return Err(Conflict::new(
                                        ConflictKind::GroupHoldsItself {
                                            group: decl.name.text.clone(),
                                        },
                                        name.span,
                                        decl.span,
                                    ));
                                }
                                if self.groups[inner.index()].parent.is_some() {
                                    return Err(claimed(name));
                                }
                                self.groups[inner.index()].parent = Some(id);
                                members.push(Member::Group(inner));
                            }
                        }
                    }
                    self.groups[id.index()].members = members;
                }
                Intent::Lane(decl) => {
                    let members: Vec<Member> = decl
                        .members
                        .iter()
                        .map(|name| self.member(name))
                        .collect::<Result<_, _>>()?;
                    let id = match self.look_up(&decl.name)? {
                        Symbol::Lane(id) => id,
                        _ => unreachable!("declared as a lane"),
                    };
                    for member in &members {
                        match *member {
                            Member::Node(node) => self.nodes[node.index()].lane = Some(id),
                            Member::Group(group) => self.groups[group.index()].lane = Some(id),
                        }
                    }
                    self.lanes[id.index()].members = members;
                }
                Intent::Role { .. } => {}
            }
        }
        Ok(constraints)
    }

    fn node_ids(&self, names: &[Name]) -> Result<Vec<NodeId>, Conflict> {
        names.iter().map(|n| self.node_id(n)).collect()
    }

    fn bind_roles(&self, ast: &Ast) -> Result<RoleMap, Conflict> {
        let mut map = RoleMap::default();
        for intent in ast.intents() {
            let Intent::Role { name, members, span } = intent else { continue };
            let mut role =
                Role { name: name.text.clone(), nodes: Vec::new(), edges: Vec::new(), groups: Vec::new(), span: *span };
            for member in members {
                match member {
                    RoleMember::Named(named) => match self.look_up(named)? {
                        Symbol::Node(id) => role.nodes.push(id),
                        Symbol::Edge(id) => role.edges.push(id),
                        Symbol::Group(id) => role.groups.push(id),
                        _ => {
                            return Err(Conflict::new(
                                ConflictKind::UnknownName { name: named.text.clone() },
                                named.span,
                                named.span,
                            ))
                        }
                    },
                    RoleMember::Edge { from, to, span } => {
                        let (from_end, to_end) = (self.endpoint(from)?, self.endpoint(to)?);
                        let matches: Vec<EdgeId> = self
                            .edges
                            .iter()
                            .enumerate()
                            .filter(|(_, e)| e.from == from_end && e.to == to_end)
                            .map(|(i, _)| EdgeId(i as u32))
                            .collect();
                        if matches.is_empty() {
                            return Err(Conflict::new(
                                ConflictKind::UnknownName {
                                    name: format!("{} -> {}", from.text, to.text),
                                },
                                *span,
                                *span,
                            ));
                        }
                        role.edges.extend(matches);
                    }
                }
            }
            map.roles.push(role);
        }
        Ok(map)
    }

    // ---------------------------------------------------------------- conflicts

    /// A node sits in one lane, and a group's members must share a lane.
    ///
    /// These are the conflicts section 4.5 names, and each is two statements that cannot both
    /// hold, so each reports both spans. Two `along` statements naming one node need no such
    /// rule: they both ask for one track, and one track is what they get.
    fn check_exclusive_membership(&self) -> Result<(), Conflict> {
        let node_lane = self.lane_of_each_node()?;

        for (index, group) in self.groups.iter().enumerate() {
            let nodes = self.nodes_in(GroupId(index as u32));
            let mut lanes = nodes
                .iter()
                .filter_map(|node| node_lane.get(node).copied())
                .peekable();
            let Some((first_lane, first_span)) = lanes.next() else { continue };
            for (lane, span) in lanes {
                if lane != first_lane {
                    return Err(Conflict::new(
                        ConflictKind::GroupAcrossLanes { group: group.name.clone() },
                        first_span,
                        span,
                    ));
                }
            }
            // A group named by one lane cannot hold members another lane also claims.
            if let Some(own) = group.lane {
                if own != first_lane {
                    return Err(Conflict::new(
                        ConflictKind::GroupAcrossLanes { group: group.name.clone() },
                        self.lanes[own.index()].span,
                        first_span,
                    ));
                }
            }
        }
        Ok(())
    }

    /// Gives every node of a group a lane names that lane too.
    ///
    /// A band holds nodes, and a lane naming a group means the band holds what the group holds.
    /// This runs after every statement is bound rather than as each lane is read, so a file that
    /// declares its lanes before its groups resolves the same way as one that does not.
    fn spread_lanes_into_groups(&mut self) {
        for index in 0..self.groups.len() {
            let Some(lane) = self.groups[index].lane else { continue };
            for node in self.nodes_in(GroupId(index as u32)) {
                self.nodes[node.index()].lane = Some(lane);
            }
        }
    }

    /// True where `group` is already written inside `ancestor`, so naming `ancestor` inside
    /// `group` would close a ring.
    fn is_inside(&self, group: GroupId, ancestor: GroupId) -> bool {
        let mut next = self.groups[group.index()].parent;
        for _ in 0..self.groups.len() {
            match next {
                Some(id) if id == ancestor => return true,
                Some(id) => next = self.groups[id.index()].parent,
                None => return false,
            }
        }
        false
    }

    /// Every node a group holds, its nested groups' members included.
    ///
    /// The document offers the same walk once it is built; this is the resolver's own, because
    /// the conflicts below are found before there is a document to ask.
    fn nodes_in(&self, group: GroupId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut seen = vec![false; self.groups.len()];
        let mut pending = vec![group];
        while let Some(id) = pending.pop() {
            if std::mem::replace(&mut seen[id.index()], true) {
                continue;
            }
            for member in &self.groups[id.index()].members {
                match member {
                    Member::Node(node) => out.push(*node),
                    Member::Group(inner) => pending.push(*inner),
                }
            }
        }
        out
    }

    /// Which lane claims each node, by way of the lane that names it or the group it is in.
    fn lane_of_each_node(&self) -> Result<IndexMap<NodeId, (LaneId, Span)>, Conflict> {
        let mut claimed: IndexMap<NodeId, (LaneId, Span)> = IndexMap::new();
        for (index, lane) in self.lanes.iter().enumerate() {
            let id = LaneId(index as u32);
            let members = lane.members.iter().flat_map(|member| match *member {
                Member::Node(node) => vec![node],
                Member::Group(group) => self.nodes_in(group),
            });
            for node in members {
                if let Some(&(previous, first)) = claimed.get(&node) {
                    if previous != id {
                        return Err(Conflict::new(
                            ConflictKind::NodeInTwoLanes {
                                node: self.nodes[node.index()].name.clone(),
                            },
                            first,
                            lane.span,
                        ));
                    }
                }
                claimed.insert(node, (id, lane.span));
            }
        }
        Ok(claimed)
    }
}

fn shape_keyword(shape: Shape) -> &'static str {
    match shape {
        Shape::Box => "box",
        Shape::Choice => "choice",
        Shape::End => "end",
        Shape::Io => "io",
        Shape::Mark => "mark",
        Shape::Note => "note",
    }
}
