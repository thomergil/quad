//! I1 to I4: the grid, uniform footprints, constant gutters, and rhythm.

use crate::Invariant;
use indexmap::IndexMap;
use quad_geom::Units;
use quad_model::{Layout, Violation};

/// I1. Every coordinate in the output is a whole multiple of `u`.
///
/// Layout carries [`Units`], which has no fractional constructor, so this holds by construction
/// upstream. This checks the one place it could still be lost: the conversion into
/// output lengths must be an exact multiple of the unit rather than a rounded one.
pub struct Grid;

impl Invariant for Grid {
    fn id(&self) -> &'static str {
        "I1"
    }

    fn check(&self, layout: &Layout) -> Result<(), Violation> {
        let unit = layout.grid.unit.get();
        if unit <= 0 {
            return Err(Violation::new(self.id(), "the grid unit is not a positive length"));
        }
        for coordinate in every_coordinate(layout) {
            let length = layout.grid.to_points(coordinate).get();
            if length % unit != 0 {
                return Err(Violation::new(
                    self.id(),
                    format!("{coordinate:?} converts to {length} thousandths, off the unit"),
                ));
            }
        }
        Ok(())
    }
}

/// I2. All nodes of one kind have identical footprints, except where `covers` set the extent.
pub struct UniformSize;

impl Invariant for UniformSize {
    fn id(&self) -> &'static str {
        "I2"
    }

    fn check(&self, layout: &Layout) -> Result<(), Violation> {
        let mut footprint_of_kind: IndexMap<u32, (i32, i32)> = IndexMap::new();
        for (index, node) in layout.nodes.iter().enumerate() {
            if node.covers.is_some() {
                continue;
            }
            let footprint = (node.rect.track_span.get(), node.rect.rank_span.get());
            match footprint_of_kind.get(&node.kind.0) {
                Some(&first) if first != footprint => {
                    return Err(Violation::new(
                        self.id(),
                        format!(
                            "node {index} of kind {} spans {footprint:?} where another of its \
                             kind spans {first:?}",
                            node.kind.0
                        ),
                    ))
                }
                Some(_) => {}
                None => {
                    footprint_of_kind.insert(node.kind.0, footprint);
                }
            }
        }
        Ok(())
    }
}

/// I3. Every gap between adjacent cells is exactly the gutter, as a value rather than a minimum.
///
/// The check recomputes each node's page rectangle from its axis coordinates and the grid. A
/// node nudged by a hand-fixed exception no longer matches what the grid says it should be, and
/// a diagram whose every node matches has constant gutters by the arithmetic of section 4.1.
pub struct ConstantGutters;

impl Invariant for ConstantGutters {
    fn id(&self) -> &'static str {
        "I3"
    }

    fn check(&self, layout: &Layout) -> Result<(), Violation> {
        for (index, node) in layout.nodes.iter().enumerate() {
            let expected = layout.page_of(node.rect);
            if expected != node.page {
                return Err(Violation::new(
                    self.id(),
                    format!(
                        "node {index} sits at {:?}, where its tracks put it at {expected:?}",
                        node.page
                    ),
                ));
            }
        }
        Ok(())
    }
}

/// I4. Ranks sit at whole multiples of their axis pitch from the diagram's first rank, and
/// consecutive ranks are equidistant.
pub struct Rhythm;

impl Invariant for Rhythm {
    fn id(&self) -> &'static str {
        "I4"
    }

    fn check(&self, layout: &Layout) -> Result<(), Violation> {
        let pitch = layout.flow.along_pitch(&layout.grid).get();
        if pitch <= 0 {
            return Err(Violation::new(self.id(), "the rank pitch is not positive"));
        }
        let origin = layout.origin();
        let origin = if layout.flow.0.is_vertical() { origin.y } else { origin.x };
        for (index, node) in layout.nodes.iter().enumerate() {
            let page = if layout.flow.0.is_vertical() { node.page.y } else { node.page.x };
            let along = page - origin;
            if along.get() % pitch != 0 {
                return Err(Violation::new(
                    self.id(),
                    format!("node {index} starts {along:?} into the diagram, which is not a \
                             multiple of the {pitch}u rank pitch"),
                ));
            }
        }
        Ok(())
    }
}

fn every_coordinate(layout: &Layout) -> impl Iterator<Item = Units> + '_ {
    let nodes = layout.nodes.iter().flat_map(|n| {
        [n.page.x, n.page.y, n.page.width, n.page.height]
    });
    let edges = layout
        .edges
        .iter()
        .flat_map(|e| e.points.iter().flat_map(|p| [p.x, p.y]));
    nodes.chain(edges)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{tidy, Builder};
    use quad_geom::{Direction, Units};

    #[test]
    fn a_tidy_diagram_satisfies_all_four() {
        for invariant in [
            &Grid as &dyn Invariant,
            &UniformSize,
            &ConstantGutters,
            &Rhythm,
        ] {
            invariant.check(&tidy()).unwrap_or_else(|e| panic!("{} rejected tidy geometry: {e}", invariant.id()));
        }
    }

    #[test]
    fn i2_catches_a_second_footprint_inside_one_kind() {
        let mut layout = Builder::new(2, 3).node(0, 0, 0, 1).node(0, 1, 0, 2).build();
        assert!(UniformSize.check(&layout).is_err(), "two spans in one kind must be caught");
        // The same two footprints are allowed once one of them was set by `covers`.
        layout.nodes[1].covers = Some(quad_syntax::Span::new(0, 1));
        assert!(UniformSize.check(&layout).is_ok());
    }

    #[test]
    fn i3_catches_a_node_nudged_off_its_tracks() {
        let mut layout = tidy();
        layout.nodes[1].page.x += Units(1);
        let error = ConstantGutters.check(&layout).expect_err("a nudge must be caught");
        assert_eq!(error.invariant, "I3");
    }

    #[test]
    fn i3_catches_a_gutter_widened_for_one_pair_only() {
        let mut layout = tidy();
        layout.nodes[1].page.y += Units(2);
        assert!(ConstantGutters.check(&layout).is_err());
    }

    #[test]
    fn i4_catches_a_rank_off_the_rhythm() {
        let mut layout = tidy();
        layout.nodes[1].page.y += Units(1);
        assert!(Rhythm.check(&layout).is_err());
    }

    #[test]
    fn i1_catches_a_unit_that_cannot_divide_the_output() {
        let mut layout = tidy();
        layout.grid.unit = quad_geom::Points(0);
        assert!(Grid.check(&layout).is_err());
    }

    #[test]
    fn the_checks_hold_for_every_flow_direction() {
        for direction in [Direction::Down, Direction::Right, Direction::Up, Direction::Left] {
            let layout = Builder::new(2, 2)
                .flowing(direction)
                .node(0, 0, 0, 1)
                .node(0, 1, 1, 1)
                .build();
            for invariant in all_four() {
                invariant
                    .check(&layout)
                    .unwrap_or_else(|e| panic!("{direction:?}: {} rejected it: {e}", invariant.id()));
            }
        }
    }

    fn all_four() -> Vec<&'static dyn Invariant> {
        vec![&Grid, &UniformSize, &ConstantGutters, &Rhythm]
    }
}
