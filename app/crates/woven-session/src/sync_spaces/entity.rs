use super::Secs;

const VARINT: u64 = 0;
const FIXED64: u64 = 1;
const LENGTH_DELIMITED: u64 = 2;
const START_GROUP: u64 = 3;
const END_GROUP: u64 = 4;
const FIXED32: u64 = 5;

pub const TODAY_PREFIX: &str = "today:";
pub const SHOWN_PREFIX: &str = "shown:";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    #[default]
    Space = 0,
    Pin = 1,
    Folder = 2,
    Today = 3,
    TodayFolder = 4,
}

impl Kind {
    fn from_wire(value: u64) -> Option<Kind> {
        match value as u32 as i32 {
            0 => Some(Kind::Space),
            1 => Some(Kind::Pin),
            2 => Some(Kind::Folder),
            3 => Some(Kind::Today),
            4 => Some(Kind::TodayFolder),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entity {
    pub id: Option<String>,
    pub kind: Option<Kind>,
    pub space: Option<String>,
    pub parent: Option<String>,
    pub position: Option<Vec<u8>>,
    pub name: Option<String>,
    pub url: Option<String>,
    pub title: Option<String>,
    pub color: Option<u32>,
    pub icon: Option<String>,
    pub theme: Option<String>,
    pub seen: Option<Secs>,
    pub today_folder: Option<String>,
    pub shown: Vec<String>,
    pub unknown: Vec<u8>,
}

fn text(field: &Option<String>) -> &str {
    field.as_deref().unwrap_or_default()
}

impl Entity {
    pub fn id(&self) -> &str {
        text(&self.id)
    }
    pub fn kind(&self) -> Kind {
        self.kind.unwrap_or_default()
    }
    pub fn space(&self) -> &str {
        text(&self.space)
    }
    pub fn parent(&self) -> &str {
        text(&self.parent)
    }
    pub fn position(&self) -> &[u8] {
        self.position.as_deref().unwrap_or_default()
    }
    pub fn name(&self) -> &str {
        text(&self.name)
    }
    pub fn url(&self) -> &str {
        text(&self.url)
    }
    pub fn title(&self) -> &str {
        text(&self.title)
    }
    pub fn icon(&self) -> &str {
        text(&self.icon)
    }
    pub fn theme(&self) -> &str {
        text(&self.theme)
    }
    pub fn seen(&self) -> Secs {
        self.seen.unwrap_or_default()
    }
    pub fn today_folder(&self) -> &str {
        text(&self.today_folder)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let string = |field: u64, value: &[u8], bytes: &mut Vec<u8>| {
            varint(field << 3 | LENGTH_DELIMITED, bytes);
            varint(value.len() as u64, bytes);
            bytes.extend_from_slice(value);
        };
        let number = |field: u64, value: u64, bytes: &mut Vec<u8>| {
            varint(field << 3 | VARINT, bytes);
            varint(value, bytes);
        };
        if let Some(id) = &self.id {
            string(1, id.as_bytes(), &mut bytes);
        }
        if let Some(kind) = self.kind {
            number(2, kind as u64, &mut bytes);
        }
        let texts = [(3, &self.space), (4, &self.parent)];
        for (field, value) in texts {
            if let Some(value) = value {
                string(field, value.as_bytes(), &mut bytes);
            }
        }
        if let Some(position) = &self.position {
            string(5, position, &mut bytes);
        }
        for (field, value) in [(6, &self.name), (7, &self.url), (8, &self.title)] {
            if let Some(value) = value {
                string(field, value.as_bytes(), &mut bytes);
            }
        }
        if let Some(color) = self.color {
            number(9, color.into(), &mut bytes);
        }
        for (field, value) in [(10, &self.icon), (11, &self.theme)] {
            if let Some(value) = value {
                string(field, value.as_bytes(), &mut bytes);
            }
        }
        if let Some(seen) = self.seen {
            number(12, seen as u64, &mut bytes);
        }
        if let Some(folder) = &self.today_folder {
            string(13, folder.as_bytes(), &mut bytes);
        }
        for tab in &self.shown {
            string(14, tab.as_bytes(), &mut bytes);
        }
        bytes.extend_from_slice(&self.unknown);
        bytes
    }

    pub fn decode(mut bytes: &[u8]) -> Option<Entity> {
        let mut entity = Entity::default();
        while !bytes.is_empty() {
            let start = bytes;
            let key = read_varint(&mut bytes)?;
            let field = key >> 3;
            let wire = key & 7;
            if field == 0 || field > u64::from(u32::MAX >> 3) {
                return None;
            }
            let known = match (field, wire) {
                (1 | 3 | 4 | 5 | 6 | 7 | 8 | 10 | 11 | 13 | 14, LENGTH_DELIMITED) => {
                    let size = usize::try_from(read_varint(&mut bytes)?).ok()?;
                    let value = take_bytes(&mut bytes, size)?;
                    let string = || String::from_utf8(value.to_vec()).ok();
                    match field {
                        1 => entity.id = Some(string()?),
                        3 => entity.space = Some(string()?),
                        4 => entity.parent = Some(string()?),
                        5 => entity.position = Some(value.to_vec()),
                        6 => entity.name = Some(string()?),
                        7 => entity.url = Some(string()?),
                        8 => entity.title = Some(string()?),
                        10 => entity.icon = Some(string()?),
                        11 => entity.theme = Some(string()?),
                        13 => entity.today_folder = Some(string()?),
                        _ => entity.shown.push(string()?),
                    }
                    true
                }
                (2, VARINT) => match Kind::from_wire(read_varint(&mut bytes)?) {
                    Some(kind) => {
                        entity.kind = Some(kind);
                        true
                    }
                    None => false,
                },
                (9, VARINT) => {
                    entity.color = Some(read_varint(&mut bytes)? as u32);
                    true
                }
                (12, VARINT) => {
                    entity.seen = Some(read_varint(&mut bytes)? as i64);
                    true
                }
                _ => {
                    skip(field, wire, &mut bytes)?;
                    false
                }
            };
            if !known {
                let read = start.len() - bytes.len();
                entity.unknown.extend_from_slice(&start[..read]);
            }
        }
        Some(entity)
    }
}

fn skip(field: u64, wire: u64, bytes: &mut &[u8]) -> Option<()> {
    match wire {
        VARINT => {
            read_varint(bytes)?;
        }
        FIXED64 => {
            take_bytes(bytes, 8)?;
        }
        LENGTH_DELIMITED => {
            let size = usize::try_from(read_varint(bytes)?).ok()?;
            take_bytes(bytes, size)?;
        }
        START_GROUP => loop {
            let key = read_varint(bytes)?;
            if key & 7 == END_GROUP {
                return (key >> 3 == field).then_some(());
            }
            if key >> 3 == 0 {
                return None;
            }
            skip(key >> 3, key & 7, bytes)?;
        },
        FIXED32 => {
            take_bytes(bytes, 4)?;
        }
        _ => return None,
    }
    Some(())
}

pub fn written_by_newer(entity: &Entity) -> bool {
    !entity.unknown.is_empty()
}

pub fn same_entity(a: &Entity, b: &Entity, ignore_title: bool) -> bool {
    if ignore_title {
        Entity {
            title: None,
            ..a.clone()
        } == Entity {
            title: None,
            ..b.clone()
        }
    } else {
        a == b
    }
}

pub fn node_key(key: &str) -> &str {
    key.strip_prefix(TODAY_PREFIX).unwrap_or(key)
}

pub fn lowercase_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
        })
}

pub fn parse(bytes: &[u8]) -> Option<Entity> {
    let entity = Entity::decode(bytes)?;
    let today = matches!(entity.kind(), Kind::Today | Kind::TodayFolder);
    (entity.id().starts_with(TODAY_PREFIX) == today && lowercase_uuid(node_key(entity.id())))
        .then_some(entity)
}

pub fn is_shown_key(key: &str) -> bool {
    key.len() > SHOWN_PREFIX.len() && key.starts_with(SHOWN_PREFIX)
}

pub fn parse_shown(bytes: &[u8]) -> Option<Entity> {
    Entity::decode(bytes).filter(|list| is_shown_key(list.id()))
}

pub fn valid(bytes: &[u8]) -> bool {
    parse(bytes).is_some() || parse_shown(bytes).is_some()
}

pub(super) fn varint(mut value: u64, bytes: &mut Vec<u8>) {
    while value >= 0x80 {
        bytes.push(value as u8 | 0x80);
        value >>= 7;
    }
    bytes.push(value as u8);
}

pub(super) fn read_varint(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

pub(super) fn take_bytes<'a>(bytes: &mut &'a [u8], size: usize) -> Option<&'a [u8]> {
    if bytes.len() < size {
        return None;
    }
    let (taken, rest) = bytes.split_at(size);
    *bytes = rest;
    Some(taken)
}

#[cfg(test)]
mod tests;
