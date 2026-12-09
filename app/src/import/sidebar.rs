use std::path::PathBuf;

use super::found::{Found, Note};
use super::read::ReadError;
use super::sources::Source;
use super::{arc, ardia, dia, ilo, zen};

pub fn files(source: &Source) -> Vec<PathBuf> {
    match source.browser.name {
        "Arc" => arc::files(source),
        "Dia" => dia::files(source),
        "Zen" => zen::files(source),
        "Ardia" => ardia::files(source),
        "ilo" => ilo::files(source),
        _ => Vec::new(),
    }
}

pub fn has(source: &Source) -> bool {
    !files(source).is_empty()
}

pub fn read(source: &Source) -> Result<Option<Found>, ReadError> {
    match source.browser.name {
        "Arc" => arc::read(source),
        "Dia" => dia::read(source),
        "Zen" => zen::read(source),
        "Ardia" => ardia::read(source),
        "ilo" => ilo::read(source),
        _ => Ok(None),
    }
}

pub fn note(source: &Source) -> Option<Note> {
    match source.browser.name {
        "Dia" => dia::note(source),
        "Zen" => zen::note(source),
        _ => None,
    }
}
