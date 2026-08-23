//! Reading a theme from a file.
//!
//! Section 5.3 puts the grid and the role map in the theme rather than in the source, so this is
//! where a project says what its diagrams look like. Two kinds of table, `[grid]` and
//! `[role.<name>]`, and nothing else; the role named `default` is the ink everything falls back
//! to, so an unnamed role and an unknown one are the same case.
//!
//! Every value is checked as it is read and a bad one is refused by name. A theme is edited by a
//! person, so the failure has to say which key in which table and what would have been right.

use crate::colour::Colour;
use crate::theme::{Ink, LoopStyle, Theme};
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
                "chrome" => read_chrome(&mut theme, section(key, value)?)?,
                "role" => read_roles(&mut theme, section(key, value)?)?,
                other => {
                    return Err(ThemeError {
                        at: other.to_string(),
                        why: "a theme holds `[grid]`, `[chrome]` and `[role.<name>]` tables".into(),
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
    // The leading and the size an edge label is set at follow the type size, so a theme that
    // asks for larger type gets larger leading without having to say so. A theme that names one
    // of them outright means it, so those are applied after the scaling rather than before.
    let (mut leading, mut label) = (None, None);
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
                theme.face_size = size;
            }
            "leading" => leading = Some(length(&at(), value)?),
            "label" => label = Some(length(&at(), value)?),
            other => {
                return Err(ThemeError {
                    at: format!("grid.{other}"),
                    why: "a grid names `unit`, `cell`, `gutter`, `rhythm`, `face`, `size`, \
                          `leading` or `label`"
                        .into(),
                })
            }
        }
    }
    theme.leading = leading.unwrap_or(theme.leading);
    theme.label_size = label.unwrap_or(theme.label_size);
    Ok(())
}

fn read_chrome(theme: &mut Theme, chrome: &Table) -> Result<(), ThemeError> {
    for (key, value) in chrome {
        let at = format!("chrome.{key}");
        match key.as_str() {
            "lane" => theme.chrome.lane = colour(&at, value)?,
            "page" => theme.chrome.page = colour(&at, value)?,
            "group" => theme.chrome.group = colour(&at, value)?,
            "rule" => theme.chrome.rule_width = length(&at, value)?.get(),
            "dash" => theme.chrome.rule_dash = length(&at, value)?.get(),
            "loops" => theme.chrome.loops = loop_style(&at, value)?,
            _ => {
                return Err(ThemeError {
                    at,
                    why: "the chrome names `lane`, `page`, `group`, `rule`, `dash` or `loops`"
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
            "stroke" => ink.stroke = colour(&at(), value)?,
            "fill" => ink.fill = colour(&at(), value)?,
            "text" => ink.text = colour(&at(), value)?,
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

fn colour(at: &str, value: &Value) -> Result<Colour, ThemeError> {
    let written = text(at, value)?;
    Colour::from_hex(&written)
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
    let whole: i32 = whole.parse().map_err(|_| refuse())?;
    let scaled: i32 = match fraction {
        "" => 0,
        digits => {
            let value: i32 = digits.parse().map_err(|_| refuse())?;
            value * 10i32.pow(3 - digits.len() as u32)
        }
    };
    Ok(Points(whole * 1000 + scaled))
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
        let theme = Theme::from_toml("[chrome]\nloops = \"round\"\n").expect("reads");
        assert_eq!(theme.chrome.loops, crate::LoopStyle::Round);
    }

    #[test]
    fn a_loop_style_the_theme_does_not_have_is_refused_by_name() {
        let error = Theme::from_toml("[chrome]\nloops = \"wavy\"\n").expect_err("refused");
        assert_eq!(error.at, "chrome.loops");
        assert!(error.why.contains("`square` or `round`"), "{}", error.why);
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
        assert_eq!(ink.stroke, Colour::new(255, 0, 0));
        assert_eq!(ink.fill, Colour::new(255, 245, 245));
        assert!(ink.dashed);
        assert_eq!(ink.text, Theme::default().ink("error").text, "and keeps what it did not name");
    }

    #[test]
    fn a_role_the_house_theme_never_heard_of_is_added() {
        let theme = Theme::from_toml("[role.audit]\nstroke = \"#00ff00\"").expect("reads");
        assert_eq!(theme.ink("audit").stroke, Colour::new(0, 255, 0));
    }

    #[test]
    fn the_default_role_is_what_everything_else_falls_back_to() {
        let theme = Theme::from_toml("[role.default]\ntext = \"#333333\"").expect("reads");
        assert_eq!(theme.ink("no-such-role").text, Colour::new(0x33, 0x33, 0x33));
    }

    #[test]
    fn the_chrome_takes_its_colours_from_the_file() {
        let theme = Theme::from_toml("[chrome]\nlane = \"#eeeeee\"").expect("reads");
        assert_eq!(theme.chrome.lane, Colour::new(0xee, 0xee, 0xee));
        assert_eq!(theme.chrome.group, Theme::default().chrome.group, "and keeps the rest");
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

        let stated = Theme::from_toml("[grid]\nsize = \"18pt\"\nleading = \"20pt\"")
            .expect("reads");
        assert_eq!(stated.leading, Points::from_pt(20), "a theme that says so means it");
    }

    #[test]
    fn a_length_may_carry_a_fraction() {
        let theme = Theme::from_toml("[role.error]\nwidth = \"1.4pt\"").expect("reads");
        assert_eq!(theme.ink("error").stroke_width, 1400);
    }

    #[test]
    fn a_colour_that_is_not_one_says_which_key_and_what_would_have_been_right() {
        let error = Theme::from_toml("[role.error]\nstroke = \"crimson\"").expect_err("refused");
        assert_eq!(error.at, "role.error.stroke");
        assert!(error.to_string().contains("#rrggbb"), "{error}");
    }

    #[test]
    fn a_key_no_theme_has_says_which_ones_it_could_have_been() {
        let error = Theme::from_toml("[role.error]\ncolour = \"#ff0000\"").expect_err("refused");
        assert_eq!(error.at, "role.error.colour");
        assert!(error.to_string().contains("`stroke`"), "{error}");

        let error = Theme::from_toml("[grid]\npitch = 3").expect_err("refused");
        assert_eq!(error.at, "grid.pitch");

        let error = Theme::from_toml("[paper]\nsize = \"a4\"").expect_err("refused");
        assert!(error.to_string().contains("[grid]"), "{error}");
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
