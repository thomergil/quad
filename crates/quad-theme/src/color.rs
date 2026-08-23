//! A color, as three channels rather than as text.
//!
//! Every backend needs the channels — a PDF writes them as three numbers, TikZ as pgf's `rgb,255`
//! form, SVG as the hex it was written in — so reading the hex once and carrying the result is
//! what stops three parsers disagreeing about a malformed value. One of them used to write it
//! through unchanged while the other two quietly drew black.

use std::fmt;

/// A color in the sRGB the output formats take.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

/// The reason a written color could not be read.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NotAColor {
    pub written: String,
}

impl fmt::Display for NotAColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` is not a color; write one as `#rrggbb`", self.written)
    }
}

impl Color {
    pub const fn new(red: u8, green: u8, blue: u8) -> Color {
        Color { red, green, blue }
    }

    /// Reads `#rrggbb`, and refuses anything else rather than guessing at it.
    pub fn from_hex(written: &str) -> Result<Color, NotAColor> {
        let refuse = || NotAColor { written: written.to_string() };
        let digits = written.strip_prefix('#').ok_or_else(refuse)?;
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(refuse());
        }
        let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).map_err(|_| refuse());
        Ok(Color::new(channel(0)?, channel(2)?, channel(4)?))
    }

    /// The three channels as thousandths of full, which is what PDF takes.
    pub fn thousandths(self) -> [i32; 3] {
        [self.red, self.green, self.blue].map(|channel| channel as i32 * 1000 / 255)
    }
}

impl fmt::Display for Color {
    /// Written back as the `#rrggbb` it was read from, which is what SVG takes.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }
}

impl fmt::Debug for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hex_color_reads_as_its_channels() {
        assert_eq!(Color::from_hex("#1c1e22").expect("reads"), Color::new(0x1c, 0x1e, 0x22));
        assert_eq!(Color::from_hex("#FFFFFF").expect("reads"), Color::new(255, 255, 255));
    }

    #[test]
    fn it_writes_back_the_way_it_was_written() {
        assert_eq!(Color::from_hex("#1C1E22").expect("reads").to_string(), "#1c1e22");
    }

    #[test]
    fn anything_that_is_not_a_color_is_refused_rather_than_guessed_at() {
        for written in ["1c1e22", "#1c1e2", "#1c1e222", "#gggggg", "", "#", "red"] {
            let error = Color::from_hex(written).expect_err("must be refused");
            assert!(error.to_string().contains("#rrggbb"), "{written}");
        }
    }

    #[test]
    fn the_channels_come_out_as_thousandths_for_a_pdf() {
        assert_eq!(Color::new(255, 0, 128).thousandths(), [1000, 0, 501]);
    }
}
