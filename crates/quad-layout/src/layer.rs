//! Layering: which rank each node sits on (section 8.1 step 3).

use crate::measure::Sized;
use quad_geom::Ranks;
use quad_model::{Conflict, ConflictKind, Document, NodeId, Reason};

/// The document with a rank for every node.
#[derive(Clone, Debug)]
pub struct Ranked {
    pub sized: Sized,
    /// The rank of each node, indexed by `NodeId`.
    pub rank: Vec<Ranks>,
    /// The number of ranks the diagram occupies.
    pub ranks: Ranks,
    /// The statement that fixed a node's rank, where one did.
    pub why: Vec<Option<Reason>>,
    /// The place a node sits along the flow of the group that turned it, for the groups whose own
    /// flow runs across the diagram's. Those members share one rank, so the order they read in
    /// is a track order, and this is it. Zero for every other node.
    pub across_in_group: Vec<i32>,
}

impl Ranked {
    pub fn document(&self) -> &Document {
        &self.sized.document
    }

    /// The nodes on one rank, in source order, which section 6.3 makes binding.
    pub fn on_rank(&self, rank: Ranks) -> Vec<NodeId> {
        self.document().node_ids().filter(|id| self.rank[id.index()] == rank).collect()
    }
}

/// Assigns ranks by longest-path layering, subject to `samestep`.
///
/// `covers` is not a constraint here and cannot be: it is defined over the tracks its named
/// nodes occupy, and tracks are not assigned until `place`, so consulting it would leave this
/// stage waiting on its own output.
pub fn layer(sized: Sized) -> Result<Ranked, Conflict> {
    let count = sized.document.nodes.len();
    let turned = Turned::of(&sized.document);
    let edges = forward_edges(&sized.document, &turned);
    let mut rank = vec![Ranks::ZERO; count];
    let mut why: Vec<Option<Reason>> = vec![None; count];

    // Longest-path layering and `samestep` both run to a fixpoint together: one can push a node
    // later, which pushes its successors later, which can push another across later again.
    let limit = count.saturating_mul(2) + 2;
    for pass in 0..=limit {
        let mut moved = false;
        for &Step { from, to } in &edges {
            let wanted = rank[from.index()] + Ranks(1);
            if rank[to.index()] < wanted {
                rank[to.index()] = wanted;
                moved = true;
            }
        }
        for rule in &sized.document.constraints.ranks.same_step {
            let Some(latest) = rule.value.iter().map(|n| rank[n.index()]).max() else { continue };
            for node in &rule.value {
                if rank[node.index()] != latest {
                    rank[node.index()] = latest;
                    why[node.index()] = Some(Reason { statement: "samestep", span: rule.span });
                    moved = true;
                }
            }
        }
        moved |= turned.hold(&mut rank, &mut why);
        if !moved {
            let ranks = if count == 0 {
                Ranks::ZERO
            } else {
                rank.iter().copied().max().unwrap_or(Ranks::ZERO) + Ranks(1)
            };
            let across_in_group = turned.across(count);
            return Ok(Ranked { sized, rank, ranks, why, across_in_group });
        }
        if pass == limit {
            break;
        }
    }
    Err(same_step_that_cannot_all_hold(&sized.document))
}

/// The edges layering may use: node to node, forward, with cycles broken.
///
/// A self-loop is lifted out here and restored in routing, because a self-loop is not a cycle.
/// An edge naming a group applies to every member, since a group is placed as one unit.
fn forward_edges(document: &Document, turned: &Turned) -> Vec<Step> {
    let mut pairs = Vec::new();
    for id in document.edge_ids() {
        let edge = document.edge(id);
        for from in document.endpoint_nodes(edge.from) {
            for to in document.endpoint_nodes(edge.to) {
                // An edge between two members of a group that declares its own flow is internal
                // to that group, and the group lays its members out itself (section 5.4). The
                // layering outside sees the group as one unit.
                if from != to && !turned.holds_both(document, from, to) {
                    pairs.push(Step { from, to });
                }
            }
        }
    }
    break_cycles(document.nodes.len(), pairs)
}

/// One edge as the layering reads it: a pair, the second end a rank after the first.
#[derive(Clone, Copy)]
struct Step {
    from: NodeId,
    to: NodeId,
}

/// The groups that declare their own flow, and where each of their members sits inside them.
///
/// Section 5.4 lets a group carry a direction of its own, and section 4.5 makes I4 hold inside
/// it independently. That comes to one rule: the group lays its members out along its own
/// flow, and the diagram's layering places the group rather than the members.
struct Turned {
    /// One entry per group that declares a flow: its members, and each member's place along the
    /// group's own flow.
    groups: Vec<TurnedGroup>,
}

struct TurnedGroup {
    members: Vec<NodeId>,
    /// The distance along the group's own flow each member sits, in the same order as `members`.
    along: Vec<i32>,
    /// True where the group's flow runs across the diagram's, so its members share one rank and
    /// read across the tracks instead.
    across_the_diagram: bool,
    span: quad_syntax::Span,
}

impl Turned {
    fn of(document: &Document) -> Turned {
        let mut groups = Vec::new();
        for index in 0..document.groups.len() {
            let id = quad_model::GroupId(index as u32);
            let Some(flow) = document.group(id).flow else { continue };
            // The innermost declaration governs, so a member turned by a group inside this one
            // is laid out by that one and only carried along by this.
            let members: Vec<NodeId> = document
                .group_nodes(id)
                .into_iter()
                .filter(|node| document.governing_group(*node) == Some(id))
                .collect();
            if members.is_empty() {
                continue;
            }
            let along = along_the_group(document, &members, flow, document.flow);
            groups.push(TurnedGroup {
                members,
                along,
                across_the_diagram: flow.0.is_vertical() != document.flow.0.is_vertical(),
                span: document.group(id).span,
            });
        }
        Turned { groups }
    }

    /// True where both ends of an edge are laid out by the same turned group.
    fn holds_both(&self, document: &Document, from: NodeId, to: NodeId) -> bool {
        let governing = document.governing_group(from);
        governing.is_some() && governing == document.governing_group(to)
    }

    /// Puts each turned group's members where its own flow wants them, and reports whether that
    /// moved anything, so the layering runs to a fixpoint with this rule inside it.
    fn hold(&self, rank: &mut [Ranks], why: &mut [Option<Reason>]) -> bool {
        let mut moved = false;
        for group in &self.groups {
            // Where the group starts is the latest its members allow: each one implies a start
            // of its own, and the group takes the last of them. Reading it back off the members
            // this way is what lets the rule sit inside the layering's fixpoint without pushing
            // itself later on every pass.
            let offset = |along: i32| if group.across_the_diagram { 0 } else { along };
            let Some(first) = group
                .members
                .iter()
                .zip(&group.along)
                .map(|(member, along)| rank[member.index()] - Ranks(offset(*along)))
                .max()
            else {
                continue;
            };
            for (member, along) in group.members.iter().zip(&group.along) {
                let wanted = first + Ranks(offset(*along));
                if rank[member.index()] != wanted {
                    rank[member.index()] = wanted;
                    why[member.index()] = Some(Reason { statement: "flow", span: group.span });
                    moved = true;
                }
            }
        }
        moved
    }

    /// The place each node reads across the tracks, for the groups that turned across the diagram.
    fn across(&self, count: usize) -> Vec<i32> {
        let mut out = vec![0; count];
        for group in &self.groups {
            if !group.across_the_diagram {
                continue;
            }
            for (member, along) in group.members.iter().zip(&group.along) {
                out[member.index()] = *along;
            }
        }
        out
    }
}

/// The distance along a group's own flow each of its members sits.
///
/// The group's members are layered among themselves by the same longest-path rule the diagram
/// uses, and the result is then read in the direction the group declared: a group flowing the
/// other way along an axis reads its own layering backwards.
fn along_the_group(
    document: &Document,
    members: &[NodeId],
    flow: quad_geom::Flow,
    diagram: quad_geom::Flow,
) -> Vec<i32> {
    let inside: Vec<Step> = document
        .edge_ids()
        .map(|id| document.edge(id))
        .filter_map(|edge| {
            // A group's own flow lays out the nodes it holds, and an edge naming a group is an
            // edge to that whole group rather than a step inside this one.
            let (from, to) =
                (document.endpoint_node(edge.from)?, document.endpoint_node(edge.to)?);
            (from != to && members.contains(&from) && members.contains(&to))
                .then_some(Step { from, to })
        })
        .collect();
    let inside = break_cycles(document.nodes.len(), inside);

    let mut depth: Vec<i32> = vec![0; document.nodes.len()];
    for _ in 0..=members.len() {
        let mut moved = false;
        for &Step { from, to, .. } in &inside {
            if depth[to.index()] < depth[from.index()] + 1 {
                depth[to.index()] = depth[from.index()] + 1;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }

    let deepest = members.iter().map(|n| depth[n.index()]).max().unwrap_or(0);
    // Which way the group's own flow points, read against the axis it lands on: along the
    // diagram's ranks where the two run on one axis, across its tracks where they do not.
    let forward = if flow.0.is_vertical() == diagram.0.is_vertical() {
        flow.0 == diagram.0
    } else {
        flow.0 == increasing_track(diagram)
    };
    members
        .iter()
        .map(|n| if forward { depth[n.index()] } else { deepest - depth[n.index()] })
        .collect()
}

/// The direction tracks count in: rightward where ranks run down the page, downward where they
/// run across it, because `to_page` lays tracks out on the axis ranks do not use.
fn increasing_track(diagram: quad_geom::Flow) -> quad_geom::Direction {
    if diagram.0.is_vertical() {
        quad_geom::Direction::Right
    } else {
        quad_geom::Direction::Down
    }
}

/// Drops the back edges of a depth-first walk taken in source order.
///
/// Source order is the tie-break section 6.3 makes binding, so the same source always loses the
/// same edges and I7 holds.
fn break_cycles(count: usize, pairs: Vec<Step>) -> Vec<Step> {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Unseen,
        OnStack,
        Done,
    }

    let mut out_edges: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (index, step) in pairs.iter().enumerate() {
        out_edges[step.from.index()].push(index);
    }

    let mut mark = vec![Mark::Unseen; count];
    let mut dropped = vec![false; pairs.len()];
    // An explicit stack rather than recursion, so a deep graph cannot overflow.
    let mut stack: Vec<(usize, usize)> = Vec::new();

    for start in 0..count {
        if mark[start] != Mark::Unseen {
            continue;
        }
        mark[start] = Mark::OnStack;
        stack.push((start, 0));
        while let Some((node, next)) = stack.pop() {
            if next >= out_edges[node].len() {
                mark[node] = Mark::Done;
                continue;
            }
            stack.push((node, next + 1));
            let edge = out_edges[node][next];
            let target = pairs[edge].to.index();
            match mark[target] {
                Mark::OnStack => dropped[edge] = true,
                Mark::Unseen => {
                    mark[target] = Mark::OnStack;
                    stack.push((target, 0));
                }
                Mark::Done => {}
            }
        }
    }

    pairs.into_iter().zip(dropped).filter(|(_, cut)| !cut).map(|(step, _)| step).collect()
}

/// Names two `samestep` statements that cannot both hold.
fn same_step_that_cannot_all_hold(document: &Document) -> Conflict {
    let rows = &document.constraints.ranks.same_step;
    let (first, second) = match rows.as_slice() {
        [] => Default::default(),
        [only] => (only.span, only.span),
        [first, .., last] => (first.span, last.span),
    };
    let node = rows
        .first()
        .and_then(|r| r.value.first())
        .map_or_else(|| "these nodes".to_string(), |n| document.node(*n).name.clone());
    Conflict::new(ConflictKind::SameStepCannotAllHold { node }, first, second)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::measure;
    use quad_model::resolve;
    use quad_syntax::parse;
    use quad_theme::{FixedMetrics, Theme};

    fn ranked(source: &str) -> Ranked {
        let document = resolve(&parse(source).expect("parses")).expect("resolves").document;
        let sized = measure(document, &Theme::default(), &FixedMetrics::new()).expect("sizes");
        layer(sized).expect("layers")
    }

    fn rank_of(ranked: &Ranked, name: &str) -> i32 {
        let id = ranked
            .document()
            .node_ids()
            .find(|id| ranked.document().node(*id).name == name)
            .expect("the node exists");
        ranked.rank[id.index()].get()
    }

    /// An arrow naming a group is a step like any other: the room it needs comes from the rule
    /// standing close to what it holds, not from a rank nothing sits on.
    #[test]
    fn two_regions_an_arrow_joins_sit_one_step_apart() {
        let ranked = ranked(
            "box a\nbox b\na -> b\nbox c\nbox d\nc -> d\nfirst -> second\n\
             group first \"First\" { a b }\ngroup second \"Second\" { c d }",
        );
        assert_eq!(rank_of(&ranked, "b"), 1, "the first region ends on rank 1");
        assert_eq!(rank_of(&ranked, "c"), 2, "the second starts on the next");
    }

    #[test]
    fn a_chain_takes_one_rank_per_step() {
        let ranked = ranked("a -> b -> c");
        assert_eq!([rank_of(&ranked, "a"), rank_of(&ranked, "b"), rank_of(&ranked, "c")], [0, 1, 2]);
        assert_eq!(ranked.ranks, Ranks(3));
    }

    #[test]
    fn siblings_share_a_rank() {
        let ranked = ranked("a -> b\na -> c");
        assert_eq!(rank_of(&ranked, "b"), rank_of(&ranked, "c"));
    }

    #[test]
    fn a_join_takes_the_longest_path_to_it() {
        let ranked = ranked("a -> b -> c -> d\na -> d");
        assert_eq!(rank_of(&ranked, "d"), 3, "the long way round decides the rank");
    }

    #[test]
    fn row_pulls_nodes_onto_one_rank_and_says_so() {
        let ranked = ranked("a -> b -> c\na -> d\nsamestep c d");
        assert_eq!(rank_of(&ranked, "c"), rank_of(&ranked, "d"));
        let d = ranked.document().node_ids().find(|i| ranked.document().node(*i).name == "d");
        assert_eq!(
            ranked.why[d.expect("d exists").index()].as_ref().map(|r| r.statement),
            Some("samestep"),
            "`quadc why` can name the statement that moved it"
        );
    }

    #[test]
    fn a_row_that_pushes_a_node_pushes_what_follows_it() {
        let ranked = ranked("a -> b -> c\na -> d -> e\nsamestep c d");
        assert_eq!(rank_of(&ranked, "d"), rank_of(&ranked, "c"));
        assert!(rank_of(&ranked, "e") > rank_of(&ranked, "d"), "successors move with it");
    }

    #[test]
    fn a_cycle_is_broken_rather_than_looping_forever() {
        let ranked = ranked("a -> b -> c -> a");
        assert_eq!(rank_of(&ranked, "a"), 0);
        assert!(rank_of(&ranked, "c") > rank_of(&ranked, "a"));
    }

    #[test]
    fn a_self_loop_is_not_a_cycle_and_costs_no_rank() {
        let ranked = ranked("a -> a\na -> b");
        assert_eq!(rank_of(&ranked, "a"), 0);
        assert_eq!(rank_of(&ranked, "b"), 1);
    }

    #[test]
    fn a_group_flowing_across_the_diagram_puts_its_members_on_one_rank() {
        let ranked = ranked(
            "box a\nbox b\nbox c\na -> b -> c\ngroup turn \"Turn\" { flow right; a b c }",
        );
        let ranks: Vec<i32> =
            ranked.document().node_ids().map(|id| ranked.rank[id.index()].get()).collect();
        assert_eq!(ranks, [0, 0, 0], "the group lays them out across instead");
        let across: Vec<i32> = ranked
            .document()
            .node_ids()
            .map(|id| ranked.across_in_group[id.index()])
            .collect();
        assert_eq!(across, [0, 1, 2], "and in the order its own flow reads");
    }

    #[test]
    fn a_group_flowing_the_other_way_along_the_diagram_reads_backwards() {
        let ranked = ranked(
            "box a\nbox b\nbox c\na -> b -> c\ngroup turn \"Turn\" { flow up; a b c }",
        );
        let ranks: Vec<i32> =
            ranked.document().node_ids().map(|id| ranked.rank[id.index()].get()).collect();
        assert_eq!(ranks, [2, 1, 0], "the path runs back up the page");
    }

    #[test]
    fn a_group_flowing_with_the_diagram_changes_nothing() {
        let plain = ranked("box a\nbox b\na -> b\ngroup g \"G\" { a b }");
        let stated = ranked("box a\nbox b\na -> b\ngroup g \"G\" { flow down; a b }");
        assert_eq!(plain.rank, stated.rank);
    }

    #[test]
    fn an_edge_to_a_group_ranks_every_member_after_it() {
        let ranked = ranked("box a\nbox m\nbox n\na -> pair\ngroup pair \"Pair\" { m n }");
        assert!(rank_of(&ranked, "m") > rank_of(&ranked, "a"));
        assert_eq!(rank_of(&ranked, "m"), rank_of(&ranked, "n"));
    }

    #[test]
    fn parallel_edges_do_not_push_the_target_twice() {
        assert_eq!(rank_of(&ranked("a -> b : one\na -> b : two"), "b"), 1);
    }

    #[test]
    fn an_empty_diagram_has_no_ranks() {
        assert_eq!(ranked("").ranks, Ranks::ZERO);
    }

    #[test]
    fn layering_the_same_source_twice_gives_the_same_ranks() {
        let source = "a -> b -> c\na -> d\nsamestep c d";
        assert_eq!(ranked(source).rank, ranked(source).rank);
    }

    #[test]
    fn nodes_on_one_rank_come_back_in_source_order() {
        let ranked = ranked("a -> c\na -> b");
        let names: Vec<&str> =
            ranked.on_rank(Ranks(1)).iter().map(|id| ranked.document().node(*id).name.as_str()).collect();
        assert_eq!(names, ["c", "b"], "declaration order, not edge order");
    }
}
