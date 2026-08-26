//! I12: the band at the head of the page, where the diagram's name sits.

use crate::Invariant;
use quad_geom::Units;
use quad_model::{Layout, Violation};

/// I12. The band at the head of the page holds the diagram's name and nothing else.
///
/// Section 4.4 puts the name in a band of its own at the top of the page and starts everything
/// the diagram draws below it. This check reads that back from the finished geometry, in both
/// directions: the name's own line lies inside the band, and no node, route, region, band or
/// label has a coordinate above the band's foot. A diagram that does not name itself has no
/// band, so the page carries no room it does not use.
pub struct TitleBand;

impl Invariant for TitleBand {
    fn id(&self) -> &'static str {
        "I12"
    }

    fn check(&self, layout: &Layout) -> Result<(), Violation> {
        let band = layout.title_band;
        if layout.title.is_none() && band != Units::ZERO {
            return Err(Violation::new(
                self.id(),
                format!("the page reserves a {band:?} band for a name the diagram does not have"),
            ));
        }
        if layout.title.is_some() && band <= Units::ZERO {
            return Err(Violation::new(
                self.id(),
                format!("the diagram names itself and the page reserves {band:?} for the name"),
            ));
        }
        if band == Units::ZERO {
            return Ok(());
        }
        // The band holds the name: the other half of what this invariant is named for, and the
        // half a checker reading only what is above the foot would pass.
        match layout.title_at {
            None => {
                return Err(Violation::new(
                    self.id(),
                    format!("the page reserves a {band:?} band and the name sits nowhere in it"),
                ))
            }
            Some(at) if at.y <= Units::ZERO || at.y >= band => {
                return Err(Violation::new(
                    self.id(),
                    format!("the name is set at {:?}, outside the {band:?} band it has", at.y),
                ))
            }
            Some(_) => {}
        }
        match drawn(layout).find(|(_, top)| *top < band) {
            Some((mark, top)) => Err(Violation::new(
                self.id(),
                format!("{mark} stands at {top:?}, inside the {band:?} band the name sits in"),
            )),
            None => Ok(()),
        }
    }
}

/// Every mark the diagram makes, named, with the topmost page coordinate it reaches.
///
/// A label counts: it is set at the point it is given and the page has to hold it, so a label in
/// the name's band is caught even where the route or band it names keeps clear of it. The name
/// itself is not here — the check reads `title_at` on its own, because a band is judged by
/// holding that one mark and excluding every other.
fn drawn(layout: &Layout) -> impl Iterator<Item = (Mark, Units)> + '_ {
    let nodes = layout
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (Mark::Node(index), node.page.y));
    let edges = layout.edges.iter().enumerate().flat_map(|(index, edge)| {
        edge.points
            .iter()
            .map(move |point| (Mark::Edge(index), point.y))
            .chain(edge.label_at.map(move |at| (Mark::EdgeLabel(index), at.y)))
    });
    let groups = layout.groups.iter().flat_map(|group| {
        let index = group.group.0;
        [(Mark::Group(index), group.page.y)]
            .into_iter()
            .chain(group.label_at.map(move |at| (Mark::GroupLabel(index), at.y)))
    });
    let lanes = layout.lanes.iter().flat_map(|lane| {
        let index = lane.lane.0;
        [(Mark::Lane(index), lane.page.y)]
            .into_iter()
            .chain(lane.label_at.map(move |at| (Mark::LaneTitle(index), at.y)))
    });
    nodes.chain(edges).chain(groups).chain(lanes)
}

/// One thing the diagram draws, named the way the violation reports it.
///
/// A discriminant rather than a string, so the passing path — every diagram the compiler emits —
/// names nothing.
enum Mark {
    Node(usize),
    Edge(usize),
    EdgeLabel(usize),
    Group(u32),
    GroupLabel(u32),
    Lane(u32),
    LaneTitle(u32),
}

impl std::fmt::Display for Mark {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Node(at) => write!(out, "node {at}"),
            Self::Edge(at) => write!(out, "edge {at}"),
            Self::EdgeLabel(at) => write!(out, "the label on edge {at}"),
            Self::Group(at) => write!(out, "group {at}"),
            Self::GroupLabel(at) => write!(out, "the label on group {at}"),
            Self::Lane(at) => write!(out, "lane {at}"),
            Self::LaneTitle(at) => write!(out, "the title on lane {at}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{tidy, Builder};
    use quad_geom::PagePoint;

    /// Two nodes a rank apart, with a band reserved at the head of the page for the name.
    fn named() -> Layout {
        Builder::new(2, 1).node(0, 0, 0, 1).node(0, 1, 0, 1).edge(0, 1).named(8).build()
    }

    #[test]
    fn a_named_diagram_that_keeps_out_of_its_own_band_is_tidy() {
        TitleBand.check(&named()).expect("nothing is drawn in the band");
    }

    #[test]
    fn a_diagram_with_no_name_and_no_band_is_tidy() {
        TitleBand.check(&tidy()).expect("no name, no band, nothing to check");
    }

    #[test]
    fn room_reserved_for_a_name_the_diagram_does_not_have_is_caught() {
        let mut layout = tidy();
        layout.title_band = Units(8);
        let error = TitleBand.check(&layout).expect_err("the unused band must be caught");
        assert_eq!(error.invariant, "I12");
    }

    #[test]
    fn a_name_with_no_band_to_sit_in_is_caught() {
        let mut layout = named();
        layout.title_band = Units::ZERO;
        let error = TitleBand.check(&layout).expect_err("the missing band must be caught");
        assert_eq!(error.invariant, "I12");
    }

    #[test]
    fn a_band_reserved_backwards_is_caught() {
        let mut layout = named();
        layout.title_band = Units(-1);
        let error = TitleBand.check(&layout).expect_err("a band of less than nothing must be caught");
        assert_eq!(error.invariant, "I12");
    }

    #[test]
    fn a_name_set_below_its_own_band_is_caught() {
        let mut layout = named();
        layout.title_at = Some(PagePoint { x: Units::ZERO, y: layout.title_band });
        let error = TitleBand.check(&layout).expect_err("the name outside its band must be caught");
        assert_eq!(error.invariant, "I12");
    }

    #[test]
    fn a_name_set_on_the_page_edge_is_caught() {
        let mut layout = named();
        layout.title_at = Some(PagePoint { x: Units::ZERO, y: Units::ZERO });
        let error = TitleBand.check(&layout).expect_err("the name on the edge must be caught");
        assert_eq!(error.invariant, "I12");
    }

    #[test]
    fn a_band_with_the_name_nowhere_in_it_is_caught() {
        let mut layout = named();
        layout.title_at = None;
        let error = TitleBand.check(&layout).expect_err("the placeless name must be caught");
        assert_eq!(error.invariant, "I12");
    }

    #[test]
    fn a_node_nudged_up_into_the_band_is_caught() {
        let mut layout = named();
        layout.nodes[0].page.y = layout.title_band - Units(1);
        let error = TitleBand.check(&layout).expect_err("the node in the band must be caught");
        assert_eq!(error.invariant, "I12");
    }

    #[test]
    fn a_route_that_turns_through_the_band_is_caught() {
        let mut layout = named();
        layout.edges[0].points[0].y = Units::ZERO;
        let error = TitleBand.check(&layout).expect_err("the route through the band must be caught");
        assert_eq!(error.invariant, "I12");
    }

    /// A label is set at the point it is given, so one in the band is the defect even where the
    /// route it names keeps clear.
    #[test]
    fn a_label_alone_in_the_band_is_caught() {
        let mut layout = named();
        layout.edges[0].label_at = Some(PagePoint { x: Units::ZERO, y: Units(1) });
        let error = TitleBand.check(&layout).expect_err("the label in the band must be caught");
        assert_eq!(error.invariant, "I12");
    }
}
