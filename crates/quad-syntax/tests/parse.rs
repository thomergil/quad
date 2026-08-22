//! The parser is tested against the sources `DESIGN.md` itself argues from.

use quad_geom::Direction;
use quad_syntax::*;

/// Section 5.1, the worked example.
const ORDER_PIPELINE: &str = r#"
diagram "Order pipeline" {
  flow down
}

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

/// Section 5.2: lanes, a group, and a group's own direction.
const CHECKOUT: &str = r#"
diagram "Checkout" {
  flow down
}

box place     "Place order"
box validate  "Validate order"
box authorize "Authorize card"
box ship      "Ship"
end confirm   "Confirm to buyer"

box log       "Log failure"
box notify    "Notify buyer"
box hold      "Hold order"

place -> validate -> authorize
authorize -> ship : approved
authorize -> recovery : declined
ship -> confirm
log -> notify -> hold

group recovery "Recovery" { flow right; log notify hold }

lane customer "Customer" { place confirm }
lane system   "System"   { validate ship recovery }
lane bank     "Bank"     { authorize }

role error { recovery, authorize -> recovery }
"#;

fn intents(source: &str) -> Vec<Intent> {
    parse(source).expect("parses").intents().cloned().collect()
}

#[test]
fn the_worked_example_parses_whole() {
    let ast = parse(ORDER_PIPELINE).expect("parses");
    let diagram = ast.diagram.as_ref().expect("a diagram block");
    assert_eq!(diagram.title.as_deref(), Some("Order pipeline"));
    assert_eq!(diagram.flow.expect("a flow").direction, Direction::Down);
    assert_eq!(ast.nodes().count(), 5);
    assert_eq!(ast.edges().count(), 5);
    assert_eq!(ast.intents().count(), 4);
}

#[test]
fn the_second_example_parses_whole() {
    let ast = parse(CHECKOUT).expect("parses");
    assert_eq!(ast.nodes().count(), 8);
    // Two chains of two arrows expand to four, beside three written singly.
    assert_eq!(ast.edges().count(), 7);
    assert_eq!(ast.intents().count(), 5);
}

#[test]
fn source_order_is_preserved_because_it_is_binding() {
    let ast = parse(ORDER_PIPELINE).expect("parses");
    let names: Vec<&str> = ast.nodes().map(|n| n.name.text.as_str()).collect();
    assert_eq!(names, ["receive", "valid", "charge", "reject", "done"]);
}

#[test]
fn a_chain_becomes_one_edge_per_arrow() {
    let ast = parse("a -> b -> c -> d").expect("parses");
    let pairs: Vec<(String, String)> =
        ast.edges().map(|e| (e.from.text.clone(), e.to.text.clone())).collect();
    assert_eq!(
        pairs,
        [
            ("a".into(), "b".into()),
            ("b".into(), "c".into()),
            ("c".into(), "d".into())
        ]
    );
}

#[test]
fn a_label_on_a_chain_is_refused_rather_than_guessed_at() {
    let error = parse("a -> b -> c : why").expect_err("is refused");
    assert!(error.message.contains("belongs to one edge"), "{}", error.message);
}

#[test]
fn a_label_is_one_line_per_quoted_string() {
    let ast = parse(r#"box charge "Charge card" "via Stripe""#).expect("parses");
    let node = ast.nodes().next().expect("a node");
    assert_eq!(node.label.as_ref().expect("a label").lines, ["Charge card", "via Stripe"]);
}

#[test]
fn a_bare_name_is_a_node() {
    let ast = parse("alpha\nbeta").expect("parses");
    assert_eq!(ast.nodes().count(), 2);
    assert!(ast.nodes().all(|n| n.kind.is_none() && n.label.is_none()));
}

#[test]
fn every_intent_statement_parses() {
    let source = r#"
samestep a b c
sameline d e
order p: a b
side x left
covers broker: w1 w2 w3
between a b: ingest
apart a b: 2 tracks
group recovery "Recovery" { flow right; log notify }
lane bank "Bank" { authorize }
role error { reject, valid -> reject }
"#;
    let found: Vec<&str> = intents(source).iter().map(|i| i.keyword()).collect();
    assert_eq!(
        found,
        [
            "samestep", "sameline", "order", "side", "covers", "between", "apart", "group", "lane",
            "role"
        ]
    );
}

#[test]
fn apart_carries_a_track_count_and_insists_on_the_unit() {
    match &intents("apart a b: 3 tracks")[0] {
        Intent::Apart { first, second, tracks, .. } => {
            assert_eq!((first.text.as_str(), second.text.as_str(), *tracks), ("a", "b", 3));
        }
        other => panic!("expected apart, got {other:?}"),
    }
    let error = parse("apart a b: 3").expect_err("is refused");
    assert!(error.message.contains("`tracks`"), "{}", error.message);
}

#[test]
fn a_group_carries_its_own_flow() {
    match &intents(r#"group recovery "Recovery" { flow right; log notify hold }"#)[0] {
        Intent::Group(group) => {
            assert_eq!(group.flow.expect("a flow").direction, Direction::Right);
            assert_eq!(group.members.len(), 3);
            assert_eq!(group.label.as_ref().expect("a label").lines, ["Recovery"]);
        }
        other => panic!("expected group, got {other:?}"),
    }
}

#[test]
fn a_role_takes_both_nodes_and_edges() {
    match &intents("role error { reject, valid -> reject }")[0] {
        Intent::Role { name, members, .. } => {
            assert_eq!(name.text, "error");
            assert!(matches!(members[0], RoleMember::Named(_)));
            assert!(matches!(members[1], RoleMember::Edge { .. }));
        }
        other => panic!("expected role, got {other:?}"),
    }
}

#[test]
fn the_grid_block_is_the_only_place_a_length_appears() {
    let ast = parse(r#"grid { unit 8pt; cell 24 x 8; gutter 3; rhythm 4; face "Inter" 9pt }"#)
        .expect("parses");
    let grid = ast.grid.expect("a grid block");
    assert_eq!(grid.unit, Some(8000));
    assert_eq!(grid.cell, Some((24, 8)));
    assert_eq!(grid.gutter, Some(3));
    assert_eq!(grid.rhythm, Some(4));
    assert_eq!(grid.face, Some(("Inter".into(), 9000)));
}

#[test]
fn a_named_edge_can_be_picked_out_later() {
    let ast = parse(r#"edge timeout job -> failed "Timed out""#).expect("parses");
    let edge = ast.edges().next().expect("an edge");
    assert_eq!(edge.name.as_ref().expect("a name").text, "timeout");
    assert_eq!(edge.label.as_ref().expect("a label").lines, ["Timed out"]);
}

#[test]
fn a_self_loop_is_an_ordinary_edge_to_parse() {
    let ast = parse("fetch -> fetch : retry").expect("parses");
    let edge = ast.edges().next().expect("an edge");
    assert_eq!((edge.from.text.as_str(), edge.to.text.as_str()), ("fetch", "fetch"));
}

#[test]
fn parallel_edges_stay_two_edges() {
    let ast = parse("job -> failed : timeout\njob -> failed : cancelled").expect("parses");
    assert_eq!(ast.edges().count(), 2);
}

#[test]
fn a_statement_may_wrap_across_lines() {
    let wrapped = intents("covers broker:\n  worker_a worker_b\n  worker_c\nsamestep a b");
    assert_eq!(wrapped.len(), 2);
    match &wrapped[0] {
        Intent::Covers { members, .. } => assert_eq!(members.len(), 3),
        other => panic!("expected covers, got {other:?}"),
    }
}

#[test]
fn a_reserved_word_cannot_be_a_name() {
    let error = parse("samestep sameline").expect_err("is refused");
    assert!(error.message.contains("reserved word"), "{}", error.message);
}

#[test]
fn flow_outside_a_block_says_where_it_belongs() {
    let error = parse("flow down").expect_err("is refused");
    assert!(error.message.contains("`diagram` or `group` block"), "{}", error.message);
}

#[test]
fn a_grid_block_after_a_declaration_says_where_it_belongs() {
    let error = parse("box a\ngrid { gutter 3 }").expect_err("is refused");
    assert!(error.message.contains("at the top of the file"), "{}", error.message);
}

#[test]
fn every_error_points_at_the_text_that_caused_it() {
    let source = "samestep a b\nside x sideways";
    let error = parse(source).expect_err("is refused");
    assert_eq!(&source[error.span.range()], "sideways");
    assert_eq!(error.span.line_column(source), (2, 8));
}

#[test]
fn a_kind_declaration_lists_the_spans_it_may_promote_to() {
    let ast = parse("kind stage box spans [1, 2]").expect("parses");
    match &ast.items[0] {
        Item::Kind(kind) => {
            assert_eq!(kind.name.text, "stage");
            assert_eq!(kind.shape, Shape::Box);
            assert_eq!(kind.spans, [1, 2]);
        }
        other => panic!("expected a kind, got {other:?}"),
    }
}

#[test]
fn a_node_may_be_declared_with_a_named_kind() {
    let ast = parse("kind stage box spans [1]\nstage build \"Build\"").expect("parses");
    let node = ast.nodes().next().expect("a node");
    assert_eq!(node.kind.as_ref().expect("a kind").text, "stage");
    assert_eq!(node.name.text, "build");
}

#[test]
fn a_diagram_may_carry_a_title_and_no_block() {
    let ast = parse("diagram \"First steps\"\nbox a \"A\"\n").expect("parses");
    let diagram = ast.diagram.as_ref().expect("a diagram statement");
    assert_eq!(diagram.title.as_deref(), Some("First steps"));
    assert!(diagram.flow.is_none(), "and no direction of its own");
}

#[test]
fn a_diagram_that_names_nothing_and_opens_nothing_is_refused() {
    let error = parse("diagram\nbox a \"A\"\n").expect_err("refused");
    assert!(error.message.contains("a title, or `{`"), "{}", error.message);
}

#[test]
fn a_title_with_no_block_survives_being_written_back() {
    let source = "diagram \"First steps\"\n\nbox alpha \"Alpha\"\n";
    let once = quad_syntax::format(&parse(source).expect("parses"));
    assert_eq!(once, source, "fmt writes the form the parser reads");
    parse(&once).expect("and what it wrote parses again");
}
