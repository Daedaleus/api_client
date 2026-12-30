//! XML re-indented for reading. Tags, attributes and text stay exactly as
//! received; only the space between tags changes, and only where an element
//! contains nothing but elements.

use roxmltree::{Document, Node};

const INDENT: &str = "  ";
/// Deeper documents are shown as received.
const MAX_DEPTH: usize = 200;

/// `text` with a line per element; `None` if it is no XML this reads (or has
/// a document type).
pub(super) fn reindent(text: &str) -> Option<String> {
    let text = text.trim();
    let document = Document::parse(text).ok()?;
    let mut nodes = document.root().children().peekable();
    let mut out = String::with_capacity(text.len() * 2);
    // The XML declaration is no node.
    out.push_str(text[..nodes.peek()?.range().start].trim());
    for node in nodes {
        line(&mut out, 0);
        write(&mut out, text, node, 0)?;
    }
    Some(out)
}

fn write(out: &mut String, text: &str, node: Node<'_, '_>, depth: usize) -> Option<()> {
    let whole = node.range();
    let (Some(first), Some(last)) = (node.first_child(), node.last_child()) else {
        out.push_str(&text[whole]);
        return Some(());
    };
    let opening = &text[whole.start..first.range().start];
    if holds_text(node) || !opening.ends_with('>') {
        out.push_str(&text[whole]);
        return Some(());
    }
    if depth == MAX_DEPTH {
        return None;
    }
    out.push_str(opening);
    for child in node.children().filter(|child| !child.is_text()) {
        line(out, depth + 1);
        write(out, text, child, depth + 1)?;
    }
    line(out, depth);
    out.push_str(&text[last.range().end..whole.end]);
    Some(())
}

/// Whether spaces in `node` can mean something.
fn holds_text(node: Node<'_, '_>) -> bool {
    let mut children = node.children();
    let has_text = children.any(|child| {
        child
            .text()
            .is_some_and(|text| child.is_text() && !text.trim().is_empty())
    });
    let only_space = node.children().all(|child| child.is_text());
    let preserved = node.attribute(("http://www.w3.org/XML/1998/namespace", "space"));
    has_text || only_space || preserved == Some("preserve")
}

fn line(out: &mut String, depth: usize) {
    if out.is_empty() {
        return;
    }
    out.push('\n');
    out.push_str(&INDENT.repeat(depth));
}

#[cfg(test)]
#[path = "../tests/xml.rs"]
mod tests;
