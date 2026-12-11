//! Where in an item a note or canvas belongs: "t:93" (video second), "p:4" (PDF page) or nothing.

use crate::{Error, Result};

pub fn validate(anchor: Option<&str>) -> Result<Option<String>> {
    let Some(a) = anchor.map(str::trim).filter(|a| !a.is_empty()) else { return Ok(None) };
    let ok = a.len() > 2
        && (a.starts_with("t:") || a.starts_with("p:"))
        && a[2..].chars().all(|c| c.is_ascii_digit())
        && a[2..].len() <= 9;
    if ok { Ok(Some(a.to_string())) } else { Err(Error::Invalid(format!("\"{a}\" isn't a valid position."))) }
}
