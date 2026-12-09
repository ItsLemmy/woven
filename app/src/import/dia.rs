use std::path::PathBuf;

use super::found::{Found, Note};
use super::read::ReadError;
use super::sources::Source;

pub const TABS: &str = "tabs.db";
pub const ENCRYPTED: &str = "Dia encrypts its Spaces, so they can't be imported.";

pub fn files(_source: &Source) -> Vec<PathBuf> {
    Vec::new()
}

pub fn read(_source: &Source) -> Result<Option<Found>, ReadError> {
    Ok(None)
}

pub fn note(source: &Source) -> Option<Note> {
    (source.profiles.iter())
        .any(|profile| profile.path.join(TABS).is_file())
        .then_some(Note {
            said: ENCRYPTED,
            action: None,
        })
}

#[cfg(test)]
#[path = "dia_tests.rs"]
mod tests;
