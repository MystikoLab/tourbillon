//! Everything that tourbillon offers to be configurable by the user of the launcher. Not the crate.
//!
//! A Good way to know what goes here and doesn't, is if a user of the launcher can edit this or not. If the user of the launcher can, then it goes inside the struct letting people save / load this via serde (feature).
//!
//! If something isn't meant to be configurable by the user, but should be changeable by the user of the crate, then it's going to be editable via the code ONLY.
use std::collections::HashMap;

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Default, Clone, Debug, PartialEq)]
/// Everything that can be configured by a user of the launcher lives in this struct
pub struct TourbillonConfig {
    /// A HashMap of which prefix maps to which kind of action. Key is the prefix as a [char] and value is the value returned by [`crate::actions::Actions::action_id`]
    pub prefix_action_id: HashMap<char, String>,
    /// Aliases that may be used to search for an app. Key is the app's name, Value is what could be used to search for that app
    pub aliases: HashMap<String, Vec<String>>,
    /// Which apps should be ranked higher / lower. Key is the app's name as raw index, and ranking is an i32 value
    pub ranking: HashMap<String, i32>,
    /// Bundle URLs of apps that should not be used for copying to the clipboard. App names should be lowercased.
    pub clipboard_blacklisted_apps: Vec<String>,
}
