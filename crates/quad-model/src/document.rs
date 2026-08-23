//! The resolved diagram: the graph, the intent sorted by the stage that consumes it, and the
//! roles, which layout is deliberately never given.

use quad_geom::{Flow, Side};
use quad_syntax::{Arrow, Shape, SideChoice, Span};
use std::fmt;

/// Defines an index newtype into one of the document's flat vectors.
macro_rules! index {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u32);

        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), self.0)
            }
        }
    };
}

index!(
    /// A node, indexing `Document::nodes` in source order.
    NodeId
);
index!(
    /// An edge, indexing `Document::edges` in source order.
    EdgeId
);
index!(
    /// A group, indexing `Document::groups`.
    GroupId
);
index!(
    /// A lane, indexing `Document::lanes` in declaration order, which is lane order.
    LaneId
);
index!(
    /// A kind, indexing `Document::kinds`.
    KindId
);

/// Anything an edge may attach to (section 5.3: either end may be the name of a group).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Endpoint {
    Node(NodeId),
    Group(GroupId),
}

/// Anything that can belong to a lane.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Member {
    Node(NodeId),
    Group(GroupId),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Kind {
    pub name: String,
    pub shape: Shape,
    /// The column spans it may take, ascending (section 4.2).
    pub spans: Vec<i32>,
    pub span: Span,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Node {
    pub name: String,
    pub kind: KindId,
    /// One entry per line of the label, as the author wrote them.
    pub label: Vec<String>,
    pub group: Option<GroupId>,
    pub lane: Option<LaneId>,
    pub span: Span,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Edge {
    pub name: Option<String>,
    pub from: Endpoint,
    /// The side the author sent this end out of, where they named one (section 5.3). The router
    /// picks the side for every end that names none.
    pub from_side: Option<Side>,
    pub to: Endpoint,
    /// The side the author brought this end in on, where they named one.
    pub to_side: Option<Side>,
    pub arrow: Arrow,
    pub label: Option<String>,
    pub span: Span,
}

impl Edge {
    /// True where both ends are the same node (section 4.3).
    pub fn is_self_loop(&self) -> bool {
        self.from == self.to
    }

    /// True where the author released this edge from I5 by writing `~>`.
    pub fn is_free(&self) -> bool {
        matches!(self.arrow, Arrow::Free)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Group {
    pub name: String,
    pub label: Vec<String>,
    /// The group's own flow, where it declared one (section 5.4).
    pub flow: Option<Flow>,
    /// The members it holds, in source order: nodes, and groups, because groups nest.
    pub members: Vec<Member>,
    /// The group this one is written inside, where one names it.
    pub parent: Option<GroupId>,
    pub lane: Option<LaneId>,
    pub span: Span,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Lane {
    pub name: String,
    pub label: Vec<String>,
    pub members: Vec<Member>,
    pub span: Span,
}

/// Nodes that must share a rank, whatever the layering would have said.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct RankConstraints {
    /// The `samestep` statements: each names boxes that share a step.
    pub same_step: Vec<Rule<Vec<NodeId>>>,
}

/// Everything that decides which track a node lands on.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TrackConstraints {
    /// The `sameline` statements: each names boxes that share a line.
    pub same_line: Vec<Rule<Vec<NodeId>>>,
    pub sides: Vec<Rule<(NodeId, SideChoice)>>,
    pub apart: Vec<Rule<(Member, Member, i32)>>,
    pub between: Vec<Rule<(NodeId, Vec<NodeId>)>>,
}

/// The distance a covering node reaches across the flow (section 5.4's `covers`).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ExtentConstraints {
    pub covers: Vec<Rule<(NodeId, Vec<NodeId>)>>,
}

/// The statements that override source order locally.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct OrderConstraints {
    pub orders: Vec<Rule<(NodeId, Vec<NodeId>)>>,
}

/// A constraint together with the statement that asked for it, so a conflict can name it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rule<T> {
    pub value: T,
    pub span: Span,
}

impl<T> Rule<T> {
    pub fn new(value: T, span: Span) -> Self {
        Self { value, span }
    }
}

/// The intent, sorted by the stage that consumes it.
///
/// Each layout stage is handed only its own set, so a stage cannot read a constraint it has no
/// business reading, and cannot read one that has not been decided yet.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Constraints {
    pub ranks: RankConstraints,
    pub tracks: TrackConstraints,
    pub extents: ExtentConstraints,
    pub order: OrderConstraints,
}

/// The nodes and edges each role names.
///
/// This is not part of [`Constraints`] and never reaches a layout stage. I10 says a role changes
/// ink and nothing else, and the surest way to keep that promise is to make the geometry unable
/// to see it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct RoleMap {
    pub roles: Vec<Role>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Role {
    pub name: String,
    pub nodes: Vec<NodeId>,
    pub edges: Vec<EdgeId>,
    pub groups: Vec<GroupId>,
    pub span: Span,
}

impl RoleMap {
    /// The roles a node plays, in declaration order.
    pub fn of_node(&self, node: NodeId) -> impl Iterator<Item = &Role> {
        self.roles.iter().filter(move |r| r.nodes.contains(&node))
    }

    /// The roles an edge plays, in declaration order.
    pub fn of_edge(&self, edge: EdgeId) -> impl Iterator<Item = &Role> {
        self.roles.iter().filter(move |r| r.edges.contains(&edge))
    }
}

/// A whole diagram, with every name resolved.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Document {
    pub title: Option<String>,
    pub flow: Flow,
    pub kinds: Vec<Kind>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,
    pub lanes: Vec<Lane>,
    pub constraints: Constraints,
}

/// `resolve`'s answer: the diagram, and the roles kept beside it rather than inside it.
///
/// The split is I10 made structural. A layout stage is handed the [`Document`] alone, so it has
/// no path to a role and cannot let one move a box. Emission is handed both.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Resolved {
    pub document: Document,
    pub roles: RoleMap,
}

impl Document {
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    pub fn edge(&self, id: EdgeId) -> &Edge {
        &self.edges[id.index()]
    }

    pub fn group(&self, id: GroupId) -> &Group {
        &self.groups[id.index()]
    }

    pub fn lane(&self, id: LaneId) -> &Lane {
        &self.lanes[id.index()]
    }

    pub fn kind(&self, id: KindId) -> &Kind {
        &self.kinds[id.index()]
    }

    /// Every node an edge endpoint reaches.
    ///
    /// A group is placed as one unit (section 5.4), so an edge naming one is an edge to every
    /// member: each of them ranks after what points at the group, and none of them is unreached.
    /// This is the reading for any question about the graph rather than about the drawing.
    pub fn endpoint_nodes(&self, endpoint: Endpoint) -> Vec<NodeId> {
        match endpoint {
            Endpoint::Node(id) => vec![id],
            Endpoint::Group(id) => self.group_nodes(id),
        }
    }

    /// The node an endpoint's geometry attaches to.
    ///
    /// A port stands on a node's side (section 4.3), so an arrow naming a group has to end on
    /// one of its members, and it ends on the one declared first. This is the reading for a
    /// question about where a line is drawn. A group holding no node has no anchor, which
    /// `resolve` refuses rather than letting a line reach for a node nobody named.
    pub fn endpoint_anchor(&self, endpoint: Endpoint) -> Option<NodeId> {
        match endpoint {
            Endpoint::Node(id) => Some(id),
            Endpoint::Group(id) => self.group_nodes(id).first().copied(),
        }
    }

    /// The node an endpoint names, where it names one rather than a group.
    ///
    /// This is the reading for a rule that speaks only of nodes. `order` names one node's
    /// successors, so an edge naming a group gives it no successor to put in order.
    pub fn endpoint_node(&self, endpoint: Endpoint) -> Option<NodeId> {
        match endpoint {
            Endpoint::Node(id) => Some(id),
            Endpoint::Group(_) => None,
        }
    }

    /// Every node a group holds, its nested groups' members included, in source order.
    ///
    /// A group is placed as one unit (section 5.4), and this is that unit: everything a rule
    /// drawn round the group has to enclose.
    pub fn group_nodes(&self, id: GroupId) -> Vec<NodeId> {
        let mut out = Vec::new();
        self.collect_group_nodes(id, &mut out);
        out
    }

    fn collect_group_nodes(&self, id: GroupId, out: &mut Vec<NodeId>) {
        self.walk_group(id, &mut vec![false; self.groups.len()], out);
    }

    /// Members in source order, each group entered once.
    ///
    /// `resolve` refuses a group written inside itself, so the nesting is a tree — but this walk
    /// runs on every edge in three stages now, which is too many callers to leave resting on a
    /// check in another crate.
    fn walk_group(&self, id: GroupId, seen: &mut [bool], out: &mut Vec<NodeId>) {
        if std::mem::replace(&mut seen[id.index()], true) {
            return;
        }
        for member in &self.group(id).members {
            match member {
                Member::Node(node) => out.push(*node),
                Member::Group(inner) => self.walk_group(*inner, seen, out),
            }
        }
    }

    /// The groups a node sits in, innermost first.
    /// The groups a group is written inside, innermost first.
    pub fn groups_of_group(&self, id: GroupId) -> Vec<GroupId> {
        let mut out = Vec::new();
        let mut next = self.group(id).parent;
        while let Some(parent) = next {
            out.push(parent);
            next = self.group(parent).parent;
        }
        out
    }

    pub fn groups_of(&self, node: NodeId) -> Vec<GroupId> {
        let mut out = Vec::new();
        let mut next = self.node(node).group;
        while let Some(id) = next {
            out.push(id);
            next = self.group(id).parent;
        }
        out
    }

    pub fn node_ids(&self) -> impl Iterator<Item = NodeId> {
        (0..self.nodes.len() as u32).map(NodeId)
    }

    pub fn edge_ids(&self) -> impl Iterator<Item = EdgeId> {
        (0..self.edges.len() as u32).map(EdgeId)
    }

    /// The flow inside a node's group, or the diagram's where no group over it declares one.
    ///
    /// Section 5.4 lets a group carry its own direction and lets groups nest, so the innermost
    /// declaration governs: a group inside a turned one turns again rather than inheriting.
    pub fn flow_at(&self, node: NodeId) -> Flow {
        self.governing_group(node).map_or(self.flow, |group| {
            self.group(group).flow.expect("a governing group declares a flow")
        })
    }

    /// The innermost group over a node that declares its own flow, where one does.
    pub fn governing_group(&self, node: NodeId) -> Option<GroupId> {
        self.groups_of(node).into_iter().find(|group| self.group(*group).flow.is_some())
    }
}
