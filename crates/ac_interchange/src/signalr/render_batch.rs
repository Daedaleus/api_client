//! Render batches: how Blazor Server tells the page what to change.
//!
//! Layout (`RenderBatchWriter.cs`): the changes per component, the frames
//! (elements, texts, attributes) they refer to, ids of what is gone, the
//! strings – and at the very end where each of these starts. All numbers are
//! little-endian.
//!
//! The changes keep the names they have in Blazor's source; frames are shown
//! as the HTML they stand for. Event handlers show their id, which is what
//! the page sends back when something is clicked.

use std::cell::Cell;
use std::fmt::Write as _;

use serde_json::{Map, Value, json};

const INT: usize = 4;
const LONG: usize = 8;
const EDIT_LENGTH: usize = 4 * INT;
const FRAME_LENGTH: usize = 5 * INT;
/// Five numbers at the end say where the parts start.
const FOOTER_LENGTH: usize = 5 * INT;
/// Elements in elements; deeper ones are left out.
const MAX_DEPTH: usize = 200;
/// How much a batch may unfold to: entries can refer to the same data again
/// and again, so a small one could otherwise fill the memory.
const MAX_WORK: usize = 32 * 1024 * 1024;
/// What an entry counts for, next to the length of its texts.
const ENTRY_WORK: usize = 64;

/// The changes of a batch; `None` if the bytes are none.
pub(super) fn read(bytes: &[u8]) -> Option<Value> {
    let batch = Batch::new(bytes)?;
    let mut object = Map::new();
    let components = batch
        .table(batch.components, INT)?
        .map(|entry| batch.component(batch.offset(entry)?))
        .collect::<Option<Vec<_>>>()?;
    object.insert("components".into(), components.into());
    let disposed = batch
        .table(batch.disposed_components, INT)?
        .map(|entry| batch.int(entry).map(Value::from))
        .collect::<Option<Vec<_>>>()?;
    if !disposed.is_empty() {
        object.insert("disposedComponents".into(), disposed.into());
    }
    let handlers = batch
        .table(batch.disposed_handlers, LONG)?
        .map(|entry| batch.long(entry).map(Value::from))
        .collect::<Option<Vec<_>>>()?;
    if !handlers.is_empty() {
        object.insert("disposedEventHandlers".into(), handlers.into());
    }
    Some(Value::Object(object))
}

/// How the strings are written; newer versions of Blazor may use UTF-16.
#[derive(Clone, Copy, PartialEq)]
enum Strings {
    Utf8,
    Utf16,
}

struct Batch<'a> {
    bytes: &'a [u8],
    components: usize,
    frames: usize,
    disposed_components: usize,
    disposed_handlers: usize,
    strings: usize,
    written_as: Strings,
    work: Cell<usize>,
}

impl<'a> Batch<'a> {
    fn new(bytes: &'a [u8]) -> Option<Self> {
        let footer = bytes.len().checked_sub(FOOTER_LENGTH)?;
        let mut batch = Self {
            bytes,
            components: 0,
            frames: 0,
            disposed_components: 0,
            disposed_handlers: 0,
            strings: 0,
            written_as: Strings::Utf8,
            work: Cell::new(MAX_WORK),
        };
        batch.components = batch.offset(footer)?;
        batch.frames = batch.offset(footer + INT)?;
        batch.disposed_components = batch.offset(footer + 2 * INT)?;
        batch.disposed_handlers = batch.offset(footer + 3 * INT)?;
        batch.strings = batch.offset(footer + 4 * INT)?;
        batch.written_as = batch.strings_written_as(footer)?;
        Some(batch)
    }

    /// The strings follow each other without gaps up to their table: only
    /// one way to read their lengths fits.
    fn strings_written_as(&self, footer: usize) -> Option<Strings> {
        let table = footer.checked_sub(self.strings)?;
        let mut starts = (0..table / INT)
            .map(|index| self.offset(self.strings + index * INT))
            .collect::<Option<Vec<_>>>()?;
        starts.push(self.strings);
        [Strings::Utf8, Strings::Utf16].into_iter().find(|form| {
            starts.windows(2).all(|pair| {
                self.string_range(pair[0], *form)
                    .is_some_and(|(_, end)| end == pair[1])
            })
        })
    }

    /// Where the text of the string at `start` begins and ends.
    fn string_range(&self, start: usize, form: Strings) -> Option<(usize, usize)> {
        let (length, begin) = match form {
            Strings::Utf8 => {
                let mut length = 0;
                let mut at = start;
                loop {
                    let byte = *self.bytes.get(at)?;
                    let shift = 7 * (at - start);
                    if shift > 28 {
                        return None;
                    }
                    length |= usize::from(byte & 0x7f) << shift;
                    at += 1;
                    if byte & 0x80 == 0 {
                        break (length, at);
                    }
                }
            }
            Strings::Utf16 => (self.offset(start)?.checked_mul(2)?, start + INT),
        };
        let end = begin.checked_add(length)?;
        (end <= self.bytes.len()).then_some((begin, end))
    }

    /// Counts work; `None` when there is too much of it.
    fn spend(&self, amount: usize) -> Option<()> {
        self.work.set(self.work.get().checked_sub(amount)?);
        Some(())
    }

    fn int(&self, at: usize) -> Option<i32> {
        let bytes = self.bytes.get(at..at.checked_add(INT)?)?;
        Some(i32::from_le_bytes(bytes.try_into().ok()?))
    }

    fn long(&self, at: usize) -> Option<u64> {
        let bytes = self.bytes.get(at..at.checked_add(LONG)?)?;
        Some(u64::from_le_bytes(bytes.try_into().ok()?))
    }

    /// A number that is a position, count or length.
    fn offset(&self, at: usize) -> Option<usize> {
        usize::try_from(self.int(at)?).ok()
    }

    /// The entries of a table: its count, then entries of `length` bytes.
    fn table(&self, at: usize, length: usize) -> Option<impl Iterator<Item = usize> + use<>> {
        let count = self.offset(at)?;
        let start = at + INT;
        let end = start.checked_add(count.checked_mul(length)?)?;
        if end > self.bytes.len() {
            return None;
        }
        self.spend(count.checked_mul(ENTRY_WORK)?)?;
        Some((0..count).map(move |index| start + index * length))
    }

    /// The string whose number is at `at`; null is empty, as on the page.
    fn string(&self, at: usize) -> Option<String> {
        let index = self.int(at)?;
        if index == -1 {
            return Some(String::new());
        }
        let entry = usize::try_from(index).ok()?.checked_mul(INT)?;
        let start = self.offset(self.strings.checked_add(entry)?)?;
        let (begin, end) = self.string_range(start, self.written_as)?;
        self.spend(end - begin)?;
        let text = &self.bytes[begin..end];
        Some(match self.written_as {
            Strings::Utf8 => String::from_utf8_lossy(text).into_owned(),
            Strings::Utf16 => {
                let (units, _) = text.as_chunks::<2>();
                let units: Vec<u16> = units.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
                String::from_utf16_lossy(&units)
            }
        })
    }

    fn component(&self, at: usize) -> Option<Value> {
        let edits = self
            .table(at + INT, EDIT_LENGTH)?
            .map(|edit| self.edit(edit))
            .collect::<Option<Vec<_>>>()?;
        Some(json!({ "component": self.int(at)?, "edits": edits }))
    }

    fn edit(&self, at: usize) -> Option<Value> {
        let sibling = self.int(at + INT)?;
        let refers_to = at + 2 * INT;
        Some(match self.int(at)? {
            1 => {
                let mut html = String::new();
                self.html(self.offset(refers_to)?, 0, &mut html)?;
                json!({ "edit": "prependFrame", "sibling": sibling, "html": html })
            }
            2 => json!({ "edit": "removeFrame", "sibling": sibling }),
            3 => {
                let mut html = String::new();
                self.attribute(self.frame(self.offset(refers_to)?)?, &mut html)?;
                let attribute = html.trim_start();
                json!({ "edit": "setAttribute", "sibling": sibling, "attribute": attribute })
            }
            4 => {
                let name = self.string(at + 3 * INT)?;
                json!({ "edit": "removeAttribute", "sibling": sibling, "attribute": name })
            }
            5 => {
                let text = self.string(self.frame(self.offset(refers_to)?)? + INT)?;
                json!({ "edit": "updateText", "sibling": sibling, "text": text })
            }
            6 => json!({ "edit": "stepIn", "sibling": sibling }),
            7 => json!({ "edit": "stepOut" }),
            8 => {
                let html = self.string(self.frame(self.offset(refers_to)?)? + INT)?;
                json!({ "edit": "updateMarkup", "sibling": sibling, "html": html })
            }
            9 => {
                let to = self.int(refers_to)?;
                json!({ "edit": "permutationListEntry", "sibling": sibling, "to": to })
            }
            10 => json!({ "edit": "permutationListEnd" }),
            other => json!({ "edit": other, "sibling": sibling }),
        })
    }

    /// Where the frame with this number is.
    fn frame(&self, index: usize) -> Option<usize> {
        if index >= self.offset(self.frames)? {
            return None;
        }
        self.spend(ENTRY_WORK)?;
        Some(self.frames + INT + index * FRAME_LENGTH)
    }

    /// Writes a frame with what is in it; gives the number of the next one.
    fn html(&self, index: usize, depth: usize, html: &mut String) -> Option<usize> {
        let at = self.frame(index)?;
        // Frames with content say how many they are, themselves included.
        let end = || Some(index + self.offset(at + INT)?.max(1));
        match self.int(at)? {
            1 => {
                let end = end()?;
                self.element(at, index + 1..end, depth, html)?;
                return Some(end);
            }
            2 => push_escaped(html, &self.string(at + INT)?),
            4 => {
                let component = self.int(at + 2 * INT)?;
                let _ = write!(html, "<!-- component {component} -->");
                return end();
            }
            5 => {
                let end = end()?;
                self.children(index + 1..end, depth, html)?;
                return Some(end);
            }
            8 => html.push_str(&self.string(at + INT)?),
            // The page does not need the others.
            _ => {}
        }
        Some(index + 1)
    }

    fn element(
        &self,
        at: usize,
        content: std::ops::Range<usize>,
        depth: usize,
        html: &mut String,
    ) -> Option<()> {
        let name = self.string(at + 2 * INT)?;
        html.push('<');
        html.push_str(&name);
        // Attributes come first.
        let mut next = content.start;
        while next < content.end {
            let frame = self.frame(next)?;
            if self.int(frame)? != ATTRIBUTE {
                break;
            }
            self.attribute(frame, html)?;
            next += 1;
        }
        html.push('>');
        self.children(next..content.end, depth, html)?;
        if !VOID_ELEMENTS.contains(&name.as_str()) {
            html.push_str("</");
            html.push_str(&name);
            html.push('>');
        }
        Some(())
    }

    fn children(
        &self,
        content: std::ops::Range<usize>,
        depth: usize,
        html: &mut String,
    ) -> Option<()> {
        if depth >= MAX_DEPTH {
            html.push('…');
            return Some(());
        }
        let mut next = content.start;
        while next < content.end {
            next = self.html(next, depth + 1, html)?;
        }
        Some(())
    }

    /// ` name="value"`, for an event ` onclick="[event handler 3]"`.
    fn attribute(&self, at: usize, html: &mut String) -> Option<()> {
        let name = self.string(at + INT)?;
        let value = self.string(at + 2 * INT)?;
        let handler = self.long(at + 3 * INT)?;
        html.push(' ');
        html.push_str(&name);
        if handler != 0 {
            let _ = write!(html, "=\"[event handler {handler}]\"");
        } else if !value.is_empty() {
            html.push_str("=\"");
            push_escaped(html, &value);
            html.push('"');
        }
        Some(())
    }
}

const ATTRIBUTE: i32 = 3;

/// Elements without an end tag.
const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

fn push_escaped(html: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => html.push_str("&amp;"),
            '<' => html.push_str("&lt;"),
            '>' => html.push_str("&gt;"),
            '"' => html.push_str("&quot;"),
            c => html.push(c),
        }
    }
}
