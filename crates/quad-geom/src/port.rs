//! The port lattice of section 4.3.

use crate::scalar::Units;

/// The offsets, from a side's center, of `n` evenly spaced port slots on a side of `span`.
///
/// Section 4.3 gives the spacing as `⌊span/(n+1)⌋`. Three further conditions come from I1 and I6
/// and are met here rather than left to the caller: every offset is a whole number of
/// units, the run is symmetric about the center, and no two slots are the same point. An even
/// `n` puts slots at half-spacing either side of the center, so for an even `n` the spacing is
/// rounded down to an even number. Gaps stay equal, which is what I6 asks for; the run is merely
/// a unit or two tighter than the bound.
///
/// Returns an empty vector for `n == 0`. A side only reaches so far, so it seats only so many
/// slots: [`slots_fit`] says how many, and past that the slots stay distinct and reach past the
/// shape.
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

/// True where a side of `span` can seat `n` slots without one leaving the shape.
///
/// The tightest lattice puts its outermost slot `(n - 1) * spacing / 2` from the center, and
/// [`slot_spacing`] floors the spacing at two for an even `n` and one for an odd one. So an even
/// `n` is the binding case, and a side seats `span / 2 + 1` of them. Past that the lattice keeps
/// its slots whole, equal and distinct and lets them reach past the shape, which is the lesser of
/// the two failures: ports stacked on one point are two arrows drawn as one, and no later stage
/// can undo that.
pub fn slots_fit(span: Units, n: usize) -> bool {
    n <= (span.get() / 2 + 1) as usize
}

/// The gap between adjacent slots for `n` ports on a side of `span`.
///
/// Never zero. A short side carrying an even `n` rounded the nominal spacing down to nothing and
/// handed every port the side's center, and the routes leaving there were then drawn along one
/// line however the router chose their sides, and no later stage could undo it. The floor is the
/// tightest spacing each parity allows: one unit, or two where an even `n` needs the slots to
/// straddle the center.
fn slot_spacing(span: Units, n: usize) -> Units {
    let nominal = span.get() / (n as i32 + 1);
    if n % 2 == 0 {
        Units((nominal - nominal % 2).max(2))
    } else {
        Units(nominal.max(1))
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
                if !slots_fit(Units(span), n) {
                    continue;
                }
                let offsets = slot_offsets(Units(span), n);
                assert_eq!(offsets.len(), n);

                let gaps: Vec<i32> = offsets.windows(2).map(|w| (w[1] - w[0]).get()).collect();
                assert!(gaps.iter().all(|&g| g == gaps[0]), "span {span}, n {n}: {gaps:?}");

                let first = offsets[0].get();
                let last = offsets[n - 1].get();
                assert_eq!(first, -last, "span {span}, n {n}: not symmetric");

                let half = span / 2;
                assert!(offsets.iter().all(|o| o.get().abs() <= half), "span {span}, n {n}");

                // Two ports on one point are two routes leaving one place, and the runs out of
                // it are drawn as one line. A gap of zero would put two slots on one point, so
                // this is the assertion that holds the spacing above zero.
                let mut distinct = offsets.clone();
                distinct.dedup();
                assert_eq!(distinct.len(), n, "span {span}, n {n}: slots share a point");
            }
        }
    }

    #[test]
    fn no_lattice_ever_puts_two_slots_on_one_point() {
        // Unconditional, unlike the on-the-side bound above: `slots_fit` says how many slots a
        // side seats, and past that the slots reach past the shape rather than stacking. Two on
        // one point are two arrows drawn as one, which no later stage can undo.
        for span in 1..=120 {
            for n in 1..=8 {
                let offsets = slot_offsets(Units(span), n);
                let mut distinct = offsets.clone();
                distinct.dedup();
                assert_eq!(distinct.len(), n, "span {span}, n {n}: {offsets:?}");
            }
        }
    }

    #[test]
    fn a_side_seats_as_many_slots_as_it_reaches_for() {
        // A one-track box is eight units tall under the house grid, and its cross sides seat
        // four ports. Asking for a fifth is what the caller has to weigh, not what this rounds
        // away.
        assert!(slots_fit(Units(8), 4));
        assert!(!slots_fit(Units(8), 6));
        assert!(slots_fit(Units(24), 8));
    }

    #[test]
    fn a_short_side_spaces_an_even_fan_rather_than_stacking_it() {
        // The nominal spacing here rounds to nothing, and every port took the side's center.
        assert_eq!(slot_offsets(Units(8), 4), vec![Units(-3), Units(-1), Units(1), Units(3)]);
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
