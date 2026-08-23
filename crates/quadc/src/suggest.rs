//! `quadc suggest`: the source reordering that would cross fewer edges.
//!
//! Section 6.3 binds source order and keeps crossing reduction as an advisor, so this prints a
//! diff and never writes one. It searches the one thing the language lets an author say
//! about order: an `order` statement naming a parent's successors left to right. Every candidate
//! is compiled and its crossings counted by the compiler itself, so a suggestion is measured
//! rather than predicted.

use quad_model::{Document, NodeId};
use quad_theme::{Metrics, Theme};

/// The number of successors a parent may have before its orderings stop being enumerated.
///
/// Six would be seven hundred and twenty compilations of the whole diagram for one parent. A
/// parent past the limit is named in the report rather than passed over silently.
const MOST_SUCCESSORS: usize = 5;

/// A reordering `suggest` found, and what it costs.
pub struct Suggestion {
    pub before: usize,
    pub after: usize,
    /// The `order` statements to add, in the order they would be appended.
    pub lines: Vec<String>,
    /// Parents whose successors were too many to enumerate.
    pub skipped: Vec<String>,
}

impl Suggestion {
    /// The report a person reads: what it found, and the diff that would apply it.
    pub fn report(&self, path: &str, source: &str) -> String {
        let mut out = String::new();
        for parent in &self.skipped {
            out.push_str(&format!(
                "`{parent}` has more than {MOST_SUCCESSORS} successors, so its orderings were \
                 not searched.\n"
            ));
        }
        if self.lines.is_empty() {
            out.push_str(&format!("{} crossings, and no reordering reduces them.\n", self.before));
            return out;
        }
        out.push_str(&format!("{} crossings, {} after this change:\n\n", self.before, self.after));
        let last = source.lines().count();
        out.push_str(&format!("--- {path}\n+++ {path}\n"));
        out.push_str(&format!("@@ -{last},0 +{},{} @@\n", last + 1, self.lines.len()));
        for line in &self.lines {
            out.push_str(&format!("+{line}\n"));
        }
        out
    }
}

/// Searches for orderings that cross fewer edges, one parent at a time.
///
/// Each parent is settled before the next is tried, so the search is linear in the parents
/// rather than exponential in them, and every step is measured against the diagram as the last
/// step left it.
pub fn suggest(
    source: &str,
    theme: &Theme,
    face: &dyn Metrics,
) -> Result<Suggestion, crate::Error> {
    let before = crossings(source, theme, face)?;
    let document = quad_model::resolve(&quad_syntax::parse(source)?)?.document;

    let mut lines: Vec<String> = Vec::new();
    let mut skipped = Vec::new();
    let mut best = before;
    for (parent, successors) in successors_of(&document) {
        let name = |id: NodeId| document.node(id).name.clone();
        if successors.len() < 2 {
            continue;
        }
        if successors.len() > MOST_SUCCESSORS {
            skipped.push(name(parent));
            continue;
        }
        let mut chosen: Option<String> = None;
        for ordering in permutations(&successors) {
            let statement = format!(
                "order {}: {}",
                name(parent),
                ordering.iter().map(|id| name(*id)).collect::<Vec<_>>().join(" ")
            );
            let candidate = with_lines(source, &lines, &statement);
            let Ok(count) = crossings(&candidate, theme, face) else { continue };
            if count < best {
                best = count;
                chosen = Some(statement);
            }
        }
        if let Some(statement) = chosen {
            lines.push(statement);
        }
    }

    Ok(Suggestion { before, after: best, lines, skipped })
}

/// The source with some statements appended, which is the only edit `suggest` ever proposes.
fn with_lines(source: &str, lines: &[String], extra: &str) -> String {
    let mut out = source.to_string();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    for line in lines.iter().chain(std::iter::once(&extra.to_string())) {
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn crossings(source: &str, theme: &Theme, face: &dyn Metrics) -> Result<usize, crate::Error> {
    Ok(crate::compile_with(source, theme, face)?.layout().metrics.crossings)
}

/// Each node's successors, in source order, and only where a parent has more than one.
///
/// A node reached from two parents counts under the first that reaches it, which is the rule
/// `place` uses to hand out subtree blocks; ordering it under the second would move a block that
/// belongs to the first.
fn successors_of(document: &Document) -> Vec<(NodeId, Vec<NodeId>)> {
    let mut out: Vec<(NodeId, Vec<NodeId>)> = Vec::new();
    let mut taken = vec![false; document.nodes.len()];
    for id in document.edge_ids() {
        let edge = document.edge(id);
        // `order` names one node's successors, so it cannot reorder an edge naming a group.
        // `place` reads that same edge as an edge to the whole group and reserves a block for it.
        let (Some(from), Some(to)) =
            (document.endpoint_node(edge.from), document.endpoint_node(edge.to))
        else {
            continue;
        };
        if from == to || taken[to.index()] {
            continue;
        }
        taken[to.index()] = true;
        match out.iter_mut().find(|(parent, _)| *parent == from) {
            Some((_, children)) => children.push(to),
            None => out.push((from, vec![to])),
        }
    }
    out
}

/// Every ordering of a parent's successors, the one it already has included.
fn permutations(items: &[NodeId]) -> Vec<Vec<NodeId>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut out = Vec::new();
    for (at, first) in items.iter().enumerate() {
        let mut rest = items.to_vec();
        rest.remove(at);
        for mut tail in permutations(&rest) {
            tail.insert(0, *first);
            out.push(tail);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use quad_theme::FixedMetrics;

    fn found(source: &str) -> Suggestion {
        suggest(source, &Theme::default(), &FixedMetrics::new()).expect("compiles")
    }

    /// A fan whose second branch is written on the side the path through it has to cross.
    const CROSSING: &str = "\
box a
box b
box c
a -> b
a -> c
b -> c
";

    #[test]
    fn a_tidy_diagram_gets_no_suggestion() {
        let found = found("box p\nbox a\nbox b\np -> a\np -> b");
        assert!(found.lines.is_empty());
        assert_eq!(found.before, found.after);
    }

    #[test]
    fn a_crossing_diagram_gets_an_order_statement_that_removes_one() {
        let found = found(CROSSING);
        assert!(found.before > 0, "the case has to cross before it can be improved");
        assert!(found.after < found.before, "{} -> {}", found.before, found.after);
        assert!(found.lines.iter().all(|line| line.starts_with("order ")));
    }

    #[test]
    fn the_report_is_a_diff_of_pure_additions() {
        let found = found(CROSSING);
        let report = found.report("d.quad", CROSSING);
        assert!(!found.lines.is_empty(), "the case has to be improvable to have a diff");
        assert!(report.contains("--- d.quad"));
        assert!(report.lines().filter(|l| l.starts_with('+') && !l.starts_with("+++")).count() > 0);
        assert!(!report.lines().any(|l| l.starts_with('-') && !l.starts_with("---")));
    }

    #[test]
    fn what_it_proposes_is_what_the_compiler_then_measures() {
        // The count in the report is the count the source it proposes actually produces, so a
        // suggestion cannot promise something the compiler does not deliver.
        let found = found(CROSSING);
        let applied = format!("{CROSSING}{}\n", found.lines.join("\n"));
        let after = crossings(&applied, &Theme::default(), &FixedMetrics::new()).expect("compiles");
        assert_eq!(after, found.after);
    }

    #[test]
    fn a_parent_with_too_many_successors_is_named_rather_than_passed_over() {
        let mut source = String::from("box p\n");
        for index in 0..MOST_SUCCESSORS + 1 {
            source.push_str(&format!("box n{index}\np -> n{index}\n"));
        }
        assert_eq!(found(&source).skipped, vec!["p".to_string()]);
    }

    #[test]
    fn every_ordering_is_offered_once() {
        let items = vec![NodeId(0), NodeId(1), NodeId(2)];
        let orderings = permutations(&items);
        assert_eq!(orderings.len(), 6);
        let mut seen = orderings.clone();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 6);
    }
}
