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
    const ACTION_ID: &str;
    /// Execute / Perform this action
    fn call_action(&self);

    /// The index used to search for this action.
    ///
    /// This function should not have heavy computation as it's called on every search.
    fn index_for_action(&self) -> RawIndex<'_>;

    /// Icon for action
    fn icon(&self) -> Option<Icon>;
}

#[cfg(test)]
mod tests {
    use crate::actions::{APPLICATION_ACTION_ID, Actions, app::App};

    #[test]
    fn test_action_ids() {
        assert_eq!(
            App::ACTION_ID,
            APPLICATION_ACTION_ID,
            "App action id doesn't match the application action id"
        );
    }
}
