//! Error types for tourbillon. (Uses `thiserror`)
use thiserror::Error;

#[derive(Error, Debug)]
/// An error that happens related to an action
pub enum ActionError {
    #[error("Couldn't find specified action in index")]
    /// This action couldn't be found in the index
    CouldNotFindAction,
    #[error("Invalid query provided")]
    /// This query was invalid
    InvalidQuery,
    #[error("Action returned an error")]
    /// The action had an error
    ActionReturnedError,
}
