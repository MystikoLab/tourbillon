//! Actions that tourbillon comes with

use crate::{icon::Icon, index::RawIndex};

pub mod app;
pub mod system;

/// What's returned by App::action_id();
pub const APPLICATION_ACTION_ID: &str = "application";

/// What's returned by FendResult::action_id();
pub const MATHS_ACTION_ID: &str = "math_result";

/// What's returned by SystemAction::action_id();
pub const SYSTEM_ACTION_ID: &str = "system_action";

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

    /// Icon for action
    fn icon(&self) -> Option<Icon>;
}
