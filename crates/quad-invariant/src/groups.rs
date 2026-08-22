//! I11: groups.

use crate::Invariant;
use quad_model::{Layout, NodeId, Violation};

/// I11. A group's region holds its members and nothing else.
///
/// Section 5.4 places a group as one unit with its members contiguous. Read back from the
/// finished geometry that says: nothing the group does not hold overlaps the region drawn round
/// it. A node that merely touches the rule is outside it, because the region already carries the
/// gutter of clearance the rule is drawn at.
pub struct Groups;

impl Invariant for Groups {
    fn id(&self) -> &'static str {
        "I11"
    }

    fn check(&self, layout: &Layout) -> Result<(), Violation> {
        for group in &layout.groups {
            for (index, node) in layout.nodes.iter().enumerate() {
                if group.members.contains(&NodeId(index as u32)) {
                    continue;
                }
                let (a, b) = (group.page, node.page);
                if a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom() {
                    return Err(Violation::new(
                        self.id(),
                        format!(
                            "node {index} at {:?} lies inside group {} at {:?}, and is not one \
                             of its members",
                            node.page, group.group.0, group.page
                        ),
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Builder;

    #[test]
    fn a_group_holding_its_two_neighbours_is_tidy() {
        let layout = Builder::new(1, 3).node(0, 0, 0, 1).node(0, 0, 1, 1).group(&[0, 1]).build();
        assert!(Groups.check(&layout).is_ok());
    }

    #[test]
    fn a_node_between_two_members_is_caught() {
        // The two members straddle a node that belongs to no group, so the region drawn round
        // them encloses it and the diagram says something it does not mean.
        let layout = Builder::new(1, 3)
            .node(0, 0, 0, 1)
            .node(0, 0, 1, 1)
            .node(0, 0, 2, 1)
            .group(&[0, 2])
            .build();
        let error = Groups.check(&layout).expect_err("the outsider must be caught");
        assert_eq!(error.invariant, "I11");
    }

    #[test]
    fn a_node_beside_a_group_is_outside_it() {
        // The region already carries its gutter of clearance, so touching the rule is outside.
        let layout = Builder::new(1, 3)
            .node(0, 0, 0, 1)
            .node(0, 0, 1, 1)
            .node(0, 0, 2, 1)
            .group(&[0, 1])
            .build();
        assert!(Groups.check(&layout).is_ok());
    }

    #[test]
    fn a_diagram_with_no_group_has_nothing_to_check() {
        assert!(Groups.check(&crate::fixture::tidy()).is_ok());
    }
}
