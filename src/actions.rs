//! Actions that tourbillon comes with

use crate::{
    actions::{app::App, prefpanes::PrefPane, system::SystemAction},
    icon::Icon,
    index::RawIndex,
};

pub mod app;
pub mod prefpanes;
pub mod system;

/// The action ID for installed apps
pub const APPLICATION_ACTION_ID: &str = "application";

/// The action ID for mathematic results
pub const MATHS_ACTION_ID: &str = "math_result";

/// The action ID for system actions
pub const SYSTEM_ACTION_ID: &str = "system_action";

/// The action ID for settings pref panes
pub const PREFPANES_ACTION_ID: &str = "prefpanes_action";

/// A Trait to define all the actions the launcher can search.
pub trait Actions {
    /// Execute / Perform this action
    fn call_action(&self);

    /// The index used to search for this action. Also considered as the "id" for an application
    ///
    /// This function should not have heavy computation as it's called on every search.
    fn index_for_action(&self) -> RawIndex<'_>;

    /// Give's a unique ID for each type of action that the user may call. Should be the same for all actions of the same Type
    fn action_id(&self) -> &str;

    /// Icon for action
    fn icon(&self) -> Option<Icon>;
}

/// This is the default actions builder that tourbillon comes with out of the box.
///
/// This includes system actions, installed apps, and prefpanes
pub fn default_actions_builder() -> Vec<Box<dyn Actions>> {
    SystemAction::index()
        .into_iter()
        .map(|x| x as Box<dyn Actions>)
        .chain(
            App::index_system_apps()
                .into_iter()
                .map(|x| x as Box<dyn Actions>),
        )
        .chain(
            PrefPane::index()
                .unwrap_or_default()
                .into_iter()
                .map(|x| x as _),
        )
        .collect()
}
