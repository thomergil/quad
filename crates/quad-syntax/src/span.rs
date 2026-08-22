//! Byte ranges into the source, carried by every node so a diagnostic can point at it.

use std::ops::Range;

/// A half-open byte range into one source file.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn range(&self) -> Range<usize> {
        self.start..self.end
    }

    /// The smallest span covering both, for a construct built from several tokens.
    pub fn to(self, other: Span) -> Span {
        Span::new(self.start.min(other.start), self.end.max(other.end))
    }

    /// The one-based line and column the span opens at, for a message a person reads.
    pub fn line_column(&self, source: &str) -> (usize, usize) {
        let before = &source[..self.start.min(source.len())];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().map_or(1, |l| l.chars().count() + 1);
        (line, column)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_merge_to_cover_both() {
        assert_eq!(Span::new(3, 5).to(Span::new(9, 12)), Span::new(3, 12));
        assert_eq!(Span::new(9, 12).to(Span::new(3, 5)), Span::new(3, 12));
    }

    #[test]
    fn line_and_column_are_one_based() {
        let source = "row a b\nalong c d\n";
        assert_eq!(Span::new(0, 3).line_column(source), (1, 1));
        assert_eq!(Span::new(8, 14).line_column(source), (2, 1));
        assert_eq!(Span::new(15, 16).line_column(source), (2, 8));
    }
}
