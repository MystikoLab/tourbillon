//! Code regarding indexing and searching the index
use std::collections::HashMap;

use crate::query::Query;

/// Holds the name(s) of the entry to compare against the query
#[derive(Debug, PartialEq)]
pub struct RawIndex<'a> {
    /// The name of the index entry
    pub name: &'a str,
    /// Alternate names for the index entry
    pub alternate_names: &'a [&'a str],
    /// The index entry's action id
    pub action_id: &'a str,
}

/// Retrieves the ranking and gets aliases to compare against. Weighted because it's what gets compared. Only public at the crate level.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WeightedIndex<'a> {
    pub(crate) ranking: i32,
    pub(crate) name: &'a str,
    pub(crate) aliases: &'a [String],
    pub(crate) default_aliases: &'a [&'a str],
    pub(crate) action_id: &'a str,
}

impl<'a> RawIndex<'a> {
    /// Convert the raw index to a weighted index
    pub(crate) fn weigh_index(
        &self,
        alias_config: &'a HashMap<String, Vec<String>>,
        rank_index: &HashMap<String, i32>,
    ) -> WeightedIndex<'a> {
        let name = self.name.to_lowercase();

        let aliases = alias_config.get(&name).map_or_default(Vec::as_slice);

        let ranking = rank_index.get(&name).copied().unwrap_or(0);

        WeightedIndex {
            ranking,
            name: self.name,
            aliases,
            default_aliases: self.alternate_names,
            action_id: self.action_id,
        }
    }
}

impl<'a> WeightedIndex<'a> {
    /// Compare the weighted index's rank against the query
    pub fn rank_against_query(&self, query: &Query, prefixes: &HashMap<char, String>) -> i32 {
        let mut comparison = compare(query, self.name);

        if let Some(prefix) = query.prefix
            && let Some(required_action_id) = prefixes.get(&prefix)
            && self.action_id != required_action_id
        {
            return 0;
        }

        for alias in self.default_aliases {
            let new_comparison = compare(query, alias);
            if new_comparison > comparison {
                comparison = new_comparison
            }
        }

        for alias in self.aliases {
            let new_comparison = compare(query, alias);
            if new_comparison > comparison {
                comparison = new_comparison
            }
        }

        if comparison < query.raw_query.len() as i32 {
            0
        } else {
            ((comparison + self.ranking) / 2) + 1
        }
    }
}

/// Compare 2 strings together. A Query and the content to compare against. Checks for each of the query characters in the content in the order of the query.
fn compare(query: &Query, content: &str) -> i32 {
    let query_chars = query
        .raw_query
        .chars()
        .flat_map(char::to_lowercase)
        .collect::<Vec<char>>();
    let mut chars_in_query_found = 0;
    let mut current_index = 0;

    for current_letter in content.to_lowercase().chars() {
        if Some(&current_letter) == query_chars.get(current_index) {
            current_index += 1;
            chars_in_query_found += 1;
        }

        if current_index == query.raw_query.len() {
            break;
        }
    }

    chars_in_query_found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_comparison() {
        let prefixes = vec![];
        let aari = Query::from_raw_query("aari", &prefixes);
        assert_eq!(compare(&aari, "safari"), 4);
        assert_eq!(compare(&aari, "mail"), 1);

        assert_eq!(
            compare(&Query::from_raw_query("sys", &prefixes), "sytem"),
            2
        );
        assert_eq!(compare(&Query::from_raw_query("sac", &prefixes), "s"), 1);
    }

    #[test]
    fn test_rank_against_query() {
        let prefixes = vec!['$'];

        let mut index = WeightedIndex {
            aliases: &[],
            default_aliases: &[],
            ranking: 4,
            action_id: "application",
            name: "Safari",
        };

        let action_id_prefix = HashMap::from([('$', "application".to_string())]);

        let aari = Query::from_raw_query("aari", &prefixes);

        assert_eq!(index.rank_against_query(&aari, &action_id_prefix), 5);

        index.ranking = 2;

        assert_eq!(index.rank_against_query(&aari, &action_id_prefix), 4);

        let aliases = [String::from("browser")];
        index.aliases = &aliases;

        let bower = Query::from_raw_query("bower", &prefixes);
        assert_eq!(index.rank_against_query(&bower, &action_id_prefix), 4);

        index.ranking = 0;
        assert_eq!(index.rank_against_query(&bower, &action_id_prefix), 3);
    }
}
