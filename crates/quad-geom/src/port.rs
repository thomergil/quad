//! The port lattice of section 4.3.

use crate::scalar::Units;

/// The offsets, from a side's center, of `n` evenly spaced port slots on a side of `span`.
///
/// Section 4.3 gives the spacing as `⌊span/(n+1)⌋`. Two further conditions come from I1 and I6
/// and are met here rather than left to the caller: every offset is a whole number of units,
/// and the run is symmetric about the center. An even `n` puts slots at half-spacing either
/// side of the center, so for an even `n` the spacing is rounded down to an even number. Gaps
/// stay equal, which is what I6 asks for; the run is merely a unit or two tighter than the
/// bound.
///
/// Returns an empty vector for `n == 0`.
pub fn slot_offsets(span: Units, n: usize) -> Vec<Units> {
    if n == 0 {
        return Vec::new();
    }
    let spacing = slot_spacing(span, n);
    (0..n)
        .map(|k| {
            let steps_from_center = 2 * k as i32 - (n as i32 - 1);
            let doubled = steps_from_center * spacing.get();
            debug_assert_eq!(doubled % 2, 0, "slot spacing must keep every offset whole");
            Units(doubled / 2)
        })
        .collect()
}

/// The gap between adjacent slots for `n` ports on a side of `span`.
fn slot_spacing(span: Units, n: usize) -> Units {
    let nominal = span.get() / (n as i32 + 1);
    if n % 2 == 0 {
        Units(nominal - nominal % 2)
    } else {
        Units(nominal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every property I6 states, checked over the whole plausible range at once.
    #[test]
    fn the_lattice_is_whole_equal_and_centerd() {
        for span in 4..=120 {
            for n in 1..=8 {
                let offsets = slot_offsets(Units(span), n);
                assert_eq!(offsets.len(), n);

                let gaps: Vec<i32> = offsets.windows(2).map(|w| (w[1] - w[0]).get()).collect();
                assert!(gaps.iter().all(|&g| g == gaps[0]), "span {span}, n {n}: {gaps:?}");

                let first = offsets[0].get();
                let last = offsets[n - 1].get();
                assert_eq!(first, -last, "span {span}, n {n}: not symmetric");

                let half = span / 2;
                assert!(offsets.iter().all(|o| o.get().abs() <= half), "span {span}, n {n}");
            }
        }
    }

    #[test]
    fn one_edge_takes_the_center_slot() {
        assert_eq!(slot_offsets(Units(24), 1), vec![Units(0)]);
    }

    #[test]
    fn the_documented_case_matches_the_worked_figures() {
        // A 24u side carrying two edges: spacing 8, so slots sit 4u either side of center.
        assert_eq!(slot_offsets(Units(24), 2), vec![Units(-4), Units(4)]);
        // Four edges: spacing 4, symmetric about the center with no slot on it.
        assert_eq!(slot_offsets(Units(24), 4), vec![Units(-6), Units(-2), Units(2), Units(6)]);
    }

    #[test]
    fn no_slots_for_a_side_no_edge_touches() {
        assert!(slot_offsets(Units(24), 0).is_empty());
    }
}
