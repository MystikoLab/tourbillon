//! The main engine for Tourbillon. "The v16 itself"
use std::{
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
    time::Duration,
};

use crate::{
    actions::{Actions, app::App},
    config::TourbillonConfig,
    error::ActionError,
    pasteboard::PasteboardItem,
    query::Query,
};
use fend_core::Context;
use log::info;
use objc2::rc::Retained;
use objc2_app_kit::{NSWorkspace, NSWorkspaceOpenConfiguration};

/// An instance of Tourbillon's launcher
pub struct Engine<'a> {
    config: TourbillonConfig,
    queried_results: Vec<&'a dyn Actions>,
    query: Query,
    actions: Vec<&'a dyn Actions>,
    workspace: Retained<NSWorkspace>,
    /// The items that were copied to the clipboard
    pub clipboard_history_items: Arc<Mutex<Vec<PasteboardItem>>>,
    background_tasks: Vec<JoinHandle<()>>,
}

// A manual impl of Default is used due to the `workspace` field
impl<'a> Default for Engine<'a> {
    fn default() -> Self {
        Engine {
            config: TourbillonConfig::default(),
            queried_results: Vec::new(),
            query: Query::new(),
            // Must be set again later. Otherwise no searching can occur
            actions: Vec::new(),
            workspace: NSWorkspace::sharedWorkspace(),
            clipboard_history_items: Arc::new(Mutex::new(Vec::new())),
            background_tasks: Vec::new(),
        }
    }
}

impl<'a> Engine<'a> {
    /// Create a new [`Engine`] struct
    pub fn new(actions: Vec<&'a dyn Actions>) -> Self {
        let mut default = Engine::default();
        info!("Initialising engine once");

        default.actions = actions;

        default
    }

    /// Set / update the config for the engine
    pub fn set_config(&mut self, config: TourbillonConfig) {
        self.config = config;
    }

    /// Set the actions to search from
    pub fn set_actions(&mut self, actions: Vec<&'a dyn Actions>) {
        self.actions = actions;
    }

    /// Start the clipboard background listener.
    pub fn start_clipboard_bg_task(&mut self) {
        let cb_hist = self.clipboard_history_items.clone();

        self.background_tasks.push(thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_millis(100));
                let current_item = PasteboardItem::get_current_pasteboard_item();
                let Ok(mut cb_hist) = cb_hist.try_lock() else {
                    continue;
                };

                if cb_hist.last().cloned() != current_item
                    && let Some(has_item) = current_item
                {
                    cb_hist.push(has_item);
                }
            }
        }));
    }

    /// Open an app directly
    pub fn open_app(&self, app: &App) {
        self.workspace
            .openApplicationAtURL_configuration_completionHandler(
                &app.ns_url(),
                &NSWorkspaceOpenConfiguration::configuration(),
                None,
            );

        info!("Opening app")
    }

    /// Returns a ranked vec of the actions that match a certain query
    pub fn query_actions(&mut self, query: &str) -> Vec<&'a dyn Actions> {
        info!("Querying actions");
        self.query = Query::from_raw_query(
            query,
            &self
                .config
                .prefix_action_id
                .keys()
                .copied()
                .collect::<Vec<char>>(),
        );

        let mut result_actions = self
            .actions
            .iter()
            .copied()
            .filter_map(|x| {
                let rank = x
                    .index_for_action()
                    .weigh_index(&self.config.aliases, &self.config.ranking)
                    .rank_against_query(&self.query, &self.config.prefix_action_id);

                if rank > 0 { Some((x, rank)) } else { None }
            })
            .collect::<Vec<(&dyn Actions, i32)>>();

        result_actions.sort_unstable_by_key(|x| (-x.1, x.0.index_for_action().name.len()));

        self.queried_results = result_actions.into_iter().map(|x| x.0).collect();
        self.queried_results.clone()
    }

    /// Open the action at a specific index
    pub fn open_action(&mut self, index: usize) -> Result<(), ActionError> {
        let action = self
            .queried_results
            .get(index)
            .ok_or(ActionError::CouldNotFindAction)?;
        action.call_action();
        self.config
            .ranking
            .entry(action.index_for_action().name.to_lowercase())
            .and_modify(|x| *x += 1)
            .or_insert(1);

        Ok(())
    }

    /// Check if the query is a mathematic query. None if it's not, Some(String) if it is.
    pub fn get_math_result(&self, query: &str) -> Option<String> {
        info!("Querying for math result");
        fend_core::evaluate(query, &mut Context::new())
            .ok()
            .map(|x| x.get_main_result().to_string())
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::system::SystemAction;

    use super::*;
    #[test]
    fn system_actions_engine_test() {
        let acts = SystemAction::index();
        let mut eng = Engine::new(acts.iter().map(|x| x as _).collect());

        assert_eq!(eng.query_actions("quit").len(), 1);
        assert_eq!(eng.query_actions("slep").len(), 2);
        assert_eq!(eng.query_actions("sleep").len(), 2);
        assert_eq!(eng.query_actions("all").len(), 2);
        assert_eq!(eng.query_actions("s").len(), 6);
    }
}
