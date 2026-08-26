//! The scalar types layout is allowed to use, and the whole-number arithmetic they need.
//!
//! There is no floating point here and no fractional constructor anywhere, so a coordinate
//! off the grid cannot be built. That is I1 held by the type rather than by an assertion.

use std::fmt;
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

/// Defines a newtype over `i32` with the arithmetic a coordinate needs and nothing more.
///
/// Division is deliberately absent: every quotient in this compiler either has a documented
/// rounding rule of its own or is a defect, so it may not be reached for by accident.
macro_rules! integer_scalar {
    ($(#[$meta:meta])* $name:ident, $unit:literal) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
        pub struct $name(pub i32);

        impl $name {
            pub const ZERO: Self = Self(0);

            /// The raw count. Named so a reader sees the unit leave the type system.
            pub const fn get(self) -> i32 {
                self.0
            }

            pub fn min(self, other: Self) -> Self {
                Self(self.0.min(other.0))
            }

            pub fn max(self, other: Self) -> Self {
                Self(self.0.max(other.0))
            }
        }

        impl Add for $name {
            type Output = Self;
            fn add(self, rhs: Self) -> Self {
                Self(self.0 + rhs.0)
            }
        }

        impl AddAssign for $name {
            fn add_assign(&mut self, rhs: Self) {
                self.0 += rhs.0;
            }
        }

        impl Sub for $name {
            type Output = Self;
            fn sub(self, rhs: Self) -> Self {
                Self(self.0 - rhs.0)
            }
        }

        impl SubAssign for $name {
            fn sub_assign(&mut self, rhs: Self) {
                self.0 -= rhs.0;
            }
        }

        impl Neg for $name {
            type Output = Self;
            fn neg(self) -> Self {
                Self(-self.0)
            }
        }

        impl Mul<i32> for $name {
            type Output = Self;
            fn mul(self, rhs: i32) -> Self {
                Self(self.0 * rhs)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}{}", self.0, $unit)
            }
        }
    };
}

integer_scalar!(
    /// A whole number of grid units, the `u` of section 4.1.
    Units,
    "u"
);

integer_scalar!(
    /// A whole number of tracks across the flow.
    Tracks,
    "tr"
);

integer_scalar!(
    /// A whole number of ranks along the flow.
    Ranks,
    "rk"
);

integer_scalar!(
    /// A length in thousandths of a point.
    ///
    /// Emission is the only place lengths appear, and it multiplies [`Units`] by the grid's
    /// unit, so output coordinates are exact integers rather than rounded floats.
    Points,
    "/1000pt"
);

impl Points {
    /// The longest length a theme or a source may name.
    ///
    /// Every length either of them names is page furniture — a type size, a leading, a grid unit,
    /// a rule width — and two inches is an order of magnitude past the largest one any diagram in
    /// the corpus uses. The ceiling is what keeps the products downstream inside a `Points`:
    /// shaping multiplies a glyph's font units by the size it is set at, and the band at the head
    /// of the page multiplies a size by a leading. A length is also greater than nothing, because
    /// every stage divides by the grid unit.
    pub const LONGEST: Self = Self(144_000);

    /// Whether this is a length a diagram can be drawn with, which the two readers of a written
    /// length hold their input to.
    pub fn is_drawable(self) -> bool {
        self.0 > 0 && self.0 <= Self::LONGEST.0
    }

    pub const fn from_pt(whole: i32) -> Self {
        Self(whole * 1000)
    }

    /// Renders as a decimal point value, trimmed, for a backend that writes text.
    pub fn to_pt_string(self) -> String {
        let (sign, n) = if self.0 < 0 { ("-", -self.0) } else { ("", self.0) };
        let frac = n % 1000;
        if frac == 0 {
            format!("{sign}{}", n / 1000)
        } else {
            let text = format!("{sign}{}.{:03}", n / 1000, frac);
            text.trim_end_matches('0').to_string()
        }
    }
}

/// The largest root whose square an `i64` holds.
pub const LARGEST_ROOT: i64 = 3_037_000_499;

/// The whole part of a square root. A value of zero or below has a root of zero.
///
/// Newton's method, written out rather than taken from `i64::isqrt`, which needs a newer compiler
/// than the `rust-version` this workspace pins. It takes and returns `i64` because a caller that
/// wants a length finer than a whole unit scales its operands up before squaring them, and those
/// squares leave `i32` while the root still fits one.
pub fn isqrt(value: i64) -> i64 {
    if value <= 0 {
        return 0;
    }
    // The first guess is the value itself, held down to `LARGEST_ROOT`: neither sits below the
    // answer, and the cap keeps the first step inside an `i64`. Newton's converges from above.
    let mut root = value.min(LARGEST_ROOT);
    let mut next = (root + value / root) / 2;
    while next < root {
        root = next;
        next = (root + value / root) / 2;
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_stays_in_the_unit() {
        assert_eq!(Units(3) + Units(4), Units(7));
        assert_eq!(Units(3) - Units(4), Units(-1));
        let mut running = Units(10);
        running += Units(5);
        running -= Units(3);
        assert_eq!(running, Units(12));
        assert_eq!(Units(3) * 4, Units(12));
        assert_eq!(-Units(3), Units(-3));
    }

    #[test]
    fn debug_names_the_unit() {
        assert_eq!(format!("{:?}", Units(27)), "27u");
        assert_eq!(format!("{:?}", Tracks(2)), "2tr");
        assert_eq!(format!("{:?}", Ranks(-1)), "-1rk");
    }

    #[test]
    fn points_render_without_trailing_zeros() {
        assert_eq!(Points::from_pt(8).to_pt_string(), "8");
        assert_eq!(Points(8500).to_pt_string(), "8.5");
        assert_eq!(Points(8050).to_pt_string(), "8.05");
        assert_eq!(Points(-2500).to_pt_string(), "-2.5");
    }

    #[test]
    fn a_root_is_the_whole_part_and_never_the_one_above_it() {
        for value in [0i64, 1, 2, 3, 4, 8, 9, 15, 16, 468, 1_000_000, 2_000_000_000] {
            let root = isqrt(value);
            assert!(root * root <= value, "{root} squared passes {value}");
            assert!((root + 1) * (root + 1) > value, "{value} has room for {}", root + 1);
        }
    }

    /// A caller scales its operands up before squaring them, so the square runs far past `i32`.
    /// The largest root `i64` can hold the square of is the cap the first guess takes.
    #[test]
    fn a_square_too_large_for_i32_still_has_a_root() {
        let scaled = 12_000_000i64;
        assert_eq!(isqrt(scaled * scaled), scaled);
        assert_eq!(isqrt(LARGEST_ROOT * LARGEST_ROOT), LARGEST_ROOT);
        // The widest value of all. Without the cap the first step leaves `i64` here.
        assert_eq!(isqrt(i64::MAX), LARGEST_ROOT);
    }

    #[test]
    fn nothing_below_zero_has_a_root() {
        assert_eq!(isqrt(-1), 0);
        assert_eq!(isqrt(i64::MIN), 0);
    }
}
