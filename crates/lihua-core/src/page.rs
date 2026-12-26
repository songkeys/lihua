//! Reads a page that a stranger made, and gives up on one that is there to keep
//! a machine busy. There is a tree for whatever is written, and a few kilobytes
//! can ask for gigabytes: what stands open at the end of a paragraph is opened
//! again in each one that follows.

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use dom_query::{Document as Dom, NodeId};
use html5ever::{
    LocalName, TokenizerResult, local_name, ns,
    tokenizer::{BufferQueue, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer},
    tree_builder::{Tracer, TreeBuilder, TreeBuilderOpts},
};

/// How much work a page may be, in nanoseconds or so. It is counted and not
/// measured, so that a letter reads the same on every machine. A newsletter of
/// fifteen thousand elements takes a quarter of it.
const MOST: usize = 80_000_000;
/// How much is read between two looks at the clock, in bytes, and how long that
/// may take.
const PIECE: usize = 4096;
const MOMENT: Duration = Duration::from_micros(50);
/// How far a tag may fall behind that. Each of its attributes is held against
/// all before it, and nothing tells how many there are until it ends.
const PATIENCE: Duration = Duration::from_millis(50);

/// The tree of a page, unless it takes too much to make it.
pub fn read(html: &str) -> Option<Dom> {
    let builder = Builder {
        tree: TreeBuilder::new(Dom::default(), TreeBuilderOpts { scripting_enabled: false, ..Default::default() }),
        work: Cell::new(0),
        tokens: Cell::new(0),
        open: Cell::default(),
    };
    let parser = Tokenizer::new(builder, Default::default());
    let input = BufferQueue::default();
    let (mut rest, mut tokens, mut behind) = (html, 0, Duration::ZERO);
    while !rest.is_empty() {
        let (piece, after) = rest.split_at(rest.floor_char_boundary(PIECE));
        rest = after;
        input.push_back(piece.into());
        let start = Instant::now();
        while !matches!(parser.feed(&input), TokenizerResult::Done) {}
        if parser.sink.tokens.get() == tokens {
            // One long wait is the machine's and not the tag's.
            behind = (behind + start.elapsed().min(PATIENCE / 4)).saturating_sub(MOMENT);
        } else {
            (tokens, behind) = (parser.sink.tokens.get(), Duration::ZERO);
        }
        if parser.sink.work.get() > MOST || behind > PATIENCE {
            return None;
        }
    }
    parser.end();
    (parser.sink.work.get() <= MOST).then_some(parser.sink.tree.sink)
}

struct Builder {
    tree: TreeBuilder<NodeId, Dom>,
    work: Cell<usize>,
    tokens: Cell<usize>,
    open: Cell<Open>,
}

/// What stands open, or will be opened again.
#[derive(Clone, Copy, Default)]
struct Open {
    /// How many nodes there were at the last count.
    nodes: usize,
    all: usize,
    /// How many elements there are from the last cell on, where most searches end.
    near: usize,
    marks: usize,
    /// How many attributes the marks have, and how long their values are.
    attributes: usize,
    bytes: usize,
    /// How long the addresses are among those.
    link: usize,
}

/// Whether another tag of this kind is held against those that stand open.
fn is_mark(name: &LocalName) -> bool {
    matches!(
        *name,
        local_name!("html")
            | local_name!("body")
            | local_name!("a")
            | local_name!("b")
            | local_name!("big")
            | local_name!("code")
            | local_name!("em")
            | local_name!("font")
            | local_name!("i")
            | local_name!("nobr")
            | local_name!("s")
            | local_name!("small")
            | local_name!("strike")
            | local_name!("strong")
            | local_name!("tt")
            | local_name!("u")
    )
}

impl TokenSink for Builder {
    type Handle = NodeId;

    fn process_token(&self, token: Token, line: u64) -> TokenSinkResult<NodeId> {
        let open = self.open.get();
        let mut work = 200;
        // A second body gives its attributes to the first.
        let mut stale = false;
        match &token {
            Token::TagToken(tag) => {
                let own = tag.attrs.len();
                // What it belongs to is looked for from the innermost element on.
                work += 9 * open.near + own * (150 + own);
                if tag.kind == TagKind::StartTag && is_mark(&tag.name) {
                    work += 40 * (open.attributes + own * open.marks);
                    stale = matches!(tag.name, local_name!("html") | local_name!("body"));
                }
            }
            Token::CharacterTokens(text) if !text.trim().is_empty() => work += 30 * text.len(),
            _ => {}
        }
        self.work.set(self.work.get() + work);
        if self.work.get() > MOST || matches!(token, Token::ParseError(_)) {
            return TokenSinkResult::Continue;
        }
        let before = self.tree.sink.tree.len();
        let result = self.tree.process_token(token, line);
        let nodes = self.tree.sink.tree.len();
        let made = nodes - before;
        // All that is said in a link keeps its address.
        let mut work = made * (300 + 2 * open.all + 5 * open.link);
        if made > 1 {
            // Something was opened again, as if it was written again.
            work += made * 40 * open.attributes + open.bytes;
        }
        self.work.set(self.work.get() + work);
        self.tokens.set(self.tokens.get() + 1);
        if made > 1 || nodes > open.nodes + 16 || stale {
            self.open.set(Open { nodes, ..Open::default() });
            self.tree.trace_handles(self);
        }
        result
    }

    fn end(&self) {
        self.tree.end();
    }

    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        self.tree.adjusted_current_node_present_but_not_in_html_namespace()
    }
}

impl Tracer for Builder {
    type Handle = NodeId;

    fn trace_handle(&self, node: &NodeId) {
        let mut open = self.open.get();
        open.all += 1;
        open.near += 1;
        if let Some(node) = self.tree.sink.tree.get(node)
            && let Some(element) = node.element_ref()
        {
            if element.name.ns != ns!(html) {
                // The end of a drawing is looked for again and again.
                open.near += 4;
            } else if matches!(element.name.local, local_name!("td") | local_name!("th")) {
                open.near = 0;
            } else if is_mark(&element.name.local) {
                open.marks += 1;
                open.attributes += element.attrs.len();
                for attribute in &element.attrs {
                    open.bytes += attribute.value.len();
                    if attribute.name.local == local_name!("href") {
                        open.link += attribute.value.len();
                    }
                }
            }
        }
        self.open.set(open);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_made_to_keep_a_machine_busy_is_given_up() {
        let crossed = |n: usize| {
            let open: String = (0..n).map(|i| format!("<b id={i}>")).collect();
            format!("<p>{open}words{}", "</p><p>x".repeat(n))
        };
        assert!(read(&crossed(20)).is_some());
        let attributes: String = (0..200_000).map(|i| format!("a{i} ")).collect();
        for page in
            [crossed(1_000), "<div>".repeat(100_000), "<i>x</i>".repeat(1_000_000), format!("<p {attributes}>x")]
        {
            assert!(read(&page).is_none(), "{}", &page[..40]);
        }
    }

    #[test]
    fn no_real_letter_is_that_much_work() {
        // Fifteen thousand elements, sixty deep, each on a line of its own.
        let cell = "\n        <td align='left' valign='top' style='padding:8px;font-size:14px;color:#333333'>\n          \
                    <a href='https://shop.example/?u=0123456789abcdef0123456789abcdef0123456789abcdef' style='color:#0066cc'>\n            \
                    <b>A lamp</b>&nbsp;$&nbsp;40\n          </a>\n        </td>";
        let outer = "<table width='100%' cellpadding='0' cellspacing='0' border='0'><tbody><tr><td align='center'>\n"
            .repeat(14);
        let page =
            outer + &format!("<table><tbody><tr>{}\n      </tr></tbody></table>\n", cell.repeat(4)).repeat(1_000);
        assert!(read(&page).is_some());
        // A photo in the page itself.
        assert!(read(&format!("<img src='data:image/png;base64,{}'>", "iVBORw0KGgo".repeat(30_000))).is_some());
    }
}
