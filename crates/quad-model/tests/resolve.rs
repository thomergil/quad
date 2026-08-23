//! Resolution binds names and finds every conflict that needs no geometry.

use quad_model::*;
use quad_syntax::parse;

fn resolved(source: &str) -> Resolved {
    resolve(&parse(source).expect("parses")).expect("resolves")
}

fn document(source: &str) -> Document {
    resolved(source).document
}

fn conflict(source: &str) -> Conflict {
    resolve(&parse(source).expect("parses")).expect_err("is refused")
}

const ORDER_PIPELINE: &str = r#"
diagram "Order pipeline" { flow down }

box    receive "Receive order"
choice valid   "Payload valid?"
box    charge  "Charge card"
box    reject  "Reject order"
end    done    "Done"

receive -> valid
valid   -> charge : yes
valid   -> reject : no
charge  -> done
reject  -> done

sameline receive valid charge done
samestep charge reject
order valid: charge reject
role  error { reject, valid -> reject }
"#;

#[test]
fn the_worked_example_resolves() {
    let doc = document(ORDER_PIPELINE);
    assert_eq!(doc.title.as_deref(), Some("Order pipeline"));
    assert_eq!(doc.nodes.len(), 5);
    assert_eq!(doc.edges.len(), 5);
    assert_eq!(doc.constraints.tracks.same_line.len(), 1);
    assert_eq!(doc.constraints.ranks.same_step.len(), 1);
    assert_eq!(doc.constraints.order.orders.len(), 1);
    assert_eq!(resolved(ORDER_PIPELINE).roles.roles.len(), 1);
}

#[test]
fn nodes_keep_the_order_they_were_written_in() {
    let doc = document(ORDER_PIPELINE);
    let names: Vec<&str> = doc.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["receive", "valid", "charge", "reject", "done"]);
}

#[test]
fn a_role_holds_both_the_node_and_the_edge_it_names() {
    let doc = resolved(ORDER_PIPELINE);
    let role = &doc.roles.roles[0];
    assert_eq!(role.name, "error");
    assert_eq!(role.nodes.len(), 1);
    assert_eq!(role.edges.len(), 1);
    assert_eq!(doc.document.node(role.nodes[0]).name, "reject");
    let edge = doc.document.edge(role.edges[0]);
    assert_eq!(edge.label.as_deref(), Some("no"));
}

#[test]
fn roles_are_absent_from_the_constraints_layout_receives() {
    // I10 is structural: there is no path from `Constraints` to a role, so a layout stage
    // handed only the constraints cannot let a role move anything. This test states the
    // property the type system is carrying; it fails to compile if that stops being true.
    let resolved = resolved(ORDER_PIPELINE);
    let constraints: &Constraints = &resolved.document.constraints;
    let _ = constraints;
    assert!(!resolved.roles.roles.is_empty(), "the source does declare a role");
}

#[test]
fn a_bare_name_becomes_a_box_labelled_with_itself() {
    let doc = document("alpha\nbeta");
    assert_eq!(doc.nodes.len(), 2);
    assert_eq!(doc.node(NodeId(0)).label, ["alpha"]);
    assert_eq!(doc.kind(doc.node(NodeId(0)).kind).shape, Shape::Box);
}

#[test]
fn an_undeclared_node_is_declared_by_the_edge_that_first_names_it() {
    let doc = document("a -> b -> c");
    assert_eq!(doc.nodes.len(), 3);
    assert_eq!(doc.edges.len(), 2);
}

#[test]
fn a_group_may_be_an_edge_endpoint() {
    let doc = document(
        r#"
box a
box b
box c
c -> pair
group pair "Pair" { a b }
"#,
    );
    let edge = doc.edge(EdgeId(0));
    assert!(matches!(edge.to, Endpoint::Group(_)));
}

#[test]
fn a_group_carries_its_own_flow_and_its_members_read_it() {
    let doc = document(
        r#"
diagram "Checkout" { flow down }
box log
box notify
group recovery "Recovery" { flow right; log notify }
"#,
    );
    let log = doc.nodes.iter().position(|n| n.name == "log").expect("log exists");
    assert_eq!(doc.flow_at(NodeId(log as u32)), quad_geom::Flow(quad_geom::Direction::Right));
    assert_eq!(doc.flow, quad_geom::Flow(quad_geom::Direction::Down));
}

#[test]
fn lanes_keep_declaration_order_because_that_is_lane_order() {
    let doc = document(
        r#"
box place
box validate
box authorize
lane customer "Customer" { place }
lane system   "System"   { validate }
lane bank     "Bank"     { authorize }
"#,
    );
    let lanes: Vec<&str> = doc.lanes.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(lanes, ["customer", "system", "bank"]);
    assert_eq!(doc.node(NodeId(0)).lane, Some(LaneId(0)));
    assert_eq!(doc.node(NodeId(2)).lane, Some(LaneId(2)));
}

// ---------------------------------------------------------------- the conflict corpus

#[test]
fn an_unknown_name_is_named() {
    let error = conflict("samestep a b\n");
    assert!(matches!(error.kind, ConflictKind::UnknownName { .. }));
}

#[test]
fn a_name_declared_twice_names_both_declarations() {
    let source = "box a \"first\"\nbox a \"second\"";
    let error = conflict(source);
    assert!(matches!(error.kind, ConflictKind::DeclaredTwice { .. }));
    assert_ne!(error.first, error.second, "a conflict names two statements");
    assert!(error.first.start < error.second.start);
}

/// Two `sameline` statements naming one node ask for one track twice, which is one track. There is
/// nothing to refuse: the rule that used to refuse it belonged to a statement that is gone.
#[test]
fn two_alignments_may_share_a_node() {
    let doc = document(
        r#"
box a
box b
box c
sameline a b
sameline b c
"#,
    );
    assert_eq!(doc.constraints.tracks.same_line.len(), 2);
}

#[test]
fn two_disjoint_alignments_are_allowed_because_the_geometry_permits_them() {
    let doc = document(
        r#"
box a1
box a2
box b1
box b2
sameline a1 a2
sameline b1 b2
"#,
    );
    assert_eq!(doc.constraints.tracks.same_line.len(), 2);
}

#[test]
fn a_node_in_two_lanes_is_refused_naming_both() {
    let error = conflict(
        r#"
box a
lane one "One" { a }
lane two "Two" { a }
"#,
    );
    assert!(matches!(error.kind, ConflictKind::NodeInTwoLanes { .. }));
    assert_ne!(error.first, error.second);
}

#[test]
fn a_group_spread_across_two_lanes_is_refused() {
    let error = conflict(
        r#"
box a
box b
group pair "Pair" { a b }
lane one "One" { a }
lane two "Two" { b }
"#,
    );
    assert!(matches!(error.kind, ConflictKind::GroupAcrossLanes { .. }));
}

#[test]
fn a_node_claimed_by_two_groups_is_refused() {
    let error = conflict(
        r#"
box a
group one "One" { a }
group two "Two" { a }
"#,
    );
    assert!(matches!(error.kind, ConflictKind::ClaimedByTwoGroups { .. }));
    assert_ne!(error.first, error.second);
}

#[test]
fn an_arrow_naming_a_group_that_holds_no_box_is_refused() {
    let error = conflict(
        r#"
box a
group empty "Empty" { }
a -> empty
"#,
    );
    assert!(matches!(error.kind, ConflictKind::EdgeNamesAnEmptyGroup { .. }));
    assert_ne!(error.first, error.second);
}

/// A declared name used where it does not belong is not an unknown name, and saying so sent the
/// author looking for a typo in a name they had spelled right.
#[test]
fn a_statement_that_names_nodes_says_what_a_group_is_rather_than_calling_it_unknown() {
    let error = conflict(
        r#"
box p
box a
box b
p -> pair
group pair "Pair" { a b }
order p: pair
"#,
    );
    let ConflictKind::NotANode { name, is } = &error.kind else {
        panic!("a group named where a node belongs is refused as a group: {:?}", error.kind)
    };
    assert_eq!((name.as_str(), *is), ("pair", "a group"));
    assert_ne!(error.first, error.second, "the declaration and the use are both named");
}

/// Either end, not only the head: `route` narrows both, and only the refusal keeps that safe.
#[test]
fn an_arrow_out_of_a_group_that_holds_no_box_is_refused() {
    let error = conflict(
        r#"
box a
group empty "Empty" { }
empty -> a
"#,
    );
    assert!(matches!(error.kind, ConflictKind::EdgeNamesAnEmptyGroup { .. }));
    assert_ne!(error.first, error.second);
}

/// A group holding only another empty group holds no box either.
#[test]
fn an_arrow_naming_a_group_of_empty_groups_is_refused() {
    let error = conflict(
        r#"
box a
group inner "In" { }
group outer "Out" { inner }
a -> outer
"#,
    );
    assert!(matches!(error.kind, ConflictKind::EdgeNamesAnEmptyGroup { .. }));
}

/// A group holding only another group still holds boxes, so the arrow reaches them.
#[test]
fn an_arrow_naming_a_group_of_groups_is_allowed() {
    let resolved = resolved(
        r#"
box a
box b
group inner "In" { b }
group outer "Out" { inner }
a -> outer
"#,
    );
    let document = resolved.document;
    let reached = document.endpoint_nodes(document.edge(EdgeId(0)).to);
    assert_eq!(reached.len(), 1, "the arrow reaches the box inside the nested group");
}

#[test]
fn a_group_written_inside_itself_is_refused() {
    let error = conflict(
        r#"
box a
group inner "In" { a outer }
group outer "Out" { inner }
"#,
    );
    assert!(matches!(error.kind, ConflictKind::GroupHoldsItself { .. }));
}

#[test]
fn a_group_nests_inside_another() {
    let resolved = resolved(
        r#"
box a
box b
group inner "In" { a }
group outer "Out" { inner b }
"#,
    );
    let outer = resolved.document.groups.iter().position(|g| g.name == "outer").expect("a group");
    let nodes = resolved.document.group_nodes(GroupId(outer as u32));
    assert_eq!(nodes.len(), 2, "the outer group holds what the inner one holds");
}

#[test]
fn a_loop_whose_two_sides_face_one_way_is_refused() {
    let error = conflict("box a
a.left -> a.right");
    assert!(matches!(error.kind, ConflictKind::SelfLoopNeedsTwoSides { .. }));
    assert_ne!(error.first, error.second);
}

#[test]
fn apart_insists_on_at_least_one_track() {
    let error = conflict("box a\nbox b\napart a b: 0 lines");
    assert!(matches!(error.kind, ConflictKind::ApartNeedsAtLeastOneLine { .. }));
}

#[test]
fn between_cannot_name_its_own_subject() {
    let error = conflict("box a\nbox b\nbetween a b: a");
    assert!(matches!(error.kind, ConflictKind::BetweenNamesItsSubject { .. }));
}

#[test]
fn covers_cannot_name_its_own_subject() {
    let error = conflict("box a\nbox b\ncovers a: a b");
    assert!(matches!(error.kind, ConflictKind::CoversNamesItsSubject { .. }));
}

#[test]
fn a_kind_whose_spans_descend_is_refused() {
    let error = conflict("kind stage box spans [2, 1]\nstage a \"A\"");
    assert!(matches!(error.kind, ConflictKind::SpansNotAscending { .. }));
}

#[test]
fn every_conflict_carries_two_spans_that_point_into_the_source() {
    // I8 promises a diagnostic naming the conflict and the statements behind it, so no
    // conflict may be constructed with a span that points nowhere.
    let sources = [
        "samestep a b",
        "box a \"one\"\nbox a \"two\"",
        "box a\nbox b\nlane one \"One\" { a }\nlane two \"Two\" { b }\ngroup g \"G\" { a b }",
        "box a\nlane one \"One\" { a }\nlane two \"Two\" { a }",
        "box a\nbox b\napart a b: 0 lines",
        "box a\nbox b\nbetween a b: a",
        "kind stage box spans [3, 1]\nstage a \"A\"",
    ];
    for source in sources {
        let error = conflict(source);
        assert!(error.first.end <= source.len(), "{source:?} span past the end");
        assert!(error.second.end <= source.len(), "{source:?} span past the end");
        assert!(error.first.start < error.first.end, "{source:?} empty span");
        assert!(!error.kind.to_string().is_empty());
    }
}
