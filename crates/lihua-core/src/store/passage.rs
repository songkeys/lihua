//! Shows why a search found a letter: what was looked for, marked in the
//! sentence it stands in.

use std::ops::Range;

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use super::index::{stands_alone, usual};
use crate::body::on_one_line;

/// How long a passage is, how far apart what it shows may stand, and how much
/// of a sentence may come before that. A Chinese character takes two columns.
const LENGTH: usize = 200;
const TOGETHER: usize = 120;
const LEAD: usize = 24;

/// Words next to each other that somebody looks for, as FTS5 reads them.
#[derive(Clone, Debug)]
pub(super) struct Sought {
    words: Vec<String>,
    /// Whether the last may go on.
    begins: bool,
}

impl Sought {
    pub fn new(text: &str, begins: bool) -> Sought {
        Sought { words: words(text).into_iter().map(|at| plain(&text[at]).collect()).collect(), begins }
    }

    pub fn is_in(&self, text: &str) -> bool {
        let words = words(text);
        (0..words.len()).any(|i| self.opens(text, &words[i..]))
    }

    /// Whether the words of `text` that stand `at` these places begin with it.
    fn opens(&self, text: &str, at: &[Range<usize>]) -> bool {
        let Some(last) = self.words.len().checked_sub(1).filter(|last| *last < at.len()) else { return false };
        let is = |(i, sought): (usize, &String)| is(&text[at[i].clone()], sought, self.begins && i == last);
        self.words.iter().enumerate().all(is)
    }
}

/// Where the words of a text stand in it.
fn words(text: &str) -> Vec<Range<usize>> {
    let mut words: Vec<Range<usize>> = vec![];
    let mut open = false;
    for (at, c) in text.char_indices() {
        let alone = stands_alone(c);
        if open && !alone && (c.is_alphanumeric() || is_combining_mark(c)) {
            words.last_mut().expect("one was begun").end = at + c.len_utf8();
        } else if c.is_alphanumeric() {
            words.push(at..at + c.len_utf8());
            open = !alone;
        } else {
            open = false;
        }
    }
    words
}

/// The signs of a word the way it is looked for: in small letters without
/// accents, which nobody has to type.
fn plain(word: &str) -> impl Iterator<Item = char> {
    word.chars().map(usual).nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase)
}

/// Whether a `word` is what is `sought`, or begins with it if it may go on.
fn is(word: &str, sought: &str, goes_on: bool) -> bool {
    // Most are of this kind, and there may be thousands of them.
    if word.is_ascii() {
        let begins = word.get(..sought.len()).is_some_and(|start| start.eq_ignore_ascii_case(sought));
        return begins && (goes_on || word.len() == sought.len());
    }
    let mut signs = plain(word);
    sought.chars().all(|c| signs.next() == Some(c)) && (goes_on || signs.next().is_none())
}

/// Where in `text` something that is sought stands, and which of it.
fn matches(text: &str, sought: &[Sought]) -> Vec<(Range<usize>, usize)> {
    let words = words(text);
    let mut found = vec![];
    for i in 0..words.len() {
        let rest = &words[i..];
        for (which, one) in sought.iter().enumerate().filter(|(_, one)| one.opens(text, rest)) {
            found.push((rest[0].start..rest[one.words.len() - 1].end, which));
        }
    }
    found
}

/// `text` cut so that every second piece is something that was looked for. No
/// pieces where there is nothing of it.
pub(super) fn marked(text: &str, sought: &[Sought]) -> Vec<String> {
    cut(text, 0..text.len(), &matches(text, sought))
}

/// The same for the part of a long text that shows the most of it.
pub(super) fn passage(text: &str, sought: &[Sought]) -> Vec<String> {
    let matches = matches(text, sought);
    let (mut most, mut first) = (0, 0);
    for (i, (at, _)) in matches.iter().enumerate() {
        let end = after(text, at.start, TOGETHER);
        let near = matches[i..].iter().take_while(|(at, _)| at.end <= end);
        let mut here: Vec<_> = near.map(|(_, which)| which).collect();
        here.sort_unstable();
        here.dedup();
        if here.len() > most {
            (most, first) = (here.len(), at.start);
        }
        if most == sought.len() {
            break;
        }
    }
    let (start, whole) = beginning(text, first);
    let end = ending(text, start);
    let mut pieces = cut(text, start..end, &matches);
    if let Some(piece) = pieces.first_mut() {
        *piece = format!("{}{}", if whole { "" } else { "…" }, piece.trim_start());
    }
    if let Some(piece) = pieces.last_mut() {
        *piece = format!("{}{}", piece.trim_end(), if end < text.trim_end().len() { "…" } else { "" });
    }
    pieces
}

fn cut(text: &str, part: Range<usize>, matches: &[(Range<usize>, usize)]) -> Vec<String> {
    let mut marks: Vec<Range<usize>> = vec![];
    for (at, _) in matches.iter().filter(|(at, _)| part.start <= at.start && at.end <= part.end) {
        match marks.last_mut() {
            Some(last) if at.start <= last.end => last.end = last.end.max(at.end),
            _ => marks.push(at.clone()),
        }
    }
    if marks.is_empty() {
        return vec![];
    }
    let mut pieces = vec![];
    let mut end = part.start;
    for mark in marks {
        pieces.push(on_one_line(&text[end..mark.start]));
        pieces.push(on_one_line(&text[mark.clone()]));
        end = mark.end;
    }
    pieces.push(on_one_line(&text[end..part.end]));
    pieces
}

/// Where to begin so that what stands at `at` can be understood: with its
/// sentence, or, if that begins too far ahead, with the words before it. Says
/// whether it is the sentence.
fn beginning(text: &str, at: usize) -> (usize, bool) {
    let mut room = LEAD;
    let mut word = at;
    for (i, c) in text[..at].char_indices().rev() {
        let next = i + c.len_utf8();
        let ends = match c {
            '\n' | '。' | '！' | '？' => true,
            '.' | '!' | '?' => text[next..].starts_with(char::is_whitespace),
            _ => false,
        };
        if ends {
            return (next, true);
        }
        if room < columns(c) {
            return (word, false);
        }
        room -= columns(c);
        if c.is_whitespace() || stands_alone(c) {
            word = if c.is_whitespace() { next } else { i };
        }
    }
    (0, true)
}

/// Where a passage from `start` on ends: not in the middle of a word.
fn ending(text: &str, start: usize) -> usize {
    let end = after(text, start, LENGTH);
    let inside = |c: char| c.is_alphanumeric() && !stands_alone(c);
    if text[end..].starts_with(inside) && text[..end].ends_with(inside) {
        return text[start..end].rfind(char::is_whitespace).map_or(end, |space| start + space);
    }
    end
}

/// The place in `text` so many columns after `from`, or its end.
fn after(text: &str, from: usize, mut room: usize) -> usize {
    for (at, c) in text[from..].char_indices() {
        if room < columns(c) {
            return from + at;
        }
        room -= columns(c);
    }
    text.len()
}

fn columns(c: char) -> usize {
    if stands_alone(c) { 2 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sought(text: &str) -> Vec<Sought> {
        text.split(' ').map(|word| Sought::new(word, word.is_ascii())).collect()
    }

    #[test]
    fn what_was_looked_for_is_every_second_piece() {
        assert_eq!(marked("Re: Invoice 118", &sought("inv")), ["Re: ", "Invoice", " 118"]);
        assert_eq!(marked("Café and cafe\u{301}", &sought("cafe")), ["", "Café", " and ", "cafe\u{301}", ""]);
        assert_eq!(marked("明天的发票和合同", &sought("发票 合同")), ["明天的", "发票", "和", "合同", ""]);
        // What stands next to each other is one mark, and half a phrase is none.
        assert_eq!(marked("电子发票", &sought("电子 发票")), ["", "电子发票", ""]);
        assert!(marked("发一张票", &sought("发票")).is_empty());
        assert_eq!(marked("the code is new", &[Sought::new("code is", false)]), ["the ", "code is", " new"]);
    }

    #[test]
    fn a_passage_begins_with_its_sentence() {
        let letter = "Dear Li Hua,\n\nIt is done.  I land on 14 March at\n10:25, Terminal 3. Three questions.";
        let found = passage(letter, &sought("march"));
        assert_eq!(found, ["I land on 14 ", "March", " at 10:25, Terminal 3. Three questions."]);
        let found = passage("票订好了。早上九点的车，下午一点半到", &sought("九点"));
        assert_eq!(found, ["早上", "九点", "的车，下午一点半到"]);
    }

    #[test]
    fn a_long_one_is_cut_between_words() {
        let filler = "word ".repeat(100);
        let found = passage(&format!("{filler}needle {filler}"), &sought("needle"));
        assert_eq!(found[0], "…word word word word ");
        assert!(found[2].starts_with(" word") && found[2].ends_with("word…"), "{found:?}");
        assert!(found.concat().chars().count() <= LENGTH + 2);
    }

    #[test]
    fn it_is_where_most_of_it_stands_together() {
        let filler = "nothing here. ".repeat(20);
        let letter = format!("The bill came. {filler}Both the bill and the contract are here.");
        assert_eq!(passage(&letter, &sought("contract bill"))[..4], ["Both the ", "bill", " and the ", "contract"]);
    }
}
