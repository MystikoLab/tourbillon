//! System / Installed Application logic
use fend_core::FendResult;
use log::info;
use objc2::rc::Retained;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::NSURL;
use std::path::PathBuf;

use crate::{index::RawIndex, pasteboard::PasteboardItem};

/// What's returned by App::action_id();
pub const APPLICATION_ACTION_ID: &str = "application";

/// What's returned by FendResult::action_id();
pub const MATHS_ACTION_ID: &str = "math_result";

/// An application that is installed on a User's system
///
/// Stores the app's name and it's path
#[derive(Debug, Clone)]
pub struct App {
    /// The name of the app. e.g. Safari
    pub name: String,
    /// Where the app is located. e.g. /Applications/Safari.app
    pub path: PathBuf,
}

impl App {
    /// Get all installed apps in the user's system
    pub fn index_system_apps() -> Vec<Self> {
        info!("Indexing apps");
        crate::discovery::get_installed_apps()
    }

    /// Get the [`Retained<NSURL>`] for the app. Only available within the crate.
    pub(crate) fn ns_url(&self) -> Retained<NSURL> {
        info!("getting NSURL for app");
        NSURL::from_path(&self.path, true, None).expect("Unable to convert to a NSURL")
    }
}

/// A Trait to define all the actions the launcher can search.
pub trait Actions {
    /// Execute / Perform this action
    fn call_action(&self);

    /// The index used to search for this action.
    ///
    /// This function should not have heavy computation as it's called on every search.
    fn index_for_action(&self) -> RawIndex<'_>;

    /// Give's a unique ID for each type of action that the user may call
    fn action_id(&self) -> &str;
}

impl Actions for App {
    /// Open the app.
    fn call_action(&self) {
        NSWorkspace::sharedWorkspace().openURL(&self.ns_url());
    }

    fn index_for_action(&self) -> RawIndex<'_> {
        RawIndex {
            name: &self.name,
            alternate_names: &[],
            action_id: self.action_id(),
        }
    }

    fn action_id(&self) -> &str {
        APPLICATION_ACTION_ID
    }
}

impl Actions for FendResult {
    /// Copy the math result to the clipboard
    fn call_action(&self) {
        PasteboardItem::Text(self.get_main_result().to_string()).write_to_clipboard();
    }

    fn index_for_action(&self) -> RawIndex<'_> {
        RawIndex {
            name: self.get_main_result(),
            alternate_names: &[],
            action_id: self.action_id(),
        }
    }

    fn action_id(&self) -> &str {
        MATHS_ACTION_ID
    }
}
