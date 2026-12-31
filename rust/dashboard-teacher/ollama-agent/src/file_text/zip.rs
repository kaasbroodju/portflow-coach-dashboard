//! Reads the files in a zip: Word, PowerPoint and Excel are a zip with XML.

use std::io::Read;

use flate2::read::DeflateDecoder;

/// Of one file in it. A small zip can hold something huge.
const MOST_BYTES: u64 = 100 * 1024 * 1024;

const END: &[u8] = b"PK\x05\x06";
const LISTED: &[u8] = b"PK\x01\x02";
const LOCAL: &[u8] = b"PK\x03\x04";

struct Entry {
    name: String,
    is_compressed: bool,
    size: usize,
    /// Where its own header is.
    place: usize,
}

pub struct Zip {
    bytes: Vec<u8>,
    entries: Vec<Entry>,
}

impl Zip {
    pub fn open(bytes: Vec<u8>) -> Option<Self> {
        // The list is at the end, before a remark of at most 64 kB.
        let from = bytes.len().saturating_sub(22 + 0xffff);
        let end = bytes[from..].windows(4).rposition(|part| part == END)? + from;
        let count = number(&bytes, end + 10, 2)?;
        let mut at = number(&bytes, end + 16, 4)?;
        let mut entries = Vec::new();
        for _ in 0..count {
            if bytes.get(at..at + 4)? != LISTED {
                return None;
            }
            let name = number(&bytes, at + 28, 2)?;
            let rest = number(&bytes, at + 30, 2)? + number(&bytes, at + 32, 2)?;
            entries.push(Entry {
                name: String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name)?).into(),
                is_compressed: match number(&bytes, at + 10, 2)? {
                    0 => false,
                    8 => true,
                    _ => return None,
                },
                size: number(&bytes, at + 20, 4)?,
                place: number(&bytes, at + 42, 4)?,
            });
            at += 46 + name + rest;
        }
        Some(Self { bytes, entries })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| &*entry.name)
    }

    pub fn text(&self, name: &str) -> Option<String> {
        let entry = self.entries.iter().find(|entry| entry.name == name)?;
        let place = entry.place;
        if self.bytes.get(place..place + 4)? != LOCAL {
            return None;
        }
        let head = number(&self.bytes, place + 26, 2)? + number(&self.bytes, place + 28, 2)?;
        let start = place + 30 + head;
        let data = self.bytes.get(start..start.checked_add(entry.size)?)?;
        let mut text = String::new();
        if entry.is_compressed {
            let mut data = DeflateDecoder::new(data).take(MOST_BYTES);
            data.read_to_string(&mut text).ok()?;
        } else {
            text = String::from_utf8(data.to_vec()).ok()?;
        }
        Some(text)
    }
}

/// Of so many bytes, the smallest first.
fn number(bytes: &[u8], at: usize, size: usize) -> Option<usize> {
    let bytes = bytes.get(at..at + size)?;
    let number = bytes.iter().rev();
    Some(number.fold(0, |number, byte| (number << 8) | usize::from(*byte)))
}
