//! Tourbillon: The engine for all macOS launchers in rust
#![deny(missing_docs)]

use dotenvy::dotenv;

use crate::actions::Actions;
use crate::actions::{app::App, system::SystemAction};
use crate::config::TourbillonConfig;
use crate::engine::Engine;

pub mod actions;
pub mod config;
pub(crate) mod discovery;
pub mod engine;
pub mod error;
pub mod icon;
pub mod index;
pub mod pasteboard;
pub mod query;

fn main() {
    dotenv().ok();
    env_logger::init();

    let apps = App::index_system_apps();
    dbg!(apps.len());
    let system_actions = SystemAction::index();
    dbg!(system_actions.len());

    let actions = apps
        .iter()
        .map(|x| x as &dyn Actions)
        .chain(system_actions.iter().map(|x| x as &dyn Actions))
        .collect();

    let mut engine = Engine::new(actions);

    let mut config = TourbillonConfig::default();

    config
        .prefix_action_id
        .insert('$', "system_action".to_string());

    engine.set_config(config);

    let acts = engine.query_actions("$").len();

    dbg!(acts);
}
