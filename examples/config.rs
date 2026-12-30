use std::collections::HashMap;

use tourbillon::engine::Engine;

fn prefixes_for_action_ids() -> HashMap<char, String> {
    let mut map = HashMap::new();
    map.insert('$', tourbillon::actions::APPLICATION_ACTION_ID.to_string());
    map.insert('#', tourbillon::actions::SYSTEM_ACTION_ID.to_string());
    map
}

fn aliases() -> HashMap<String, Vec<String>> {
    let mut map = HashMap::new();
    map.insert("safari".to_string(), vec!["browser".to_string()]);

    map
}

fn main() {
    let mut engine = Engine::default();
    engine.set_actions();

    engine.set_config(tourbillon::config::TourbillonConfig {
        prefix_action_id: prefixes_for_action_ids(),
        aliases: aliases(),
        ranking: HashMap::new(),
        clipboard_blacklisted_apps: vec!["passwords".to_string()],
    });

    let results = engine.query_actions("$safari").0;
    for result in results.results {
        dbg!(result.index_for_action());
    }

    let results = engine.query_actions("#sleep").0;
    for result in results.results {
        dbg!(result.index_for_action());
    }
}
