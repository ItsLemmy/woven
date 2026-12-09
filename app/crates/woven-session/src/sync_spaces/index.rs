use std::collections::BTreeMap;

use super::Secs;
use super::entity::{Entity, Kind, TODAY_PREFIX};
use super::live::{LiveRow, LiveSpace, Node, Row, Snapshot};
use super::today_folders::set_today_folder;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Local {
    pub space: Row,
    pub row: Row,
}

pub type Locals = BTreeMap<String, Local>;

pub const SEEN_STEP_SECS: Secs = 60 * 60;

pub fn synced(space: &LiveSpace) -> bool {
    !space.agent && space.node.is_some()
}

pub fn today_key(node: &str) -> String {
    format!("{TODAY_PREFIX}{node}")
}

pub fn index(snapshot: &Snapshot) -> Locals {
    let mut index = Locals::new();
    for space in snapshot.spaces.iter().filter(|space| synced(space)) {
        let node = space
            .node
            .as_ref()
            .map(|node| node.id.clone())
            .unwrap_or_default();
        index.insert(
            node,
            Local {
                space: space.space,
                row: 0,
            },
        );
        for row in (space.pinned.iter())
            .chain(&space.today)
            .chain(&space.today_folders)
        {
            if let Some(node) = &row.node {
                index.insert(
                    node.id.clone(),
                    Local {
                        space: space.space,
                        row: row.row,
                    },
                );
            }
        }
    }
    index
}

pub fn space(snapshot: &Snapshot, space: Row) -> Option<&LiveSpace> {
    snapshot.spaces.iter().find(|each| each.space == space)
}

pub fn row(space: &LiveSpace, row: Row) -> Option<&LiveRow> {
    if row == 0 {
        return None;
    }
    (space.pinned.iter())
        .chain(&space.today)
        .chain(&space.today_folders)
        .find(|each| each.row == row)
}

pub fn node_of(space: &LiveSpace, at: Row) -> Option<&Node> {
    row(space, at).and_then(|row| row.node.as_ref())
}

pub fn folder_of(space: &LiveSpace, at: Row) -> Row {
    row(space, at).map_or(0, |row| row.folder)
}

pub fn is_today_folder(space: &LiveSpace, at: Row) -> bool {
    at != 0 && space.today_folders.iter().any(|row| row.row == at)
}

pub fn is_folder(space: &LiveSpace, at: Row) -> bool {
    is_today_folder(space, at) || row(space, at).is_some_and(|row| row.is_folder)
}

pub fn is_today(space: &LiveSpace, at: Row) -> bool {
    at != 0 && (space.today.iter().any(|row| row.row == at) || is_today_folder(space, at))
}

pub fn syncs(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    if !chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        || !chars.all(|each| each.is_ascii_alphanumeric() || "+-.".contains(each))
    {
        return false;
    }
    let scheme = scheme.to_ascii_lowercase();
    if ["data", "blob", "javascript", "filesystem", "about"].contains(&scheme.as_str()) {
        return false;
    }
    let special = ["http", "https", "ws", "wss", "ftp"].contains(&scheme.as_str());
    !special
        || rest
            .strip_prefix("//")
            .is_some_and(|host| !host.is_empty() && !host.starts_with('/'))
}

pub fn gives_way(space: &LiveSpace) -> bool {
    !space.touched && space.pinned.is_empty() && space.favorites == 0
}

pub fn untouched_default(snapshot: &Snapshot) -> Option<Row> {
    let mut own = snapshot.spaces.iter().filter(|space| synced(space));
    match (own.next(), own.next()) {
        (Some(space), None) if gives_way(space) => Some(space.space),
        _ => None,
    }
}

pub fn send_as_known(
    key: &str,
    known: &BTreeMap<String, Entity>,
    sent: &mut BTreeMap<String, Entity>,
) {
    match known.get(key) {
        Some(was) => {
            sent.insert(key.to_owned(), was.clone());
        }
        None => {
            sent.remove(key);
        }
    }
}

pub fn shown_here(snapshot: &Snapshot) -> Vec<String> {
    (snapshot.spaces.iter())
        .filter(|space| synced(space))
        .flat_map(|space| &space.today)
        .filter(|row| row.showing)
        .filter_map(|row| row.node.as_ref().map(|node| node.id.clone()))
        .collect()
}

pub fn current(snapshot: &Snapshot, known: &BTreeMap<String, Entity>) -> BTreeMap<String, Entity> {
    let mut all = BTreeMap::new();
    for space in snapshot.spaces.iter().filter(|space| synced(space)) {
        let node = space.node.clone().unwrap_or_default();
        let space_key = node.id.clone();
        all.insert(
            space_key.clone(),
            Entity {
                id: Some(space_key.clone()),
                kind: Some(Kind::Space),
                position: Some(node.position),
                name: Some(space.name.clone()),
                color: space.color,
                icon: Some(space.icon.clone()),
                theme: Some(space.theme.clone()),
                ..Entity::default()
            },
        );
        for row in &space.pinned {
            let Some(node) = &row.node else { continue };
            let mut each = Entity {
                id: Some(node.id.clone()),
                space: Some(space_key.clone()),
                parent: node_of(space, row.folder).map(|folder| folder.id.clone()),
                position: Some(node.position.clone()),
                ..Entity::default()
            };
            if row.is_folder {
                each.kind = Some(Kind::Folder);
                each.name = Some(row.name.clone());
                each.icon = Some(row.icon.clone());
            } else {
                each.kind = Some(Kind::Pin);
                each.url = Some(row.url.clone());
                if row.tab {
                    each.name = Some(row.name.clone());
                    each.title = Some(row.title.clone());
                    each.icon = Some(row.icon.clone());
                }
            }
            all.insert(node.id.clone(), each);
        }
        for folder in &space.today_folders {
            let Some(node) = &folder.node else { continue };
            let key = today_key(&node.id);
            all.insert(
                key.clone(),
                Entity {
                    id: Some(key),
                    kind: Some(Kind::TodayFolder),
                    space: Some(space_key.clone()),
                    position: Some(node.position.clone()),
                    name: Some(folder.name.clone()),
                    icon: Some(folder.icon.clone()),
                    ..Entity::default()
                },
            );
        }
        for row in &space.today {
            let Some(node) = row.node.as_ref().filter(|_| row.tab) else {
                continue;
            };
            let key = today_key(&node.id);
            let was = known.get(&key);
            if !syncs(&row.url) {
                if let Some(was) = was {
                    all.insert(key, was.clone());
                }
                continue;
            }
            let mut each = Entity {
                id: Some(key.clone()),
                kind: Some(Kind::Today),
                space: Some(space_key.clone()),
                ..Entity::default()
            };
            if let Some(folder) = node_of(space, row.folder) {
                set_today_folder(&mut each, &folder.id);
            }
            each.position = Some(node.position.clone());
            each.url = Some(row.url.clone());
            each.name = Some(row.name.clone());
            each.title = Some(row.title.clone());
            each.icon = Some(row.icon.clone());
            let here = row.seen;
            let sent = was.and_then(|was| was.seen);
            each.seen = Some(match sent {
                Some(sent) if here < sent + SEEN_STEP_SECS => sent,
                _ => here,
            });
            all.insert(key, each);
        }
        for handed in snapshot
            .handed
            .iter()
            .filter(|handed| handed.home == space.space)
        {
            if !handed.node.is_empty() {
                let key = if handed.pin {
                    handed.node.clone()
                } else {
                    today_key(&handed.node)
                };
                send_as_known(&key, known, &mut all);
            }
        }
    }
    all
}

#[cfg(test)]
mod tests;
