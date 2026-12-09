use std::collections::BTreeMap;

use super::entity::{Entity, SHOWN_PREFIX, is_shown_key, parse_shown};
use super::{Millis, Record, Secs};

pub const SHOWN_RENEWAL_SECS: Secs = 24 * 60 * 60;
pub const SHOWN_FORGOTTEN_SECS: Secs = 60 * 24 * 60 * 60;

pub type ShownLists = BTreeMap<String, Entity>;

pub fn shown_key(device: &str) -> String {
    format!("{SHOWN_PREFIX}{device}")
}

pub fn device_of(key: &str) -> &str {
    if is_shown_key(key) {
        &key[SHOWN_PREFIX.len()..]
    } else {
        ""
    }
}

pub(super) fn seconds(ms: Millis) -> Secs {
    ms.div_euclid(1000)
}

pub fn shown_list(device: &str, mut tabs: Vec<String>, now_secs: Secs) -> Entity {
    tabs.sort();
    tabs.dedup();
    Entity {
        id: Some(shown_key(device)),
        seen: Some(now_secs),
        shown: tabs,
        ..Entity::default()
    }
}

pub fn received(mut list: Entity, now_secs: Secs) -> Entity {
    list.seen = Some(list.seen().min(now_secs));
    list
}

pub fn gone(arrived_ms: Millis, devices_heard_ms: Option<Millis>, listed: bool) -> bool {
    !listed && devices_heard_ms.is_some_and(|heard| heard > arrived_ms)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShownWrite {
    pub deleted: Vec<String>,
    pub put: Option<Entity>,
}

impl ShownWrite {
    pub fn is_empty(&self) -> bool {
        self.deleted.is_empty() && self.put.is_none()
    }
}

pub fn write_shown(
    lists: &ShownLists,
    here: &str,
    ours: impl Fn(&str) -> bool,
    gone: impl Fn(&str) -> bool,
    tabs: Vec<String>,
    used: bool,
    now_secs: Secs,
) -> ShownWrite {
    let mut write = ShownWrite::default();
    if here.is_empty() {
        return write;
    }
    let key = shown_key(here);
    for (each, list) in lists {
        if *each == key || !is_shown_key(each) {
            continue;
        }
        let device = device_of(each);
        if ours(device) || (gone(device) && list.seen() + SHOWN_FORGOTTEN_SECS <= now_secs) {
            write.deleted.push(each.clone());
        }
    }
    let written = lists.get(&key);
    if tabs.is_empty() {
        if written.is_some() {
            write.deleted.push(key);
        }
        return write;
    }
    let mut wanted = shown_list(here, tabs, now_secs);
    if let Some(written) = written
        && !used
    {
        wanted.seen = Some(written.seen());
    }
    if written.is_none_or(|written| {
        written.shown != wanted.shown || (used && written.seen() + SHOWN_RENEWAL_SECS <= now_secs)
    }) {
        write.put = Some(wanted);
    }
    write
}

pub fn shown_by_us(lists: &ShownLists, ours: impl Fn(&str) -> bool) -> Vec<String> {
    (lists.keys())
        .filter(|key| is_shown_key(key) && ours(device_of(key)))
        .cloned()
        .collect()
}

pub fn shown_elsewhere(
    lists: &ShownLists,
    elsewhere: impl Fn(&str) -> bool,
) -> BTreeMap<String, Secs> {
    let mut tabs = BTreeMap::new();
    for (key, list) in lists {
        if !is_shown_key(key) || !elsewhere(device_of(key)) {
            continue;
        }
        for tab in &list.shown {
            let since = tabs.entry(tab.clone()).or_insert(list.seen());
            *since = (*since).max(list.seen());
        }
    }
    tabs
}

#[derive(Clone, Debug, Default)]
pub struct ShownRecords {
    lists: ShownLists,
    arrived_ms: BTreeMap<String, Millis>,
    devices_heard_ms: Option<Millis>,
    leaving: Option<Vec<String>>,
}

impl ShownRecords {
    pub fn lists(&self) -> &ShownLists {
        &self.lists
    }

    pub fn leaving(&self) -> bool {
        self.leaving.is_some()
    }

    pub fn load(&mut self, key: &str, list: Entity, now_ms: Millis) {
        self.lists.insert(key.to_owned(), list);
        self.arrived_ms.insert(key.to_owned(), now_ms);
    }

    pub fn take(&mut self, key: &str, data: Option<&[u8]>, now_ms: Millis) -> bool {
        if !is_shown_key(key) {
            return false;
        }
        match data {
            None => {
                self.lists.remove(key);
                self.arrived_ms.remove(key);
            }
            Some(data) => {
                if let Some(list) = parse_shown(data) {
                    self.lists
                        .insert(key.to_owned(), received(list, seconds(now_ms)));
                    self.arrived_ms.insert(key.to_owned(), now_ms);
                }
            }
        }
        true
    }

    pub fn devices_heard(&mut self, started_ms: Millis, account: &[String]) -> bool {
        let before = self.devices_heard_ms;
        self.devices_heard_ms = Some(before.map_or(started_ms, |before| before.max(started_ms)));
        self.lists.keys().any(|key| {
            let at = self.arrived_ms.get(key).copied().unwrap_or(i64::MIN);
            let listed = account.iter().any(|device| device == device_of(key));
            gone(at, self.devices_heard_ms, listed) != gone(at, before, listed)
        })
    }

    pub fn elsewhere(
        &self,
        ours: impl Fn(&str) -> bool,
        account: &[String],
    ) -> BTreeMap<String, Secs> {
        shown_elsewhere(&self.lists, |device| {
            !ours(device) && !self.gone(device, account)
        })
    }

    pub fn plan(
        &self,
        here: &str,
        ours: impl Fn(&str) -> bool,
        account: &[String],
        tabs: Vec<String>,
        used: bool,
        now_secs: Secs,
    ) -> ShownWrite {
        write_shown(
            &self.lists,
            here,
            ours,
            |device| self.gone(device, account),
            tabs,
            used,
            now_secs,
        )
    }

    pub fn write(&mut self, write: ShownWrite) -> Vec<Record> {
        let mut give: Vec<Record> = (write.deleted.iter()).map(|key| self.unshow(key)).collect();
        if let Some(put) = write.put {
            let key = put.id().to_owned();
            give.push((key.clone(), Some(put.encode())));
            self.lists.insert(key, put);
        }
        give
    }

    pub fn leave(&mut self, ours: impl Fn(&str) -> bool) -> Option<Vec<Record>> {
        let keys = shown_by_us(&self.lists, ours);
        if keys.is_empty() {
            return None;
        }
        let give = keys.iter().map(|key| self.unshow(key)).collect();
        self.leaving = Some(keys);
        Some(give)
    }

    pub fn applied(&mut self, unsynced: impl Fn(&str) -> bool) -> bool {
        if self
            .leaving
            .as_ref()
            .is_some_and(|keys| !keys.iter().any(|key| unsynced(key)))
        {
            return self.left();
        }
        false
    }

    pub fn left(&mut self) -> bool {
        self.leaving.take().is_some()
    }

    pub fn clear(&mut self) -> bool {
        self.lists.clear();
        self.arrived_ms.clear();
        self.devices_heard_ms = None;
        self.left()
    }

    fn gone(&self, device: &str, account: &[String]) -> bool {
        let at = self
            .arrived_ms
            .get(&shown_key(device))
            .copied()
            .unwrap_or(i64::MIN);
        gone(
            at,
            self.devices_heard_ms,
            account.iter().any(|each| each == device),
        )
    }

    fn unshow(&mut self, key: &str) -> Record {
        self.lists.remove(key);
        self.arrived_ms.remove(key);
        (key.to_owned(), None)
    }
}

#[cfg(test)]
mod tests;
