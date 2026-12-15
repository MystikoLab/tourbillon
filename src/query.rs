//! Code related to creating a [`Query`] struct

/// A Query with a prefix and the raw query inside it.
#[derive(Debug, Default)]
pub struct Query {
    pub(crate) raw_query: String,
    pub(crate) prefix: Option<char>,
}

impl Query {
    /// Create an empty query
    pub fn new() -> Query {
        Query {
            raw_query: String::new(),
            prefix: None,
        }
    }

    /// Create a [`Query`] given valid prefixes and untrimmed queries
    pub fn from_raw_query(untrimmed_query: &str, prefixes: &[char]) -> Query {
        let first_char = untrimmed_query.chars().nth(0).unwrap_or_default();

        let (raw_query, prefix) = if prefixes.contains(&first_char) {
            (
                untrimmed_query.chars().skip(1).collect::<String>(),
                Some(first_char),
            )
        } else {
            (untrimmed_query.to_string(), None)
        };

        Query { raw_query, prefix }
    }
}
