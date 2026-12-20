//! Actions that tourbillon comes with

use crate::{icon::Icon, index::RawIndex};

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
