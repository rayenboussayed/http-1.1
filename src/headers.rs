//! Case-insensitive HTTP header storage.

/// A collection of HTTP headers stored as `(name, value)` pairs.
///
/// All lookups are case-insensitive per RFC 7230 §3.2.
#[derive(Debug, Clone, Default)]
pub struct Headers {
    entries: Vec<(String, String)>,
}

impl Headers {
    /// Returns an empty `Headers` collection.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Appends a header. Multiple values per name are allowed.
    pub fn append(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.entries.push((name.into(), value.into()))
    }

    /// Returns the first value for `name`, or `None`.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Returns an iterator over all values for `name`.
    pub fn get_all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.entries
            .iter()
            .filter(move |(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Returns an iterator over all `(name, value)` pairs.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Checks whether header `name` contains the comma-separated token `token`.
    pub fn has_token(&self, name: &str, token: &str) -> bool {
        self.get_all(name)
            .flat_map(|v| v.split(','))
            .any(|t| t.trim().eq_ignore_ascii_case(token))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_empty() {
        let h = Headers::new();
        assert_eq!(h.iter().count(), 0);
    }

    #[test]
    fn default_creates_empty() {
        let h = Headers::default();
        assert_eq!(h.iter().count(), 0);
    }

    #[test]
    fn append_and_get() {
        let mut h = Headers::new();
        h.append("Content-Type", "text/html");
        assert_eq!(h.get("Content-Type"), Some("text/html"));
    }

    #[test]
    fn get_case_insensitive() {
        let mut h = Headers::new();
        h.append("content-type", "text/html");
        assert_eq!(h.get("CONTENT-TYPE"), Some("text/html"));
        assert_eq!(h.get("Content-Type"), Some("text/html"));
    }

    #[test]
    fn get_returns_none_for_missing() {
        let h = Headers::new();
        assert_eq!(h.get("X-Missing"), None);
    }

    #[test]
    fn get_all_returns_multiple() {
        let mut h = Headers::new();
        h.append("Accept", "text/html");
        h.append("Accept", "application/json");
        let vals: Vec<_> = h.get_all("accept").collect();
        assert_eq!(vals, vec!["text/html", "application/json"]);
    }

    #[test]
    fn iter_yields_all_entries() {
        let mut h = Headers::new();
        h.append("A", "1");
        h.append("B", "2");
        let pairs: Vec<_> = h.iter().collect();
        assert_eq!(pairs, vec![("A", "1"), ("B", "2")]);
    }

    #[test]
    fn has_token_basic() {
        let mut h = Headers::new();
        h.append("Connection", "keep-alive");
        assert!(h.has_token("connection", "keep-alive"));
        assert!(!h.has_token("connection", "close"));
    }

    #[test]
    fn has_token_case_insensitive() {
        let mut h = Headers::new();
        h.append("Transfer-Encoding", "chunked");
        assert!(h.has_token("transfer-encoding", "CHUNKED"));
    }

    #[test]
    fn has_token_comma_separated() {
        let mut h = Headers::new();
        h.append("Accept", "text/html, application/json");
        assert!(h.has_token("accept", "text/html"));
        assert!(h.has_token("accept", "application/json"));
        assert!(!h.has_token("accept", "image/png"));
    }

    #[test]
    fn has_token_with_spaces() {
        let mut h = Headers::new();
        h.append("Connection", "keep-alive, close");
        assert!(h.has_token("connection", "keep-alive"));
        assert!(h.has_token("connection", "close"));
    }
}
