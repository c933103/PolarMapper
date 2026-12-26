//! One validated set of public tags for changeset creation and offline handoff.
use crate::{geometry::R, osm_io::esc, project::Project};
use std::fmt::Write;
pub const EDITOR: &str = concat!("Polar Mapper Native ", env!("CARGO_PKG_VERSION"));

pub struct Changeset<'a> {
    pub source: &'a str,
    pub comment: &'a str,
    pub imagery: &'a str,
}
impl<'a> Changeset<'a> {
    pub fn new(source: &'a str, comment: &'a str, imagery: &'a str) -> R<Self> {
        for (label, value) in [
            ("Source", source),
            ("Comment", comment),
            ("Imagery used", imagery),
        ] {
            if label == "Imagery used" && value.is_empty() {
                continue;
            }
            if value.is_empty()
                || value.trim() != value
                || value.chars().count() > 255
                || value.chars().any(|c| {
                    c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}' | '\u{2028}' | '\u{2029}')
                })
            {
                return Err(format!("{label} must contain 1–255 characters on one line without leading or trailing spaces. Review the changeset fields."));
            }
        }
        Ok(Self {
            source,
            comment,
            imagery,
        })
    }
    pub fn from_project(p: &'a Project) -> R<Self> {
        Self::new(&p.source, &p.comment, &p.imagery_used)
    }
    fn tags(&self) -> impl Iterator<Item = (&'static str, &str)> {
        [
            ("comment", self.comment),
            ("source", self.source),
            ("created_by", EDITOR),
            ("imagery_used", self.imagery),
        ]
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
    }
    pub fn xml(&self) -> String {
        let mut out=format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<osm version=\"0.6\" generator=\"{EDITOR}\">\n  <changeset>\n");
        for (k, v) in self.tags() {
            writeln!(out, "    <tag k=\"{k}\" v=\"{}\"/>", esc(v)).unwrap();
        }
        out.push_str("  </changeset>\n</osm>\n");
        out
    }
    pub fn level0(&self) -> String {
        let mut out = String::from("changeset\n");
        for (k, v) in self.tags() {
            writeln!(out, "  {k} = {v}").unwrap();
        }
        out.push('\n');
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_invented_credits() {
        let m = Changeset::new("survey", "Check station", "").unwrap();
        for body in [m.xml(), m.level0()] {
            assert!(!body.contains("imagery_used"));
            assert!(body.contains(EDITOR));
        }
    }
    #[test]
    fn fields_have_identical_limits() {
        for bad in [
            "",
            "  ",
            "foo\nbar",
            "abc\u{0}",
            "xyz\u{ffff}",
            " trailing",
            &"x".repeat(256),
        ] {
            assert!(Changeset::new(bad, "Map", "").is_err());
            assert!(Changeset::new("survey", bad, "").is_err());
            if !bad.is_empty() {
                assert!(Changeset::new("survey", "Map", bad).is_err());
            }
        }
        assert!(Changeset::new("survey", &"é".repeat(255), "").is_ok());
    }
}
