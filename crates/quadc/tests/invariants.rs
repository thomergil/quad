//! The invariants are the test suite (section 8.4).
//!
//! The property below is the one that matters most: it generates arbitrary diagrams and asserts
//! that each one either satisfies every invariant or fails with a conflict naming two statements.
//! That is I8 and I1 through I9 in a single property, and it finds what nobody thought to write
//! a case for.

use proptest::prelude::*;
use quad_geom::PagePoint;
use quad_invariant::{differential, Verified};
use quad_model::{Path, Step};
use quad_theme::{FixedMetrics, LoopStyle, Style, Theme, Tightness};
use quadc::{compile, compile_with, Error};

// ------------------------------------------------------------------ generating diagrams

/// A source built from parts, so a failure shrinks to the smallest diagram that still fails.
#[derive(Clone, Debug)]
struct Diagram {
    flow: &'static str,
    nodes: Vec<(&'static str, String)>,
    edges: Vec<(usize, usize, &'static str)>,
    intent: Vec<String>,
    /// Whether the diagram names itself, because I12 is a statement about both states and an
    /// invariant nothing generates is an invariant nothing checks.
    named: bool,
}

impl Diagram {
    fn to_source(&self) -> String {
        let name = if self.named { "\"generated\" " } else { "" };
        let mut out = format!("diagram {name}{{ flow {} }}\n", self.flow);
        for (kind, name) in &self.nodes {
            out.push_str(&format!("{kind} {name} \"{name}\"\n"));
        }
        for (from, to, arrow) in &self.edges {
            let (from, to) = (&self.nodes[*from].1, &self.nodes[*to].1);
            out.push_str(&format!("{from} {arrow} {to}\n"));
        }
        for statement in &self.intent {
            out.push_str(statement);
            out.push('\n');
        }
        out
    }
}

const KINDS: &[&str] = & ["box", "choice", "end", "io", "mark", "note"];
const ARROWS: &[&str] = & ["->", "<->", "-->", "~>"];
const FLOWS: &[&str] = & ["down", "right", "up", "left"];

fn diagram() -> impl Strategy<Value = Diagram> {
    (1usize..7).prop_flat_map(|count| {
        let names: Vec<String> = (0..count).map(|i| format!("n{i}")).collect();
        let nodes = proptest::collection::vec(
            proptest::sample::select(KINDS),
            count..=count,
        )
        .prop_map(move |kinds| {
            kinds.into_iter().zip(names.clone()).collect::<Vec<(&'static str, String)>>()
        });

        let edges = proptest::collection::vec(
            (0..count, 0..count, proptest::sample::select(ARROWS)),
            0..8,
        );

        let intent = proptest::collection::vec(intent_statement(count), 0..4);

        (proptest::sample::select(FLOWS), nodes, edges, intent, proptest::bool::ANY).prop_map(
            |(flow, nodes, edges, intent, named)| Diagram { flow, nodes, edges, intent, named },
        )
    })
}

/// Intent statements over the nodes the diagram has, so most generated sources compile rather
/// than failing on an unknown name before the geometry is ever built.
fn intent_statement(count: usize) -> impl Strategy<Value = String> {
    let names: Vec<String> = (0..count).map(|i| format!("n{i}")).collect();
    prop_oneof![
        (0..count, 0..count).prop_map({
            let names = names.clone();
            move |(a, b)| format!("samestep {} {}", names[a], names[b])
        }),
        (0..count, 0..count).prop_map({
            let names = names.clone();
            move |(a, b)| format!("order {}: {}", names[a], names[b])
        }),
        (0..count, 0..count).prop_map({
            let names = names.clone();
            move |(a, b)| format!("sameline {} {}", names[a], names[b])
        }),
        (0..count, 1i32..4).prop_map({
            let names = names.clone();
            move |(a, n)| format!("apart {} {}: {n} lines", names[a], names[(a + 1) % count])
        }),
        (0..count).prop_map({
            let names = names.clone();
            move |a| format!("lane l{a} \"L\" {{ {} }}", names[a])
        }),
        (0..count).prop_map({
            let names = names.clone();
            move |a| format!("role error {{ {} }}", names[a])
        }),
        // Groups, because I11 is a statement about what a region encloses and only a source
        // with one can put a node where it does not belong.
        (0..count, 0..count).prop_map({
            let names = names.clone();
            move |(a, b)| format!("group g{a} \"G\" {{ {} {} }}", names[a], names[b])
        }),
        // A group at the end of an arrow. Every stage reads such an endpoint its own way, and
        // nothing generated one, so the readings were checked by no property at all.
        (0..count, 0..count).prop_map({
            let names = names.clone();
            move |(a, b)| {
                format!("group h{a} \"H\" {{ {} }}\n{} -> h{a}", names[a], names[b])
            }
        }),
    ]
}

// ------------------------------------------------------------------ the properties

/// Every invariant holds on the geometry, checked by the same registry the compiler runs.
fn assert_every_invariant(verified: &Verified) {
    let layout = verified.layout();
    for invariant in quad_invariant::all() {
        assert!(
            invariant.check(layout).is_ok(),
            "{} failed: {:?}",
            invariant.id(),
            invariant.check(layout).unwrap_err()
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 400, ..ProptestConfig::default() })]

    /// The property the whole design points at.
    #[test]
    fn every_diagram_is_tidy_or_refused(diagram in diagram()) {
        let source = diagram.to_source();
        match compile(&source) {
            Ok(verified) => assert_every_invariant(&verified),
            Err(Error::Conflict(conflict)) => {
                prop_assert!(!conflict.kind.to_string().is_empty(), "a conflict names itself");
                prop_assert!(conflict.first.end <= source.len(), "the span points into the source");
                prop_assert!(conflict.second.end <= source.len());
            }
            Err(Error::Syntax(error)) => {
                prop_assert!(false, "a generated source did not parse: {}", error.message);
            }
            Err(Error::Violation(violation)) => {
                prop_assert!(false, "an invariant failed, which is a compiler bug: {violation}");
            }
        }
    }

    /// The same property against a theme that draws self-loops round, because a loop drawn as an
    /// arc is held to I5 and I6 by different words from one drawn square, and an invariant
    /// nothing generates is an invariant nothing checks.
    #[test]
    fn every_diagram_with_round_loops_is_tidy_or_refused(diagram in diagram()) {
        let source = diagram.to_source();
        let theme = Theme {
            style: Style { loops: LoopStyle::Round, ..Style::default() },
            ..Theme::default()
        };
        match compile_with(&source, &theme, &FixedMetrics::new()) {
            Ok(verified) => assert_every_invariant(&verified),
            Err(Error::Conflict(_)) => {}
            Err(other) => prop_assert!(false, "{other}"),
        }
    }

    /// The same property against a theme that keeps none of a corner, and against one that
    /// rounds its loops as well, because a curve is what the two of them together must not both
    /// draw on one edge.
    #[test]
    fn every_diagram_with_eased_corners_is_tidy_or_refused(diagram in diagram()) {
        let source = diagram.to_source();
        for loops in [LoopStyle::Square, LoopStyle::Round] {
            let theme = Theme {
                style: Style { loops, corners: Tightness::BARE, ..Style::default() },
                ..Theme::default()
            };
            match compile_with(&source, &theme, &FixedMetrics::new()) {
                Ok(verified) => assert_every_invariant(&verified),
                Err(Error::Conflict(_)) => {}
                Err(other) => prop_assert!(false, "{other}"),
            }
        }
    }

    /// Every share draws the route it was given.
    ///
    /// `Path::of` is the one place a theme's share becomes geometry, and no invariant can read it:
    /// `verify` is handed a layout and a layout carries no theme. So the contract it owes is
    /// checked here instead, over generated diagrams rather than over the handful of routes
    /// anyone thought to write down — every point it hands a backend stands on the route, the
    /// corners it runs through are the route's own, and it draws a curve only where the route
    /// turned.
    #[test]
    fn every_share_draws_the_route_it_was_given(
        diagram in diagram(),
        share in 0i64..=100,
        round in proptest::bool::ANY,
    ) {
        let source = diagram.to_source();
        let tightness = Tightness::from_share(share).expect("a share between 0 and 100");
        // Both loop styles, because a round loop's corners are quarter points: the runs between
        // them are diagonal, and a diagonal is the one shape `Path::of` refuses to ease.
        let loops = if round { LoopStyle::Round } else { LoopStyle::Square };
        let theme = Theme {
            style: Style { loops, corners: tightness, ..Style::default() },
            ..Theme::default()
        };
        let Ok(verified) = compile_with(&source, &theme, &FixedMetrics::new()) else {
            return Ok(());
        };
        for (index, edge) in verified.layout().edges.iter().enumerate() {
            let path = Path::of(&edge.points, tightness);
            // A loop drawn on its circle is not eased as well: its corners are quarter points,
            // so every run between two of them is diagonal, and a diagonal is not eased.
            if edge.turn.is_some() {
                prop_assert!(!path.eased(), "edge {} is drawn on a circle and eased too", index);
                continue;
            }
            // A route that turns through a right angle, with a whole unit of room on each side,
            // is eased at the bare share. Without this the property holds just as well of a
            // compiler that eases nothing at all, which is the one thing it exists to refuse.
            if tightness == Tightness::BARE {
                let turns = edge.points.windows(3).any(|corner| {
                    let (a, b, c) = (corner[0], corner[1], corner[2]);
                    let axial = |from: PagePoint, to: PagePoint| {
                        from != to && (from.x == to.x || from.y == to.y)
                    };
                    let in_line =
                        (a.x == b.x && b.x == c.x) || (a.y == b.y && b.y == c.y);
                    axial(a, b) && axial(b, c) && !in_line
                });
                prop_assert_eq!(
                    path.eased(),
                    turns,
                    "edge {} turns: {}, but eased: {}",
                    index,
                    turns,
                    path.eased()
                );
            }
            prop_assert_eq!(
                path.corners(),
                &edge.points[..],
                "edge {} at {} runs through other corners",
                index,
                share
            );
            // A route turns where three of its points are neither doubled nor in a line, and
            // at the bare share every such turn has its whole run to reach into. Without this
            // the property holds just as well of a `Path::of` that eases nothing at all.
            let turns = edge.points.windows(3).any(|three| {
                let (a, b, c) = (three[0], three[1], three[2]);
                a != b
                    && b != c
                    && !((a.x == b.x && b.x == c.x) || (a.y == b.y && b.y == c.y))
            });
            match tightness {
                Tightness::SQUARE => {
                    prop_assert!(!path.eased(), "edge {} is eased at the square share", index);
                }
                Tightness::BARE => prop_assert_eq!(
                    path.eased(),
                    turns,
                    "edge {} at the bare share is eased {} where it turns {}",
                    index,
                    path.eased(),
                    turns
                ),
                _ => {}
            }
            let on_a_run = |point: PagePoint| {
                edge.points.windows(2).any(|run| {
                    let (a, b) = (run[0], run[1]);
                    (a.x.min(b.x)..=a.x.max(b.x)).contains(&point.x)
                        && (a.y.min(b.y)..=a.y.max(b.y)).contains(&point.y)
                })
            };
            let mut from = path.start;
            for step in &path.steps {
                let to = match *step {
                    Step::Line(to) => to,
                    Step::Curve { at, to } => {
                        // The control point is the corner the curve eases, not merely a point
                        // on a run: a curve through the middle of a run stands on the route and
                        // still kinks off it at both ends.
                        prop_assert!(
                            edge.points.contains(&at),
                            "edge {} at {}: {:?} is no corner of the route",
                            index, share, at
                        );
                        // A curve eases a turn, so its three points are never in one line: a
                        // straight run drawn as a curve is room a label is kept out of for
                        // nothing, and a corner drawn as one has a kink the curve promised not
                        // to have.
                        prop_assert!(
                            !(from.x == at.x && at.x == to.x)
                                && !(from.y == at.y && at.y == to.y),
                            "edge {} at {}: the curve {:?} {:?} {:?} eases no turn",
                            index, share, from, at, to
                        );
                        to
                    }
                };
                prop_assert!(
                    on_a_run(to),
                    "edge {} at {}: {:?} stands off the route",
                    index, share, to
                );
                from = to;
            }
        }
    }

    /// Every diagram that compiles is also drawn.
    ///
    /// The properties above stop at the layout, so nothing generated ever reached the geometry
    /// emission works out for itself: an arrowhead's heading, a curve's tangent, a label's
    /// baseline. A free `~>` edge on one node routes to a single point, which no diagram anyone
    /// had written down did, and it stopped the compiler where it should have drawn nothing.
    #[test]
    fn every_diagram_that_compiles_is_also_drawn(diagram in diagram()) {
        let source = diagram.to_source();
        let Ok(resolved) = quad_model::resolve(&quad_syntax::parse(&source).expect("parses"))
        else {
            return Ok(());
        };
        for loops in [LoopStyle::Square, LoopStyle::Round] {
            for corners in [Tightness::SQUARE, Tightness::BARE] {
                let theme = Theme {
                    style: Style { loops, corners, ..Style::default() },
                    ..Theme::default()
                };
                let Ok(verified) = compile_with(&source, &theme, &FixedMetrics::new()) else {
                    continue;
                };
                for backend in quad_emit::all() {
                    let drawn = backend.emit(&quad_emit::Target {
                        verified: &verified,
                        roles: &resolved.roles,
                        theme: &theme,
                        face_identity: "fixed",
                        face: None,
                    });
                    prop_assert!(!drawn.is_empty(), "{} drew nothing", backend.name());
                }
            }
        }
    }

    /// I7: layout is a pure function of the source and the face.
    #[test]
    fn compiling_twice_gives_the_same_geometry(diagram in diagram()) {
        let source = diagram.to_source();
        let first = compile(&source);
        let second = compile(&source);
        match (first, second) {
            (Ok(a), Ok(b)) => prop_assert_eq!(a.layout(), b.layout()),
            (Err(a), Err(b)) => prop_assert_eq!(a.to_string(), b.to_string()),
            _ => prop_assert!(false, "the same source compiled one way and then the other"),
        }
    }

    /// I10: deleting every role changes the ink and leaves every coordinate alone.
    #[test]
    fn roles_never_move_anything(diagram in diagram()) {
        let with_roles = diagram.to_source();
        let without_roles: String = with_roles
            .lines()
            .filter(|line| !line.trim_start().starts_with("role "))
            .collect::<Vec<_>>()
            .join("\n");

        if let (Ok(a), Ok(b)) = (compile(&with_roles), compile(&without_roles)) {
            for check in differential() {
                prop_assert!(
                    check.check(a.layout(), b.layout()).is_ok(),
                    "{} failed", check.id()
                );
            }
        }
    }
}

// ------------------------------------------------------------------ the whole diagrams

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
fn the_worked_example_of_section_5_1_compiles_and_is_tidy() {
    let verified = compile(ORDER_PIPELINE).expect("the document's own example compiles");
    assert_every_invariant(&verified);
    let layout = verified.layout();
    assert_eq!(layout.nodes.len(), 5);
    assert_eq!(layout.edges.len(), 5);
}

#[test]
fn the_main_path_of_the_worked_example_is_straight() {
    let layout = compile(ORDER_PIPELINE).expect("compiles").into_layout();
    let track = |name: &str| {
        let index = ["receive", "valid", "charge", "reject", "done"]
            .iter()
            .position(|n| *n == name)
            .expect("a node of the example");
        layout.nodes[index].rect.track
    };
    assert_eq!(track("receive"), track("valid"));
    assert_eq!(track("valid"), track("charge"));
    assert_eq!(track("charge"), track("done"));
    assert_ne!(track("reject"), track("charge"), "the branch is off the main path");
}

#[test]
fn the_second_example_of_section_5_2_compiles_and_is_tidy() {
    let source = r#"
diagram "Checkout" { flow down }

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
    assert_every_invariant(&compile(source).expect("the document's second example compiles"));
}

#[test]
fn a_self_loop_and_parallel_edges_are_laid_out_rather_than_refused() {
    let verified = compile(
        r#"
diagram "Crawl" { flow down }
io  seed  "Seed URL"
box fetch "Fetch page"
box parse "Parse"
end store "Store"
seed -> fetch
fetch -> fetch : retry
fetch -> parse
parse -> store
parse -> store : again
"#,
    )
    .expect("section 4.3 defines both");
    assert_every_invariant(&verified);
}

#[test]
fn every_flow_direction_lays_out_the_same_graph() {
    for flow in FLOWS {
        let source = format!(
            "diagram \"d\" {{ flow {flow} }}\nbox a\nbox b\nbox c\na -> b\na -> c\n"
        );
        let verified = compile(&source).unwrap_or_else(|e| panic!("flow {flow}: {e}"));
        assert_every_invariant(&verified);
    }
}

#[test]
fn a_conflict_names_two_statements_rather_than_drawing_something_untidy() {
    // Two lanes claiming one node: each statement is fine on its own and they cannot both hold.
    let source = "box a\nlane one \"One\" { a }\nlane two \"Two\" { a }";
    match compile(source) {
        Err(Error::Conflict(conflict)) => {
            assert!(conflict.first.start < conflict.second.start, "both statements are named");
            assert!(conflict.kind.to_string().contains('a'));
        }
        other => panic!("expected a conflict, got {other:?}"),
    }
}
