//! The main engine for Tourbillon. "The v16 itself"
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use crate::{
    actions::{Actions, default_actions_builder},
    config::TourbillonConfig,
    error::ActionError,
    pasteboard::PasteboardItem,
    query::Query,
};
use fend_core::Context;
use log::info;
use objc2_app_kit::{NSPasteboard, NSWorkspace};

/// An instance of Tourbillon's launcher
pub struct Engine {
    config: Arc<Mutex<TourbillonConfig>>,
    query: Query,
    /// The items that were copied to the clipboard
    pub clipboard_history_items: Arc<Mutex<Vec<PasteboardItem>>>,
    background_tasks: Vec<JoinHandle<()>>,
    actions_engine: ActionsEngine,
}

/// The actions related fields in the [`Engine`]
pub struct ActionsEngine {
    actions_builder: Box<dyn Fn() -> Vec<Box<dyn Actions>>>,
    actions: Vec<Box<dyn Actions>>,
    rebuild_needed: Arc<AtomicBool>,
}

impl Default for ActionsEngine {
    fn default() -> Self {
        ActionsEngine {
            actions_builder: Box::new(default_actions_builder),
            // Must be set again later. Otherwise no searching can occur
            actions: Vec::new(),
            rebuild_needed: Arc::new(AtomicBool::new(true)),
        }
    }
}

impl ActionsEngine {
    /// Drain the background_functions and return a vec of the handles to the threads
    ///
    /// Used for starting the functions that will mark the "is new rebuild needed"
    pub fn start_background_fns(
        &mut self,
        functions: Vec<Box<dyn Fn(Arc<AtomicBool>) + Send + Sync>>,
    ) -> Vec<JoinHandle<()>> {
        let rebuild_needed = self.rebuild_needed.clone();
        functions
            .into_iter()
            .map(|function| {
                let rebuild_needed = rebuild_needed.clone();
                thread::spawn(move || function(rebuild_needed))
            })
            .collect()
    }

    /// Set a new rebuild function
    pub fn set_rebuild_fn(&mut self, new_fn: Box<dyn Fn() -> Vec<Box<dyn Actions>>>) {
        self.actions_builder = new_fn;
    }

    /// Sets the rebuild needed to true
    ///
    /// A rebuild not needed function doesn't exist because it should only be set to false when a rebuild has taken place. See [`Self::rebuild_if_rebuild_needed`]
    pub fn rebuild_is_needed(&self) {
        self.rebuild_needed.store(true, Ordering::Relaxed);
    }

    /// Get the rebuild needed status as a normal bool
    pub fn is_rebuild_needed(&self) -> bool {
        self.rebuild_needed.load(Ordering::Relaxed)
    }

    /// Rebuilds the actions if a rebuild is needed and then sets rebuild needed back to false
    pub fn rebuild_if_rebuild_needed(&mut self) {
        if self.rebuild_needed.load(Ordering::Relaxed) {
            self.rebuild_needed.store(false, Ordering::Relaxed);
            self.actions = (self.actions_builder)();
        }
    }
}

// A manual impl of Default is used due to the `workspace` field
impl Default for Engine {
    fn default() -> Self {
        Engine {
            config: Arc::new(Mutex::new(TourbillonConfig::default())),
            query: Query::new(),
            actions_engine: ActionsEngine::default(),
            clipboard_history_items: Arc::new(Mutex::new(Vec::new())),
            background_tasks: Vec::new(),
        }
    }
}

impl Engine {
    /// Create a new [`Engine`] struct
    pub fn new(actions_builder: Box<dyn Fn() -> Vec<Box<dyn Actions>>>) -> Self {
        let mut default = Engine::default();
        info!("Initialising engine once");

        if default
            .actions_engine
            .rebuild_needed
            .load(Ordering::Relaxed)
        {
            default.actions_engine.actions = actions_builder();
            default.actions_engine.actions_builder = Box::new(actions_builder);
        }

        default
    }

    /// Remove an action based on it's [`Actions::index_for_action`]
    ///
    /// This method doesn't remove the ranking for a certain action
    pub fn remove_action(&mut self, action: impl Actions) {
        let id = action.index_for_action();
        self.actions_engine
            .actions
            .retain(|x| x.index_for_action() != id);
    }

    /// Add a singular action to the list
    pub fn add_action(&mut self, action: Box<dyn Actions>) {
        self.actions_engine.actions.push(action);
    }

    /// Set / update the config for the engine
    pub fn set_config(&mut self, config: TourbillonConfig) {
        let mut conf = self
            .config
            .lock()
            .expect("Mutex guard has failed while setting config.");
        *conf = config;
    }

    /// Rebuild the actions to search from with the saved function
    pub fn set_actions(&mut self) {
        self.actions_engine.rebuild_if_rebuild_needed();
    }

    /// Start the clipboard background listener.
    pub fn start_clipboard_bg_task(&mut self) {
        let cb_hist = self.clipboard_history_items.clone();
        let config = self.config.clone();

        self.background_tasks.push(thread::spawn(move || {
            let pb = NSPasteboard::generalPasteboard();
            let mut change_count = pb.changeCount() - 1;
            loop {
                thread::sleep(Duration::from_millis(100));
                let app_name = NSWorkspace::sharedWorkspace()
                    .frontmostApplication()
                    .map(|x| x.bundleIdentifier().unwrap_or_default())
                    .unwrap_or_default()
                    .to_string();

                let current_count = pb.changeCount();

                let Ok(mut cb_hist) = cb_hist.try_lock() else {
                    continue;
                };

                if config
                    .lock()
                    .expect("Config Mutex poisoned in clipboard history background task")
                    .clipboard_blacklisted_apps
                    .contains(&app_name)
                {
                    change_count = current_count
                }

                if change_count != current_count
                    && let Some(new_item) = PasteboardItem::get_current_pasteboard_item()
                {
                    cb_hist.push(new_item);
                }

                // Update the count even if it didn't add because otherwise there will be high CPU usage if [`PasteboardItem::get_current_pasteboard_item()`] fails
                change_count = current_count;
            }
        }));
    }

    /// Returns a ranked vec of the actions that match a certain query
    pub fn query_actions(&mut self, query: &str) -> (QueryResults<'_>, bool) {
        info!("Querying actions");
        let config = self
            .config
            .lock()
            .expect("Mutex guard on Config failed when cloning config")
            .clone();
        self.query = Query::from_raw_query(
            query,
            &config
                .prefix_action_id
                .keys()
                .copied()
                .collect::<Vec<char>>(),
        );

        let mut result_actions = self
            .actions_engine
            .actions
            .iter()
            .filter_map(|x| {
                let rank = x
                    .index_for_action()
                    .weigh_index(&config.aliases, &config.ranking)
                    .rank_against_query(&self.query, &config.prefix_action_id);

                if rank > 0 { Some((x, rank)) } else { None }
            })
            .collect::<Vec<(&Box<dyn Actions>, i32)>>();

        result_actions.sort_unstable_by_key(|x| (-x.1, x.0.index_for_action().name.len()));

        (
            QueryResults {
                results: result_actions.into_iter().map(|(act, _)| &**act).collect(),
            },
            self.actions_engine.is_rebuild_needed(),
        )
    }

    /// Open the action at a specific index
    pub fn open_action(&mut self, results: QueryResults, index: usize) -> Result<(), ActionError> {
        let action = results
            .results
            .get(index)
            .ok_or(ActionError::CouldNotFindAction)?;
        action.call_action();
        self.config
            .lock()
            .expect("Mutex guard for config poisoned when trying to open action")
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

/// Results of a query on the engine
pub struct QueryResults<'a> {
    /// The actions that were returned by the query
    pub results: Vec<&'a dyn Actions>,
}

#[cfg(test)]
mod tests {
    use crate::actions::system::SystemAction;

    fn systemactions_index() -> Vec<Box<dyn Actions>> {
        SystemAction::index().into_iter().map(|x| x as _).collect()
    }

    use super::*;
    #[test]
    fn system_actions_engine_test() {
        let mut eng = Engine::new(Box::new(systemactions_index));

        assert_eq!(eng.query_actions("quit").0.results.len(), 1);
        assert_eq!(eng.query_actions("slep").0.results.len(), 2);
        assert_eq!(eng.query_actions("sleep").0.results.len(), 2);
        assert_eq!(eng.query_actions("all").0.results.len(), 2);
        assert_eq!(eng.query_actions("s").0.results.len(), 6);
    }

    #[test]
    fn engine_can_set_config() {
        let mut eng = Engine::default();
        let mut conf = TourbillonConfig::default();

        assert_eq!(*eng.config.lock().unwrap(), TourbillonConfig::default());
        conf.clipboard_blacklisted_apps.push(String::new());

        eng.set_config(conf.clone());

        assert_ne!(*eng.config.lock().unwrap(), TourbillonConfig::default());

        conf.clipboard_blacklisted_apps = vec![];
        eng.set_config(conf);

        assert_eq!(*eng.config.lock().unwrap(), TourbillonConfig::default());
    }
}
