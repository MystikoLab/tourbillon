//! The main engine for Tourbillon. "The v16 itself"
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use crate::{
    app::{Actions, App},
    error::ActionError,
    pasteboard::PasteboardItem,
};
use fend_core::Context;
use log::info;
use objc2::rc::Retained;
use objc2_app_kit::{NSWorkspace, NSWorkspaceOpenConfiguration};

const CLIPBOARD_POLL_INTERVAL: Duration = Duration::from_millis(100);
const MAX_CLIPBOARD_HISTORY_ITEMS: usize = 100;
const MAX_CLIPBOARD_HISTORY_BYTES: usize = 32 * 1024 * 1024;

struct ClipboardTask {
    cancelled: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Drop for ClipboardTask {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            handle.thread().unpark();
            let _ = handle.join();
        }
    }
}

/// An instance of Tourbillon's launcher
pub struct Engine<'a> {
    queried_results: Vec<&'a dyn Actions>,
    query: String,
    actions: Vec<&'a dyn Actions>,
    workspace: Retained<NSWorkspace>,
    aliases: HashMap<String, Vec<String>>,
    ranking: HashMap<String, i32>,
    pub clipboard_history_items: Arc<Mutex<Vec<PasteboardItem>>>,
    clipboard_task: Option<ClipboardTask>,
}

impl<'a> Engine<'a> {
    /// Create a new [`Engine`] struct
    pub fn new(actions: Vec<&'a dyn Actions>) -> Self {
        info!("Initialising engine once");

        Engine {
            actions,
            queried_results: Vec::new(),
            query: String::new(),
            workspace: NSWorkspace::sharedWorkspace(),
            aliases: HashMap::new(),
            ranking: HashMap::new(),
            clipboard_history_items: Arc::new(Mutex::new(Vec::new())),
            clipboard_task: None,
        }
    }

    /// Set the actions to search from
    pub fn set_actions(&mut self, actions: Vec<&'a dyn Actions>) {
        self.actions = actions;
    }

    /// Start the clipboard background listener.
    pub fn start_clipboard_bg_task(&mut self) {
        if self.clipboard_task.is_some() {
            return;
        }

        let cb_hist = self.clipboard_history_items.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = cancelled.clone();

        let handle = thread::spawn(move || {
            let mut last_change_count = None;
            while !worker_cancelled.load(Ordering::Acquire) {
                thread::park_timeout(CLIPBOARD_POLL_INTERVAL);
                if worker_cancelled.load(Ordering::Acquire) {
                    break;
                }

                let change_count = PasteboardItem::change_count();
                if last_change_count == Some(change_count) {
                    continue;
                }
                if cb_hist.try_lock().is_err() {
                    continue;
                }
                last_change_count = Some(change_count);

                let Some(current_item) = PasteboardItem::get_current_pasteboard_item() else {
                    continue;
                };
                let Ok(mut cb_hist) = cb_hist.try_lock() else {
                    continue;
                };
                retain_bounded(&mut cb_hist, current_item);
            }
        });

        self.clipboard_task = Some(ClipboardTask {
            cancelled,
            handle: Some(handle),
        });
    }

    /// Load the aliases and ranking config
    pub fn load_aliases_and_ranking(
        &mut self,
        aliases: HashMap<String, Vec<String>>,
        ranking: HashMap<String, i32>,
    ) {
        self.aliases = aliases;
        self.ranking = ranking;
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
        self.query = query.to_string();
        let mut result_actions = self
            .actions
            .iter()
            .copied()
            .filter_map(|x| {
                let rank = x
                    .index_for_action()
                    .weigh_index(&self.aliases, &self.ranking)
                    .rank_against_query(query);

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
        self.ranking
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

fn retain_bounded(history: &mut Vec<PasteboardItem>, item: PasteboardItem) {
    retain_bounded_with_limits(
        history,
        item,
        MAX_CLIPBOARD_HISTORY_ITEMS,
        MAX_CLIPBOARD_HISTORY_BYTES,
    );
}

fn retain_bounded_with_limits(
    history: &mut Vec<PasteboardItem>,
    item: PasteboardItem,
    max_items: usize,
    max_bytes: usize,
) {
    if history.last() == Some(&item) {
        return;
    }
    if item.retained_bytes().is_none_or(|bytes| bytes > max_bytes) {
        return;
    }

    history.push(item);
    while history.len() > max_items || history_bytes(history) > max_bytes {
        history.remove(0);
    }
}

fn history_bytes(history: &[PasteboardItem]) -> usize {
    history.iter().fold(0usize, |total, item| {
        item.retained_bytes()
            .and_then(|bytes| total.checked_add(bytes))
            .unwrap_or(usize::MAX)
    })
}

#[cfg(test)]
mod tests {
    use crate::system::SystemAction;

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

    #[test]
    fn clipboard_history_is_bounded_and_keeps_newest_items() {
        let mut history = (0..MAX_CLIPBOARD_HISTORY_ITEMS)
            .map(|index| PasteboardItem::Text(index.to_string()))
            .collect::<Vec<_>>();

        retain_bounded(&mut history, PasteboardItem::Text("newest".to_string()));

        assert_eq!(history.len(), MAX_CLIPBOARD_HISTORY_ITEMS);
        assert_eq!(
            history.last(),
            Some(&PasteboardItem::Text("newest".to_string()))
        );
        assert_eq!(
            history.first(),
            Some(&PasteboardItem::Text("1".to_string()))
        );
    }

    #[test]
    fn clipboard_history_rejects_oversized_and_duplicate_items() {
        let mut history = vec![PasteboardItem::Text("same".to_string())];

        retain_bounded(&mut history, PasteboardItem::Text("same".to_string()));
        retain_bounded(
            &mut history,
            PasteboardItem::Image(vec![0; MAX_CLIPBOARD_HISTORY_BYTES + 1]),
        );

        assert_eq!(history, vec![PasteboardItem::Text("same".to_string())]);
    }

    #[test]
    fn clipboard_history_evicts_to_aggregate_byte_limit() {
        let mut history = vec![PasteboardItem::Image(vec![0; 4])];

        retain_bounded_with_limits(&mut history, PasteboardItem::Image(vec![1; 4]), 10, 6);

        assert_eq!(history, vec![PasteboardItem::Image(vec![1; 4])]);
        assert_eq!(history_bytes(&history), 4);
    }
}
