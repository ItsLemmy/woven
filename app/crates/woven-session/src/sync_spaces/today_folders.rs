use std::collections::BTreeMap;

use super::entity::{Entity, Kind, TODAY_PREFIX};

pub fn today_folder_of<'a>(tab: &Entity, known: &'a BTreeMap<String, Entity>) -> &'a str {
    if tab.kind() != Kind::Today || tab.today_folder().is_empty() {
        return "";
    }
    match known.get_key_value(&format!("{TODAY_PREFIX}{}", tab.today_folder())) {
        Some((key, folder))
            if folder.kind() == Kind::TodayFolder && folder.space() == tab.space() =>
        {
            key
        }
        _ => "",
    }
}

pub fn set_today_folder(tab: &mut Entity, folder: &str) {
    if !folder.is_empty() {
        tab.today_folder = Some(folder.to_owned());
    }
}

#[cfg(test)]
mod tests;
