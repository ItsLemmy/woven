use std::cmp::Ordering;

use super::entity::{read_varint, take_bytes, varint};

const CUSTOM_COMPRESSED_V1: u64 = 4;

pub fn key(bytes: &[u8]) -> Option<&[u8]> {
    let mut rest = bytes;
    let mut found = None;
    while !rest.is_empty() {
        let tag = read_varint(&mut rest)?;
        let field = tag >> 3;
        if field == 0 {
            return None;
        }
        match tag & 7 {
            0 => {
                read_varint(&mut rest)?;
            }
            1 => {
                take_bytes(&mut rest, 8)?;
            }
            2 => {
                let size = usize::try_from(read_varint(&mut rest)?).ok()?;
                let value = take_bytes(&mut rest, size)?;
                if field == CUSTOM_COMPRESSED_V1 {
                    found = Some(value);
                }
            }
            5 => {
                take_bytes(&mut rest, 4)?;
            }
            _ => return None,
        }
    }
    found.filter(|value| !value.is_empty())
}

pub fn valid(bytes: &[u8]) -> bool {
    key(bytes).is_some()
}

pub fn placed_before(a: &[u8], b: &[u8]) -> bool {
    order(a, b) == Ordering::Less
}

pub fn order(a: &[u8], b: &[u8]) -> Ordering {
    match (key(a), key(b)) {
        (Some(a), Some(b)) => a.cmp(b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

pub fn same(a: &[u8], b: &[u8]) -> bool {
    key(a) == key(b)
}

pub fn normalized(bytes: &[u8]) -> Vec<u8> {
    let Some(key) = key(bytes) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(key.len() + 3);
    varint(CUSTOM_COMPRESSED_V1 << 3 | 2, &mut out);
    varint(key.len() as u64, &mut out);
    out.extend_from_slice(key);
    out
}

#[cfg(test)]
mod tests;
