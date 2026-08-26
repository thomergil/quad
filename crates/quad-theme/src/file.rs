//! Reading a theme from a file.
//!
//! Section 5.3 puts the grid and the role map in the theme rather than in the source, so this is
//! where a project says what its diagrams look like. Three kinds of table — `[grid]` for the
//! measurements, `[style]` for the look, `[role.<name>]` for the look of one named thing — and
//! nothing else; the role named `default` is the ink everything falls back to, so an unnamed role
//! and an unknown one are the same case.
//!
//! Every value is checked as it is read and a bad one is refused by name. A theme is edited by a
//! person, so the failure has to say which key in which table and what would have been right.

use crate::color::Color;
use crate::theme::{Ink, LoopStyle, Theme, Tightness};
use quad_geom::{Points, Units};
use std::fmt;
use toml::{Table, Value};

/// The reason a theme could not be read.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ThemeError {
    /// Where in the file the trouble is, as a person would name it: `role.error.stroke`.
    pub at: String,
    pub why: String,
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.at.is_empty() {
            f.write_str(&self.why)
        } else {
            write!(f, "{}: {}", self.at, self.why)
        }
    }
}

impl std::error::Error for ThemeError {}

impl Theme {
    /// Reads a theme, starting from the house one and overriding what the file names.
    ///
    /// A file that says nothing about a value keeps the default, so a theme can be three lines.
    pub fn from_toml(text: &str) -> Result<Theme, ThemeError> {
        let table: Table = text.parse().map_err(|error: toml::de::Error| ThemeError {
            at: String::new(),
            why: error.message().to_string(),
        })?;

        let mut theme = Theme::default();
        for (key, value) in &table {
            match key.as_str() {
                "grid" => read_grid(&mut theme, section(key, value)?)?,
                "style" => read_style(&mut theme, section(key, value)?)?,
                "role" => read_roles(&mut theme, section(key, value)?)?,
                other => {
                    return Err(ThemeError {
                        at: other.to_string(),
                        why: "a theme holds `[grid]`, `[style]` and `[role.<name>]` tables".into(),
                    })
                }
            }
        }
        Ok(theme)
    }
}

fn section<'a>(key: &str, value: &'a Value) -> Result<&'a Table, ThemeError> {
    value.as_table().ok_or_else(|| ThemeError {
        at: key.to_string(),
        why: "this has to be a table".into(),
    })
}

fn read_grid(theme: &mut Theme, grid: &Table) -> Result<(), ThemeError> {
    // The leading, the size an edge label is set at and the size the diagram's name is set at
    // follow the type size, so a theme that asks for larger type does not have to restate them.
    // A theme that names one of them outright means it, so those are applied after the scaling
    // rather than before.
    let (mut leading, mut label, mut title) = (None, None, None);
    for (key, value) in grid {
        let at = || format!("grid.{key}");
        match key.as_str() {
            "unit" => theme.grid.unit = length(&at(), value)?,
            "gutter" => theme.grid.gutter = tracks(&at(), value)?,
            "rhythm" => theme.grid.rhythm = tracks(&at(), value)?,
            "cell" => {
                let pair = value.as_array().filter(|pair| pair.len() == 2).ok_or_else(|| {
                    ThemeError {
                        at: at(),
                        why: "a cell is its width and height in units, as `[24, 8]`".into(),
                    }
                })?;
                theme.grid.cell_width = tracks(&at(), &pair[0])?;
                theme.grid.cell_height = tracks(&at(), &pair[1])?;
            }
            "face" => theme.face_family = text(&at(), value)?,
            "size" => {
                let size = length(&at(), value)?;
                let scale = |length: Points| {
                    Points(length.get() * size.get() / theme.face_size.get().max(1))
                };
                theme.leading = scale(theme.leading);
                theme.label_size = scale(theme.label_size);
                theme.title_size = scale(theme.title_size);
                theme.face_size = size;
            }
            "leading" => leading = Some(length(&at(), value)?),
            "label" => label = Some(length(&at(), value)?),
            "title" => title = Some(length(&at(), value)?),
            other => {
                return Err(ThemeError {
                    at: format!("grid.{other}"),
                    why: "a grid names `unit`, `cell`, `gutter`, `rhythm`, `face`, `size`, \
                          `leading`, `label` or `title`"
                        .into(),
                })
            }
        }
    }
    theme.leading = leading.unwrap_or(theme.leading);
    theme.label_size = label.unwrap_or(theme.label_size);
    theme.title_size = title.unwrap_or(theme.title_size);
    Ok(())
}

fn read_style(theme: &mut Theme, style: &Table) -> Result<(), ThemeError> {
    for (key, value) in style {
        let at = format!("style.{key}");
        match key.as_str() {
            "lane" => theme.style.lane = color(&at, value)?,
            "page" => theme.style.page = color(&at, value)?,
            "group" => theme.style.group = color(&at, value)?,
            "rule" => theme.style.rule_width = length(&at, value)?.get(),
            "dash" => theme.style.rule_dash = length(&at, value)?.get(),
            "loops" => theme.style.loops = loop_style(&at, value)?,
            "corners" => theme.style.corners = tightness(&at, value)?,
            _ => {
                return Err(ThemeError {
                    at,
                    why: "the style names `lane`, `page`, `group`, `rule`, `dash`, `loops` \
                          or `corners`"
                        .into(),
                })
            }
        }
    }
    Ok(())
}

fn loop_style(at: &str, value: &Value) -> Result<LoopStyle, ThemeError> {
    let written = value.as_str().ok_or_else(|| ThemeError {
        at: at.into(),
        why: "a loop style is written as text".into(),
    })?;
    LoopStyle::from_name(written).ok_or_else(|| ThemeError {
        at: at.into(),
        why: format!("`{written}` is not a loop style; write `square` or `round`"),
    })
}

/// The share of a corner a route keeps, from a square one down to none of it.
fn tightness(at: &str, value: &Value) -> Result<Tightness, ThemeError> {
    let range = format!("between {} and {}", Tightness::BARE.get(), Tightness::SQUARE.get());
    let written = value.as_integer().ok_or_else(|| ThemeError {
        at: at.into(),
        why: format!("a share of a corner is written as a whole number {range}"),
    })?;
    Tightness::from_share(written).ok_or_else(|| ThemeError {
        at: at.into(),
        why: format!("`{written}` is not a share of a corner; write one {range}"),
    })
}

fn read_roles(theme: &mut Theme, roles: &Table) -> Result<(), ThemeError> {
    for (name, value) in roles {
        let ink = read_ink(name, theme.ink(name).clone(), section(&format!("role.{name}"), value)?)?;
        if name == "default" {
            theme.default_ink = ink;
        } else {
            match theme.roles.iter_mut().find(|(known, _)| known == name) {
                Some((_, known)) => *known = ink,
                None => theme.roles.push((name.clone(), ink)),
            }
        }
    }
    Ok(())
}

fn read_ink(name: &str, mut ink: Ink, table: &Table) -> Result<Ink, ThemeError> {
    for (key, value) in table {
        let at = || format!("role.{name}.{key}");
        match key.as_str() {
            "stroke" => ink.stroke = color(&at(), value)?,
            "fill" => ink.fill = color(&at(), value)?,
            "text" => ink.text = color(&at(), value)?,
            "width" => ink.stroke_width = length(&at(), value)?.get(),
            "dash" => ink.dash = length(&at(), value)?.get(),
            "head" => ink.head_length = length(&at(), value)?.get(),
            "dashed" => {
                ink.dashed = value.as_bool().ok_or_else(|| ThemeError {
                    at: at(),
                    why: "this is `true` or `false`".into(),
                })?
            }
            other => {
                return Err(ThemeError {
                    at: format!("role.{name}.{other}"),
                    why: "a role names `stroke`, `fill`, `text`, `width`, `dash`, `head` or \
                          `dashed`"
                        .into(),
                })
            }
        }
    }
    Ok(ink)
}

fn color(at: &str, value: &Value) -> Result<Color, ThemeError> {
    let written = text(at, value)?;
    Color::from_hex(&written)
        .map_err(|error| ThemeError { at: at.to_string(), why: error.to_string() })
}

fn text(at: &str, value: &Value) -> Result<String, ThemeError> {
    value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| ThemeError { at: at.to_string(), why: "this has to be quoted".into() })
}

/// A whole number of grid units.
fn tracks(at: &str, value: &Value) -> Result<Units, ThemeError> {
    let whole = value.as_integer().ok_or_else(|| ThemeError {
        at: at.to_string(),
        why: "this is a whole number of grid units".into(),
    })?;
    i32::try_from(whole)
        .map(Units)
        .map_err(|_| ThemeError { at: at.to_string(), why: "this number is too large".into() })
}

/// A length written the way a source writes one: `8pt`, or `1.4pt` down to thousandths.
///
/// A length is one [`Points::is_drawable`] accepts, and one outside that range is refused here by
/// the key that names it. Every stage downstream divides by a
/// grid unit and multiplies a size by a leading, so a zero, a negative or an astronomical length
/// reaching layout is a division by zero or a product that does not fit — which the user would
/// meet as a panic rather than as the mistake they made.
fn length(at: &str, value: &Value) -> Result<Points, ThemeError> {
    let written = text(at, value)?;
    let refuse = || ThemeError {
        at: at.to_string(),
        why: format!("`{written}` is not a length; write one as `8pt` or `1.4pt`"),
    };
    let number = written.strip_suffix("pt").ok_or_else(refuse)?;
    let (whole, fraction) = match number.split_once('.') {
        Some((whole, fraction)) if fraction.len() <= 3 => (whole, fraction),
        Some(_) => return Err(refuse()),
        None => (number, ""),
    };
    // Parsed wide, because the range check below is what reports a number too large for a length
    // and `whole * 1000` would overflow before reaching it.
    let whole: i64 = whole.parse().map_err(|_| refuse())?;
    let scaled: i64 = match fraction {
        "" => 0,
        digits => {
            let value: i64 = digits.parse().map_err(|_| refuse())?;
            // A minus sign belongs to the whole length rather than to the digits after the point,
            // so `-0.5pt` is half a point below zero and not half a point above it.
            let thousandths = value * 10i64.pow(3 - digits.len() as u32);
            if number.starts_with('-') { -thousandths } else { thousandths }
        }
    };
    let length =
        i32::try_from(whole.saturating_mul(1000).saturating_add(scaled)).map(Points).unwrap_or(Points(0));
    if !length.is_drawable() {
        return Err(ThemeError {
            at: at.to_string(),
            why: format!(
                "`{written}` is not a length a diagram can be drawn with; \
                 write one between `0.001pt` and `{}pt`",
                Points::LONGEST.to_pt_string()
            ),
        });
    }
    Ok(length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_that_says_nothing_is_the_house_one() {
        assert_eq!(Theme::from_toml("").expect("reads"), Theme::default());
    }

    #[test]
    fn a_theme_can_ask_for_round_self_loops() {
        let theme = Theme::from_toml("[style]\nloops = \"round\"\n").expect("reads");
        assert_eq!(theme.style.loops, crate::LoopStyle::Round);
    }

    #[test]
    fn a_loop_style_the_theme_does_not_have_is_refused_by_name() {
        let error = Theme::from_toml("[style]\nloops = \"wavy\"\n").expect_err("refused");
        assert_eq!(error.at, "style.loops");
        assert!(error.why.contains("`square` or `round`"), "{}", error.why);
    }

    #[test]
    fn a_theme_can_ask_for_eased_corners() {
        let theme = Theme::from_toml("[style]\ncorners = 0\n").expect("reads");
        assert_eq!(theme.style.corners, Tightness::from_share(0).expect("a share"));
    }

    #[test]
    fn a_theme_that_names_no_share_draws_square_corners() {
        assert_eq!(Theme::default().style.corners, Tightness::SQUARE);
    }

    #[test]
    fn a_share_outside_the_range_is_refused_by_name() {
        for written in ["-1", "101", "1000000000000"] {
            let source = format!("[style]\ncorners = {written}");
            let error = Theme::from_toml(&source).expect_err("refused");
            assert_eq!(error.at, "style.corners", "{written}");
            assert!(error.why.contains("between 0 and 100"), "{written}: {}", error.why);
        }
    }

    #[test]
    fn a_share_written_as_anything_but_a_whole_number_is_refused() {
        let error = Theme::from_toml("[style]\ncorners = \"smooth\"").expect_err("refused");
        assert_eq!(error.at, "style.corners");
        assert!(error.why.contains("whole number"), "{}", error.why);
    }


    #[test]
    fn a_role_takes_its_ink_from_the_file() {
        let theme = Theme::from_toml(
            r##"
[role.error]
stroke = "#ff0000"
fill = "#fff5f5"
dashed = true
"##,
        )
        .expect("reads");
        let ink = theme.ink("error");
        assert_eq!(ink.stroke, Color::new(255, 0, 0));
        assert_eq!(ink.fill, Color::new(255, 245, 245));
        assert!(ink.dashed);
        assert_eq!(ink.text, Theme::default().ink("error").text, "and keeps what it did not name");
    }

    #[test]
    fn a_role_the_house_theme_never_heard_of_is_added() {
        let theme = Theme::from_toml("[role.audit]\nstroke = \"#00ff00\"").expect("reads");
        assert_eq!(theme.ink("audit").stroke, Color::new(0, 255, 0));
    }

    #[test]
    fn the_default_role_is_what_everything_else_falls_back_to() {
        let theme = Theme::from_toml("[role.default]\ntext = \"#333333\"").expect("reads");
        assert_eq!(theme.ink("no-such-role").text, Color::new(0x33, 0x33, 0x33));
    }

    #[test]
    fn the_style_takes_its_colors_from_the_file() {
        let theme = Theme::from_toml("[style]\nlane = \"#eeeeee\"").expect("reads");
        assert_eq!(theme.style.lane, Color::new(0xee, 0xee, 0xee));
        assert_eq!(theme.style.group, Theme::default().style.group, "and keeps the rest");
    }

    #[test]
    fn a_grid_overrides_only_what_it_names() {
        let theme = Theme::from_toml(
            r#"
[grid]
unit = "6pt"
cell = [20, 8]
gutter = 4
face = "Inter"
size = "8pt"
"#,
        )
        .expect("reads");
        assert_eq!(theme.grid.unit, Points::from_pt(6));
        assert_eq!(theme.grid.cell_width, Units(20));
        assert_eq!(theme.grid.gutter, Units(4));
        assert_eq!(theme.face_family, "Inter");
        assert_eq!(theme.face_size, Points::from_pt(8));
        assert_eq!(theme.grid.rhythm, Theme::default().grid.rhythm, "the rest is the house one");
    }

    #[test]
    fn the_leading_follows_the_type_size_unless_the_theme_names_it() {
        let scaled = Theme::from_toml("[grid]\nsize = \"18pt\"").expect("reads");
        assert_eq!(scaled.face_size, Points::from_pt(18));
        assert_eq!(scaled.leading, Points(22_500), "twice the size, so twice the leading");
        assert_eq!(scaled.label_size, Points(14_400));
        assert_eq!(scaled.title_size, Points(27_000));

        let stated = Theme::from_toml("[grid]\nsize = \"18pt\"\nleading = \"20pt\"")
            .expect("reads");
        assert_eq!(stated.leading, Points::from_pt(20), "a theme that says so means it");

        let named = Theme::from_toml("[grid]\nsize = \"18pt\"\ntitle = \"11pt\"").expect("reads");
        assert_eq!(named.title_size, Points::from_pt(11), "a theme that says so means it");
    }

    /// Both operands scale with the face size, so their product leaves a point count long before
    /// the largest type a theme may name.
    #[test]
    fn a_large_type_size_still_measures_the_title_leading() {
        let theme = Theme::from_toml("[grid]\nsize = \"48pt\"").expect("reads");
        assert_eq!(theme.title_leading(), Points(90_000), "48pt at 1.5 the size, on 1.25 leading");
    }

    /// A line is never shorter than the type set on it, or the band at the head of the page would
    /// be sized under its own name.
    #[test]
    fn a_leading_tighter_than_the_face_still_measures_a_line_the_title_fits() {
        let theme = Theme::from_toml("[grid]\nleading = \"6pt\"").expect("reads");
        assert_eq!(theme.title_leading(), theme.title_size);
    }

    #[test]
    fn a_length_no_diagram_can_be_drawn_with_is_refused_by_its_key() {
        for (written, key) in [
            ("[grid]\nunit = \"0pt\"", "grid.unit"),
            ("[grid]\nunit = \"-4pt\"", "grid.unit"),
            ("[grid]\nleading = \"0pt\"", "grid.leading"),
            ("[grid]\nsize = \"1000pt\"", "grid.size"),
            ("[grid]\ntitle = \"2147484pt\"", "grid.title"),
        ] {
            let error = Theme::from_toml(written).expect_err("{written} must be refused");
            assert_eq!(error.at, key, "the key that named it: {written}");
        }
    }

    /// A minus sign belongs to the whole length, not to the digits after the point.
    #[test]
    fn a_negative_length_is_negative_all_the_way_through() {
        let error = Theme::from_toml("[grid]\nunit = \"-0.5pt\"").expect_err("refused");
        assert_eq!(error.at, "grid.unit");
    }

    #[test]
    fn the_title_leading_follows_the_leading_the_theme_names() {
        let house = Theme::default();
        assert_eq!(house.title_leading(), Points(16_875), "13.5pt set on 11.25/9 leading");

        let opened = Theme::from_toml("[grid]\nleading = \"18pt\"").expect("reads");
        assert_eq!(opened.title_leading(), Points(27_000), "the head band opens up with it");
    }

    #[test]
    fn a_length_may_carry_a_fraction() {
        let theme = Theme::from_toml("[role.error]\nwidth = \"1.4pt\"").expect("reads");
        assert_eq!(theme.ink("error").stroke_width, 1400);
    }

    #[test]
    fn a_color_that_is_not_one_says_which_key_and_what_would_have_been_right() {
        let error = Theme::from_toml("[role.error]\nstroke = \"crimson\"").expect_err("refused");
        assert_eq!(error.at, "role.error.stroke");
        assert!(error.to_string().contains("#rrggbb"), "{error}");
    }

    #[test]
    fn a_key_no_theme_has_says_which_ones_it_could_have_been() {
        let error = Theme::from_toml("[role.error]\ncolor = \"#ff0000\"").expect_err("refused");
        assert_eq!(error.at, "role.error.color");
        assert!(error.to_string().contains("`stroke`"), "{error}");

        let error = Theme::from_toml("[grid]\npitch = 3").expect_err("refused");
        assert_eq!(error.at, "grid.pitch");

        let error = Theme::from_toml("[paper]\nsize = \"a4\"").expect_err("refused");
        assert!(error.to_string().contains("[grid]"), "{error}");
    }

    /// A whole part no `i64` can scale by a thousand is refused by the key that names it. The
    /// range check below the multiply is what reports a number too large, so the multiply has to
    /// reach it rather than overflow on the way.
    #[test]
    fn a_length_too_large_to_scale_is_refused_rather_than_overflowing() {
        let error =
            Theme::from_toml("[style]\nrule = \"10000000000000000pt\"").expect_err("refused");
        assert_eq!(error.at, "style.rule");
        assert!(error.why.contains("can be drawn with"), "{}", error.why);
    }

    #[test]
    fn a_length_without_its_unit_is_refused() {
        for written in ["8", "8px", "pt", "8.1234pt"] {
            let source = format!("[grid]\nunit = \"{written}\"");
            let error = Theme::from_toml(&source).expect_err("refused");
            assert!(error.to_string().contains("8pt"), "{written}: {error}");
        }
    }

    #[test]
    fn a_file_that_is_not_toml_says_so_rather_than_panicking() {
        assert!(Theme::from_toml("[grid").is_err());
    }

    #[test]
    fn the_house_theme_of_this_repository_reads() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../theme.toml");
        let text = std::fs::read_to_string(path).expect("the house theme is in the repository");
        Theme::from_toml(&text).expect("and it reads");
    }
}
