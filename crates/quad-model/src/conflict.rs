//! The refusals the compiler makes, and how it says them.

use quad_syntax::Span;
use std::fmt;

/// Two statements that cannot both hold.
///
/// I8 says the compiler fails rather than emitting an untidy diagram, and that every failure
/// names the conflict and the two statements behind it. This type is that promise: a conflict
/// cannot be constructed without both spans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub kind: ConflictKind,
    /// The place the first of the two statements is written.
    pub first: Span,
    /// The place the second is written. Equal to `first` only for a statement in conflict with
    /// itself, such as a `between` naming its own subject.
    pub second: Span,
}

impl Conflict {
    pub fn new(kind: ConflictKind, first: Span, second: Span) -> Self {
        Self { kind, first, second }
    }
}

/// The shapes a conflict comes in. Every one names the thing the two statements disagree about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConflictKind {
    UnknownName { name: String },
    DeclaredTwice { name: String },
    NodeInTwoLanes { node: String },
    GroupAcrossLanes { group: String },
    SpansNotAscending { kind: String },
    ApartNeedsAtLeastOneLine { first: String, second: String },
    BetweenNamesItsSubject { subject: String },
    CoversNamesItsSubject { subject: String },
    LabelTooLongForKind { kind: String, node: String },
    CoveredNodesNotReachable { subject: String },
    BetweenCentreFallsInAGutter { subject: String },
    SameStepCannotAllHold { node: String },
    ApartCannotHold { first: String, second: String, tracks: i32 },
    SelfLoopNeedsTwoSides { node: String },
    ClaimedByTwoGroups { member: String },
    GroupHoldsItself { group: String },
    LaneCannotHold { node: String, lane: String },
    ColumnCannotHold { first: String, second: String },
    EdgeNamesAnEmptyGroup { group: String },
    NotANode { name: String, is: &'static str },
    LoopOnAGroup { group: String },
}

impl fmt::Display for ConflictKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConflictKind::UnknownName { name } => {
                write!(f, "nothing in this file is called `{name}`")
            }
            ConflictKind::DeclaredTwice { name } => {
                write!(f, "`{name}` is declared twice")
            }
            ConflictKind::NodeInTwoLanes { node } => {
                write!(f, "`{node}` belongs to two lanes")
            }
            ConflictKind::GroupAcrossLanes { group } => write!(
                f,
                "the group `{group}` is placed as one unit, so its members cannot be spread \
                 across two lanes"
            ),
            ConflictKind::SpansNotAscending { kind } => write!(
                f,
                "the spans of kind `{kind}` are read in ascending order, smallest that fits first"
            ),
            ConflictKind::ApartNeedsAtLeastOneLine { first, second } => write!(
                f,
                "`{first}` and `{second}` cannot be fewer than one line apart"
            ),
            ConflictKind::BetweenNamesItsSubject { subject } => {
                write!(f, "`{subject}` cannot be placed between itself and anything else")
            }
            ConflictKind::ClaimedByTwoGroups { member } => {
                write!(f, "`{member}` is claimed by two groups, and belongs to one")
            }
            ConflictKind::ColumnCannotHold { first, second } => write!(
                f,
                "`{first}` and `{second}` cannot both take one track, so this `sameline` cannot \
                 hold"
            ),
            ConflictKind::LaneCannotHold { node, lane } => write!(
                f,
                "`{node}` cannot sit where this puts it and stay in lane `{lane}`"
            ),
            ConflictKind::GroupHoldsItself { group } => {
                write!(f, "`{group}` is written inside itself")
            }
            ConflictKind::EdgeNamesAnEmptyGroup { group } => {
                write!(f, "`{group}` holds no nodes, so an edge naming it has nothing to reach")
            }
            ConflictKind::LoopOnAGroup { group } => write!(
                f,
                "a loop leaves one side of a node and comes back by another, and `{group}` is a \
                 group rather than a node"
            ),
            ConflictKind::NotANode { name, is } => {
                write!(f, "`{name}` is {is}, and this statement names nodes")
            }
            ConflictKind::SelfLoopNeedsTwoSides { node } => write!(
                f,
                "a loop on `{node}` leaves by one side and comes back by another facing a \
                 different way; these two face the same way"
            ),
            ConflictKind::CoversNamesItsSubject { subject } => {
                write!(f, "`{subject}` cannot cover itself")
            }
            ConflictKind::LabelTooLongForKind { kind, node } => write!(
                f,
                "the label on `{node}` does not fit the widest span kind `{kind}` may take"
            ),
            ConflictKind::CoveredNodesNotReachable { subject } => write!(
                f,
                "`{subject}` cannot cover nodes that sit outside the block it would span"
            ),
            ConflictKind::BetweenCentreFallsInAGutter { subject } => write!(
                f,
                "the centre of the nodes `{subject}` sits between falls in a gutter, where there \
                 is no track to put it on"
            ),
            ConflictKind::SameStepCannotAllHold { node } => write!(
                f,
                "the `samestep` statements naming `{node}` cannot all hold: each pushes the other later"
            ),
            ConflictKind::ApartCannotHold { first, second, tracks } => write!(
                f,
                "`{first}` and `{second}` cannot be exactly {tracks} lines apart and satisfy \
                 everything else asked of them"
            ),
        }
    }
}

/// A failed invariant, which is a compiler bug rather than a user error.
///
/// Keeping this a different type from [`Conflict`] is what stops the two being confused: a
/// conflict is something the source got wrong, a violation is something this program got wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    /// The invariant, as `DESIGN.md` numbers it.
    pub invariant: &'static str,
    pub detail: String,
}

impl Violation {
    pub fn new(invariant: &'static str, detail: impl Into<String>) -> Self {
        Self { invariant, detail: detail.into() }
    }
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} does not hold on the finished geometry: {}. This is a bug in quadc.",
            self.invariant, self.detail
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conflict_reads_as_a_sentence_naming_the_thing() {
        let kind = ConflictKind::ColumnCannotHold {
            first: "ingest".into(),
            second: "publish".into(),
        };
        assert_eq!(
            kind.to_string(),
            "`ingest` and `publish` cannot both take one track, so this `sameline` cannot hold"
        );
    }

    #[test]
    fn a_violation_says_it_is_a_compiler_bug() {
        let violation = Violation::new("I3", "two different horizontal gaps");
        assert!(violation.to_string().contains("bug in quadc"));
    }
}
