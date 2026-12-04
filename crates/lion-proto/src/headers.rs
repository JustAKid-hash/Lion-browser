use std::fmt;

use crate::error::{Error, Result};

/// Ordered, case-insensitive header list.
///
/// Order is preserved because Lion treats headers as a sequence, not a map:
/// duplicate `cert-key` lines are meaningful, and a server must be able to
/// answer with the same order it was given.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Headers {
    entries: Vec<(String, String)>,
}

impl Headers {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// First value for `name`, matched case-insensitively.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Every value for `name`, in order.
    pub fn get_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.entries
            .iter()
            .filter(move |(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Replaces the first value, or appends when the header is absent.
    pub fn set(&mut self, name: &str, value: impl Into<String>) -> Result<()> {
        validate_name(name)?;
        let value = value.into();
        validate_value(&value)?;
        match self
            .entries
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            Some((_, slot)) => *slot = value,
            None => self.entries.push((name.to_owned(), value)),
        }
        Ok(())
    }

    /// Appends a header without touching existing ones.
    pub fn push(&mut self, name: &str, value: impl Into<String>) -> Result<()> {
        validate_name(name)?;
        let value = value.into();
        validate_value(&value)?;
        self.entries.push((name.to_owned(), value));
        Ok(())
    }

    pub fn remove(&mut self, name: &str) {
        self.entries.retain(|(k, _)| !k.eq_ignore_ascii_case(name));
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Parses header lines (already split, no request line) until an empty one.
    pub fn parse_lines<'a, I>(lines: I) -> Result<Self>
    where
        I: IntoIterator<Item = &'a str>,
    {
        let mut headers = Self::new();
        for line in lines {
            if line.is_empty() {
                break;
            }
            let (name, value) = line
                .split_once(':')
                .ok_or_else(|| Error::malformed(format!("header `{line}` has no colon")))?;
            let name = name.trim();
            let value = value.trim();
            headers.push(name, value)?;
        }
        Ok(headers)
    }

    pub fn write_to(&self, out: &mut String) {
        for (name, value) in &self.entries {
            out.push_str(name);
            out.push_str(": ");
            out.push_str(value);
            out.push_str("\r\n");
        }
    }
}

impl fmt::Debug for Headers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut map = f.debug_map();
        for (k, v) in &self.entries {
            map.entry(k, v);
        }
        map.finish()
    }
}

/// RFC 9110 token characters — the only bytes allowed in a header name.
fn is_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(Error::malformed("empty header name"));
    }
    if !name.bytes().all(is_token_byte) {
        return Err(Error::injection(format!(
            "header name `{name}` contains illegal characters"
        )));
    }
    Ok(())
}

fn validate_value(value: &str) -> Result<()> {
    if value.contains(['\r', '\n', '\0']) {
        return Err(Error::injection("header value contains a line break"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_is_case_insensitive() {
        let mut h = Headers::new();
        h.set("Content-Type", "text/lion-html").unwrap();
        assert_eq!(h.get("content-type"), Some("text/lion-html"));
        assert_eq!(h.get("CONTENT-TYPE"), Some("text/lion-html"));
    }

    #[test]
    fn duplicate_headers_are_kept_in_order() {
        let h = Headers::parse_lines(["cert-key: a", "cert-key: b"]).unwrap();
        assert_eq!(h.get_all("cert-key").collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(h.get("cert-key"), Some("a"));
    }

    #[test]
    fn set_replaces_first_occurrence() {
        let mut h = Headers::parse_lines(["x: 1", "x: 2"]).unwrap();
        h.set("X", "9").unwrap();
        assert_eq!(h.get_all("x").collect::<Vec<_>>(), vec!["9", "2"]);
    }

    #[test]
    fn rejects_attempted_request_smuggling() {
        let mut h = Headers::new();
        assert_eq!(
            h.set("x", "a\r\nHost: evil").unwrap_err().kind,
            crate::ErrorKind::HeaderInjection
        );
        assert!(h.set("bad name", "x").is_err());
        assert!(h.set("", "x").is_err());
    }

    #[test]
    fn round_trips_through_text() {
        let mut h = Headers::new();
        h.push("Host", "blog.lion").unwrap();
        h.push("Accept", "text/lion-html").unwrap();
        let mut out = String::new();
        h.write_to(&mut out);
        let parsed = Headers::parse_lines(out.lines()).unwrap();
        assert_eq!(parsed, h);
    }
}
