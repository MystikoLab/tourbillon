//! Everything that tourbillon offers to be configurable by the user of the launcher. Not the crate.
//!
//! A Good way to know what goes here and doesn't, is if a user of the launcher can edit this or not. If the user of the launcher can, then it goes inside the struct letting people save / load this via serde (feature).
//!
//! If something isn't meant to be configurable by the user, but should be changeable by the user of the crate, then it's going to be editable via the code ONLY.
use std::collections::HashMap;

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Default)]
/// Everything that can be configured by a user of the launcher lives in this struct
pub struct TourbillonConfig {
    pub prefix_action_id: HashMap<char, String>,
    pub aliases: HashMap<String, Vec<String>>,
    pub ranking: HashMap<String, i32>,
}
