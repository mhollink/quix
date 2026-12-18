//! Physical layout is validated before parsing. Borrowed source slices avoid copying the entire input; the caller owns the source string.

use crate::error::{Error, Location, Phase};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SourceLine<'a> {
    pub location: Location,
    pub body: &'a str,
}

/// Validate physical source layout before any tokenization takes place.
pub(crate) fn read(source: &str) -> Result<Vec<SourceLine<'_>>, Error> {
    let mut result = Vec::new();
    let mut previous = None;

    for (index, line) in source.lines().enumerate() {
        let mut location = Location {
            physical_line: index + 1,
            line_number: None,
        };
        let invalid = |message| Error::new(Phase::Layout, location, message);
        if line.chars().count() > 72 {
            return Err(invalid("physical lines may not exceed 72 characters"));
        }
        if line.contains('\t') {
            return Err(invalid("tabs are forbidden; spaces are compulsory"));
        }
        let digits = line
            .get(..6)
            .filter(|s| s.bytes().all(|b| b.is_ascii_digit()));
        let digits = digits.ok_or_else(|| invalid("expected six decimal line-number digits"))?;
        let number = digits
            .parse::<u32>()
            .map_err(|_| invalid("invalid line number"))?;
        if let Some(last) = previous {
            if number <= last {
                return Err(invalid("line numbers must be strictly increasing"));
            }
        }
        previous = Some(number);
        location.line_number = Some(number);

        // A numbered spacer may contain nothing after its number.
        let tail = &line[6..];
        let body = if tail.is_empty() {
            ""
        } else {
            tail.strip_prefix(' ').ok_or_else(|| {
                Error::new(
                    Phase::Layout,
                    location,
                    "expected a space after the line number",
                )
            })?
        };
        result.push(SourceLine {
            location,
            body: without_comment(body),
        });
    }

    if !source.is_empty() && !source.ends_with('\n') {
        return Err(Error::new(
            Phase::Layout,
            result.last().map(|line| line.location).unwrap_or(Location {
                physical_line: 1,
                line_number: None,
            }),
            "all source files must end with a newline",
        ));
    }
    Ok(result)
}

/// Strip a slash-slash comment only outside string literals. Doing this
/// after physical layout validation ensures comments cannot bypass the 72
/// character limit or the tab ban. Borrow a slice instead of allocating.
fn without_comment(body: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    for (offset, ch) in body.char_indices() {
        if quoted {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted = false;
            }
        } else if ch == '"' {
            quoted = true;
        } else if ch == '/' && body[offset..].starts_with("//") {
            return body[..offset].trim_end_matches(' ');
        }
    }
    body
}
