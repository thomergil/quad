//! I10: ink is not geometry.

use crate::DifferentialInvariant;
use quad_model::{Layout, Violation};

/// I10. A role changes how its members are drawn and nothing else.
///
/// The compiler proves this by laying the diagram out a second time with every `role` statement
/// dropped and requiring identical coordinates. Layout is never handed the roles, so this
/// confirms what the types already guarantee rather than carrying the promise on its own.
pub struct InkIsNotGeometry;

impl DifferentialInvariant for InkIsNotGeometry {
    fn id(&self) -> &'static str {
        "I10"
    }

    fn check(&self, with_roles: &Layout, without_roles: &Layout) -> Result<(), Violation> {
        if with_roles.extent != without_roles.extent {
            return Err(Violation::new(self.id(), "dropping the roles changed the diagram's size"));
        }
        for (index, (a, b)) in
            with_roles.nodes.iter().zip(&without_roles.nodes).enumerate()
        {
            if a.rect != b.rect || a.page != b.page {
                return Err(Violation::new(
                    self.id(),
                    format!("dropping the roles moved node {index}"),
                ));
            }
        }
        for (index, (a, b)) in with_roles.edges.iter().zip(&without_roles.edges).enumerate() {
            if a.points != b.points {
                return Err(Violation::new(
                    self.id(),
                    format!("dropping the roles rerouted edge {index}"),
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::tidy;
    use quad_geom::Units;

    #[test]
    fn identical_geometry_passes() {
        assert!(InkIsNotGeometry.check(&tidy(), &tidy()).is_ok());
    }

    #[test]
    fn a_role_that_moved_a_box_is_caught() {
        let mut moved = tidy();
        moved.nodes[0].page.x += Units(1);
        assert_eq!(InkIsNotGeometry.check(&tidy(), &moved).expect_err("caught").invariant, "I10");
    }

    #[test]
    fn a_role_that_rerouted_an_edge_is_caught() {
        let mut rerouted = tidy();
        rerouted.edges[0].points[0].y += Units(1);
        assert!(InkIsNotGeometry.check(&tidy(), &rerouted).is_err());
    }
}
