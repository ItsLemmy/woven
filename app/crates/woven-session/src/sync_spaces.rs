pub mod entity;
pub mod index;
pub mod live;
pub mod position;
pub mod shown;
pub mod today_folders;

use std::collections::{BTreeMap, BTreeSet};

use entity::{Entity, Kind, is_shown_key, node_key, parse, same_entity, written_by_newer};
use index::{Local, Locals, current, folder_of, is_folder, is_today, is_today_folder, node_of};
use index::{shown_here, syncs, today_key, untouched_default};
use live::{Live, NewTab, Node, Row, Snapshot, SpaceFields};
use shown::{ShownRecords, received, seconds};
use today_folders::today_folder_of;

pub type Millis = i64;
pub type Secs = i64;

pub const SETTLE_MS: Millis = 1000;
pub const SHOWN_SETTLE_MS: Millis = 2 * 60 * 1000;
pub const LEAVING_AT_MOST_MS: Millis = 3000;

pub type Record = (String, Option<Vec<u8>>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    pub give: Vec<Record>,
    pub look: bool,
    pub show: bool,
    pub archive: bool,
    pub applied: bool,
    pub left: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Merge {
    untouched: Option<Row>,
    account_has_spaces: bool,
}

#[derive(Debug, Default)]
pub struct Spaces {
    ready: bool,
    tracking: bool,
    known: BTreeMap<String, Entity>,
    waiting: BTreeSet<String>,
    pages: BTreeMap<String, String>,
    restoring: bool,
    paused: bool,
    shown: ShownRecords,
    renew: bool,
    look_armed: bool,
    show_armed: bool,
    merge: Option<Merge>,
}

struct World<'a> {
    live: &'a mut dyn Live,
    snapshot: Option<Snapshot>,
}

impl<'a> World<'a> {
    fn new(live: &'a mut dyn Live) -> Self {
        World {
            live,
            snapshot: None,
        }
    }

    fn snapshot(&mut self) -> &Snapshot {
        self.snapshot.get_or_insert_with(|| self.live.read())
    }

    fn index(&mut self) -> Locals {
        index::index(self.snapshot())
    }

    fn space(&mut self, space: Row) -> live::LiveSpace {
        index::space(self.snapshot(), space)
            .cloned()
            .unwrap_or_default()
    }

    fn change(&mut self) -> &mut dyn Live {
        self.snapshot = None;
        &mut *self.live
    }

    fn ask(&mut self) -> &mut dyn Live {
        &mut *self.live
    }

    fn no_spaces(&mut self) -> bool {
        self.snapshot().spaces.is_empty()
    }
}

impl Spaces {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ready(
        &mut self,
        records: impl IntoIterator<Item = (String, Vec<u8>)>,
        tracking: bool,
        now_ms: Millis,
    ) -> Effects {
        for (key, bytes) in records {
            let Some(entity) = Entity::decode(&bytes) else {
                continue;
            };
            if is_shown_key(&key) {
                self.shown
                    .load(&key, received(entity, seconds(now_ms)), now_ms);
            } else {
                self.known.insert(key, entity);
            }
        }
        self.ready = true;
        self.tracking = tracking;
        self.restoring = true;
        Effects {
            archive: !tracking,
            look: self.changed(),
            ..Effects::default()
        }
    }

    pub fn merging(&mut self, live: &mut dyn Live) {
        self.restoring = false;
        self.tracking = true;
        self.merge = Some(Merge {
            untouched: untouched_default(&live.read()),
            account_has_spaces: false,
        });
    }

    pub fn merged(&mut self, live: &mut dyn Live) -> Effects {
        let mut effects = Effects::default();
        if let Some(Merge {
            untouched: Some(untouched),
            account_has_spaces: true,
        }) = self.merge.take()
            && !self.paused
        {
            drop_space(&mut World::new(live), untouched);
        }
        effects.look = self.changed();
        effects
    }

    pub fn came(&mut self, live: &mut dyn Live, changes: &[Record], now_ms: Millis) -> Effects {
        let mut effects = Effects::default();
        let entities = || {
            changes
                .iter()
                .filter_map(|(_, data)| parse(data.as_deref()?))
        };
        if let Some(merge) = &mut self.merge
            && entities().any(|entity| entity.kind() == Kind::Space)
        {
            merge.account_has_spaces = true;
        }
        if !self.ready {
            return effects;
        }
        if self.paused || entities().any(|entity| written_by_newer(&entity)) {
            if !self.paused {
                live.log("browser: sync spaces paused, as a newer ilo wrote them");
            }
            self.paused = true;
            self.look_armed = false;
            self.show_armed = false;
            return effects;
        }
        let mut put = Vec::new();
        let mut deleted = Vec::new();
        for (key, data) in changes {
            if self.shown.take(key, data.as_deref(), now_ms) {
                effects.archive = true;
                continue;
            }
            let Some(data) = data else {
                self.known.remove(key);
                self.waiting.remove(key);
                deleted.push(key.clone());
                continue;
            };
            let Some(entity) = parse(data) else {
                continue;
            };
            self.known.insert(key.clone(), entity.clone());
            put.push(entity);
        }
        if !put.is_empty() || !deleted.is_empty() {
            self.apply(&mut World::new(live), put, &deleted, now_ms);
            effects.applied = true;
            effects.look = self.changed();
        }
        effects
    }

    pub fn off(&mut self) -> Effects {
        self.look_armed = false;
        self.show_armed = false;
        self.known.clear();
        let left = self.shown.clear();
        self.waiting.clear();
        self.pages.clear();
        self.restoring = false;
        self.paused = false;
        self.tracking = false;
        self.merge = None;
        Effects {
            archive: true,
            left,
            ..Effects::default()
        }
    }

    pub fn changed(&mut self) -> bool {
        if !self.ready || self.paused || self.look_armed {
            return false;
        }
        self.look_armed = true;
        true
    }

    pub fn look(&mut self, live: &mut dyn Live, now_ms: Millis) -> Effects {
        self.look_armed = false;
        let mut effects = Effects::default();
        let w = &mut World::new(live);
        if !self.ready || self.paused || !self.tracking || w.no_spaces() {
            return effects;
        }
        if self.restoring {
            self.restoring = false;
            let current = current(w.snapshot(), &self.known);
            let missed = (self.known.iter())
                .filter(|(key, _)| !current.contains_key(*key))
                .map(|(_, entity)| entity.clone())
                .collect();
            self.apply(w, missed, &[], now_ms);
            effects.applied = true;
        }
        let used = w.ask().in_use();
        effects.show = self.wait_to_show(w, used, now_ms);
        let mut current = current(w.snapshot(), &self.known);
        let mut pages = BTreeMap::new();
        let (mut sent, mut gone, mut bytes) = (0, 0, 0);
        for (key, entity) in &mut current {
            let known = self.known.get(key);
            let today = entity.kind() == Kind::Today;
            if today {
                let was = self.pages.get(key);
                let keep = known.is_some_and(|known| known.kind() == Kind::Today)
                    && was.is_none_or(|was| was == entity.url());
                pages.insert(key.clone(), entity.url().to_owned());
                if let Some(known) = known.filter(|_| keep) {
                    entity.url = Some(known.url().to_owned());
                }
            }
            if known.is_some_and(|known| same_entity(known, entity, today)) {
                continue;
            }
            let data = entity.encode();
            bytes += data.len();
            effects.give.push((key.clone(), Some(data)));
            self.known.insert(key.clone(), entity.clone());
            sent += 1;
        }
        let gone_keys: Vec<String> = (self.known.keys())
            .filter(|key| !current.contains_key(*key) && !self.waiting.contains(*key))
            .cloned()
            .collect();
        for key in gone_keys {
            self.known.remove(&key);
            effects.give.push((key, None));
            gone += 1;
        }
        self.pages = pages;
        if sent > 0 || gone > 0 {
            w.ask().log(&format!(
                "browser: sync spaces sent {sent} deleted {gone} bytes {bytes}"
            ));
        }
        effects
    }

    pub fn shown_changed(&mut self, live: &mut dyn Live, now_ms: Millis) -> bool {
        let w = &mut World::new(live);
        if !self.ready || self.paused || !self.tracking || w.no_spaces() {
            return false;
        }
        let used = w.ask().in_use();
        self.wait_to_show(w, used, now_ms)
    }

    pub fn show(&mut self, live: &mut dyn Live, now_ms: Millis) -> Effects {
        let mut effects = Effects::default();
        if !std::mem::take(&mut self.show_armed) {
            return effects;
        }
        let used = std::mem::take(&mut self.renew);
        let w = &mut World::new(live);
        if !self.ready || self.paused || self.shown.leaving() || !self.tracking || w.no_spaces() {
            return effects;
        }
        let write = self.plan(w, used, now_ms);
        if !write.is_empty() {
            effects.give = self.shown.write(write);
        }
        effects
    }

    pub fn devices_heard(&mut self, started_ms: Millis, account: &[String]) -> bool {
        self.shown.devices_heard(started_ms, account)
    }

    pub fn shown_elsewhere(&self, live: &mut dyn Live) -> BTreeMap<String, Secs> {
        if self.shown.lists().is_empty() {
            return BTreeMap::new();
        }
        let ours = self.ours(live);
        let account = live.account_devices();
        self.shown
            .elsewhere(|device| ours.contains(device), &account)
    }

    pub fn leave(&mut self, live: &mut dyn Live) -> Effects {
        self.show_armed = false;
        let done = Effects {
            left: true,
            ..Effects::default()
        };
        if !self.ready || self.paused || self.shown.leaving() || !self.tracking {
            return done;
        }
        let ours = self.ours(live);
        match self.shown.leave(|device| ours.contains(device)) {
            None => done,
            Some(give) => Effects {
                give,
                ..Effects::default()
            },
        }
    }

    pub fn applied(&mut self, unsynced: impl Fn(&str) -> bool) -> bool {
        self.shown.applied(unsynced)
    }

    pub fn left(&mut self) -> bool {
        self.shown.left()
    }

    pub fn leaving(&self) -> bool {
        self.shown.leaving()
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn tracking(&self) -> bool {
        self.tracking
    }

    fn ours(&self, live: &mut dyn Live) -> BTreeSet<String> {
        (self.shown.lists().keys())
            .map(|key| shown::device_of(key))
            .filter(|device| live.ours(device))
            .map(str::to_owned)
            .collect()
    }

    fn plan(&self, w: &mut World, used: bool, now_ms: Millis) -> shown::ShownWrite {
        let ours = self.ours(w.ask());
        let here = w.ask().here();
        let account = w.ask().account_devices();
        let tabs = shown_here(w.snapshot());
        self.shown.plan(
            &here,
            |device| ours.contains(device),
            &account,
            tabs,
            used,
            seconds(now_ms),
        )
    }

    fn wait_to_show(&mut self, w: &mut World, used: bool, now_ms: Millis) -> bool {
        if self.shown.leaving() {
            return false;
        }
        if self.show_armed {
            self.renew = self.renew || used;
            return false;
        }
        self.renew = used;
        if self.plan(w, self.renew, now_ms).is_empty() {
            return false;
        }
        self.show_armed = true;
        true
    }

    fn apply(&mut self, w: &mut World, mut put: Vec<Entity>, deleted: &[String], now_ms: Millis) {
        let handed: BTreeSet<String> = (w.snapshot().handed.iter())
            .filter(|handed| !handed.node.is_empty())
            .map(|handed| handed.node.clone())
            .collect();
        put.retain(|entity| !handed.contains(node_key(entity.id())));
        let mut index = w.index();
        let putting: BTreeSet<&str> = put.iter().map(|entity| node_key(entity.id())).collect();
        for key in deleted {
            let Some(&local) = index.get(node_key(key)) else {
                continue;
            };
            if local.row != 0
                && (putting.contains(node_key(key))
                    || is_today(&w.space(local.space), local.row) != (key != node_key(key)))
            {
                continue;
            }
            remove(w, local);
            index = w.index();
        }
        for key in std::mem::take(&mut self.waiting) {
            if let Some(entity) = self.known.get(&key) {
                put.push(entity.clone());
            }
        }
        put.sort_by(|a, b| {
            let space = |entity: &Entity| entity.kind() == Kind::Space;
            (space(b).cmp(&space(a))).then_with(|| position::order(a.position(), b.position()))
        });
        let mut progress = true;
        while progress && !put.is_empty() {
            progress = false;
            let mut at = 0;
            while at < put.len() {
                let entity = &put[at];
                let ready = entity.kind() == Kind::Space
                    || (index.contains_key(entity.space())
                        && (entity.kind() == Kind::Today
                            || entity.parent().is_empty()
                            || index.contains_key(entity.parent())));
                if !ready {
                    at += 1;
                    continue;
                }
                let entity = put.remove(at);
                self.put(w, &entity, &index, now_ms);
                index = w.index();
                progress = true;
            }
        }
        for mut entity in put {
            if index.contains_key(entity.space()) {
                entity.parent = None;
                self.put(w, &entity, &index, now_ms);
                index = w.index();
            } else {
                self.waiting.insert(entity.id().to_owned());
            }
        }
        self.make_today_folders(w);
    }

    fn make_today_folders(&self, w: &mut World) {
        let mut index = None;
        for (key, folder) in &self.known {
            if folder.kind() != Kind::TodayFolder {
                continue;
            }
            let at: &Locals = index.get_or_insert_with(|| w.index());
            let Some(&in_space) = at.get(folder.space()) else {
                continue;
            };
            if at.contains_key(node_key(key)) || in_space.row != 0 {
                continue;
            }
            let space = w.space(in_space.space);
            let tabs: Vec<Row> = (space.today.iter())
                .filter(|row| {
                    let tab =
                        (row.node.as_ref()).and_then(|node| self.known.get(&today_key(&node.id)));
                    tab.is_some_and(|tab| today_folder_of(tab, &self.known) == key)
                })
                .map(|row| row.row)
                .collect();
            let made =
                w.change()
                    .add_today_folder(in_space.space, folder.name(), folder.icon(), &tabs);
            if made != 0 {
                let node = node_for(folder);
                w.change().set_node(in_space.space, made, &node);
                index = None;
            }
        }
    }

    fn put(&self, w: &mut World, entity: &Entity, index: &Locals, now_ms: Millis) {
        let key = node_key(entity.id());
        let node = node_for(entity);
        let mut here = index.get(key).copied();
        if let Some(local) = here
            && !same_kind(w, entity, local)
        {
            return;
        }
        if entity.kind() == Kind::Space {
            let fields = SpaceFields {
                name: entity.name(),
                color: entity.color,
                icon: entity.icon(),
                theme: entity.theme(),
            };
            let space = w
                .change()
                .put_space(here.map_or(0, |here| here.space), &fields);
            if space != 0 {
                w.change().set_node(space, 0, &node);
            }
            return;
        }
        let Some(&Local { space, row: 0 }) = index.get(entity.space()) else {
            return;
        };
        if entity.kind() == Kind::TodayFolder {
            put_today_folder(w, entity, space, here.unwrap_or_default());
            return;
        }
        if let Some(local) = here
            && local.space != space
            && entity.kind() == Kind::Today
            && is_today(&w.space(local.space), local.row)
        {
            w.change().move_to_space(local.row, space);
            let moved = w.index();
            if let Some(&now_at) = moved.get(key)
                && now_at.space == space
            {
                self.put_today(w, entity, space, now_at.row, &moved, now_ms);
                return;
            }
        }
        if let Some(local) = here
            && local.space != space
        {
            remove(w, local);
            here = None;
        }
        let mut row = here.map_or(0, |here| here.row);
        if entity.kind() == Kind::Today {
            self.put_today(w, entity, space, row, index, now_ms);
            return;
        }
        let in_space = w.space(space);
        let parent = (!entity.parent().is_empty())
            .then(|| index.get(entity.parent()))
            .flatten();
        let mut folder = parent
            .filter(|parent| parent.space == space)
            .map_or(0, |parent| parent.row);
        if !is_folder(&in_space, folder) || is_today_folder(&in_space, folder) {
            folder = 0;
        }
        let at = (in_space.pinned.iter())
            .filter(|sibling| {
                sibling.row != row
                    && sibling.folder == folder
                    && (sibling.node.as_ref())
                        .is_some_and(|each| position::placed_before(&each.position, &node.position))
            })
            .count();
        let url = entity.url();
        if row == 0 && entity.kind() == Kind::Folder {
            row = w
                .change()
                .add_folder(space, entity.name(), entity.icon(), folder, at);
        } else if row == 0 {
            let tab = NewTab {
                url,
                title: entity.title(),
                name: entity.name(),
                icon: entity.icon(),
                seen: None,
            };
            row = w.change().add_tab(space, true, folder, at, &tab);
        } else {
            let same_place = node_of(&in_space, row)
                .is_some_and(|was| position::same(&was.position, &node.position));
            if is_today_folder(&in_space, row) {
                w.change().move_row(space, row, true, folder, at, "");
            } else if is_today(&in_space, row) || folder_of(&in_space, row) != folder || !same_place
            {
                w.change().move_row(space, row, true, folder, at, url);
            }
            let in_space = w.space(space);
            if is_folder(&in_space, row) {
                w.change()
                    .put_folder(space, row, entity.name(), entity.icon());
            } else if index::row(&in_space, row).map_or("", |row| row.url.as_str()) != url {
                w.change().set_pinned_url(space, row, url);
            }
        }
        if row != 0 {
            w.change().set_node(space, row, &node);
        }
    }

    fn put_today(
        &self,
        w: &mut World,
        entity: &Entity,
        space: Row,
        mut row: Row,
        index: &Locals,
        now_ms: Millis,
    ) -> Row {
        let node = node_for(entity);
        let url = entity.url();
        let title = entity.title();
        let in_space = w.space(space);
        let mut folder = 0;
        let named = today_folder_of(entity, &self.known);
        if !named.is_empty()
            && let Some(local) = index.get(node_key(named))
            && local.space == space
            && is_today_folder(&in_space, local.row)
        {
            folder = local.row;
        }
        let at = (in_space.today.iter())
            .filter(|sibling| {
                (folder == 0 || sibling.folder == folder)
                    && sibling.row != row
                    && (sibling.node.as_ref())
                        .is_some_and(|each| position::placed_before(&each.position, &node.position))
            })
            .count();
        let now_secs = seconds(now_ms);
        let seen = entity.seen.map(|seen| seen.min(now_secs));
        if row == 0 {
            if !syncs(url) {
                return 0;
            }
            let tab = NewTab {
                url,
                title,
                name: entity.name(),
                icon: entity.icon(),
                seen,
            };
            row = w.change().add_tab(space, false, folder, at, &tab);
            if row == 0 {
                return 0;
            }
        } else {
            let same_place = node_of(&in_space, row)
                .is_some_and(|was| position::same(&was.position, &node.position));
            if !is_today(&in_space, row) || folder_of(&in_space, row) != folder || !same_place {
                w.change().move_row(space, row, false, folder, at, "");
            }
            let moved = w.space(space);
            if let Some(tab) = index::row(&moved, row).filter(|tab| tab.tab) {
                if syncs(url) && url != tab.url && !tab.showing {
                    w.change().repoint(row, url, title);
                }
                w.change().see(row, seen.unwrap_or(now_secs));
            }
        }
        w.change().set_node(space, row, &node);
        if w.ask().checked() {
            let loaded = index::row(&w.space(space), row).is_some_and(|tab| tab.loaded);
            let state = if loaded { "loaded" } else { "unloaded" };
            w.ask().log(&format!(
                "browser: synced today {row} in space {space} at {at} {state} {url}"
            ));
        }
        row
    }
}

fn node_for(entity: &Entity) -> Node {
    Node {
        id: node_key(entity.id()).to_owned(),
        position: position::normalized(entity.position()),
    }
}

fn same_kind(w: &mut World, entity: &Entity, local: Local) -> bool {
    if entity.kind() == Kind::Space || local.row == 0 {
        return entity.kind() == Kind::Space && local.row == 0;
    }
    let folder = matches!(entity.kind(), Kind::Folder | Kind::TodayFolder);
    folder == is_folder(&w.space(local.space), local.row)
}

fn remove(w: &mut World, local: Local) {
    if local.row == 0 {
        w.change().delete_space(local.space);
    } else if is_folder(&w.space(local.space), local.row) {
        w.change().delete_folder(local.space, local.row);
    } else {
        w.ask().log(&format!("browser: synced close {}", local.row));
        w.change().close_tab(local.row);
    }
}

fn put_today_folder(w: &mut World, entity: &Entity, space: Row, here: Local) {
    let row = if here.space == space { here.row } else { 0 };
    if row == 0 || !is_folder(&w.space(space), row) {
        return;
    }
    if !is_today_folder(&w.space(space), row) {
        w.change().move_row(space, row, false, 0, 0, "");
        if !is_today_folder(&w.space(space), row) {
            return;
        }
    }
    w.change()
        .put_folder(space, row, entity.name(), entity.icon());
    w.change().set_node(space, row, &node_for(entity));
}

fn drop_space(w: &mut World, space: Row) {
    let snapshot = w.snapshot();
    let Some(dropped) = index::space(snapshot, space) else {
        return;
    };
    let Some(other) = (snapshot.spaces.iter())
        .find(|each| each.space != space && index::synced(each))
        .map(|each| each.space)
    else {
        return;
    };
    let today: Vec<Row> = dropped.today.iter().map(|row| row.row).collect();
    for row in today.into_iter().rev() {
        w.change().move_to_space(row, other);
    }
    w.change().delete_space(space);
}

#[cfg(test)]
mod tests;
