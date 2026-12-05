// SPDX-License-Identifier: GPL-3.0-only
//! Inline Markdown of one line (FR-MD-01…03, FR-MD-05, FR-MD-07): CommonMark 0.31 inline
//! elements plus `~~` (strikethrough) and `++` (underline).
//!
//! The parser follows the algorithm of the CommonMark specification ("Appendix: A parsing
//! strategy", "Phase 2: inline structure"): a flat list of nodes, a delimiter stack for `*`, `_`,
//! `~~`, `++` and a bracket stack for links and images. Because the result is a flat list of
//! sections with style bits, emphasis does not build a tree: a matched pair adds its style to all
//! nodes between opener and closer.

use std::ops::{BitOr, BitOrAssign};

use super::entities::ENTITIES;

/// Style bits of a text section (FR-MD-02); freely combinable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Style(u8);

impl Style {
    /// No style.
    pub const PLAIN: Self = Self(0);
    /// `**x**`, `__x__`.
    pub const BOLD: Self = Self(1);
    /// `*x*`, `_x_`.
    pub const ITALIC: Self = Self(1 << 1);
    /// `++x++`.
    pub const UNDERLINE: Self = Self(1 << 2);
    /// `~~x~~`.
    pub const STRIKE: Self = Self(1 << 3);
    /// `` `x` `` (FR-MD-07).
    pub const CODE: Self = Self(1 << 4);

    /// Whether all bits of `other` are set.
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Style {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for Style {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// A part of a line: text with style or an image (FR-MD-01 step 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Section {
    /// Text; code is text with [`Style::CODE`].
    Text {
        /// The text, escapes and entities resolved.
        text: String,
        /// Style bits.
        style: Style,
    },
    /// `![alt](path)`: the destination as written (escapes and entities resolved).
    Image {
        /// Destination; `file://` is removed when rendering (FR-MD-05).
        path: String,
    },
}

/// Parses one line that is not a rule: trims spaces, neutralizes block syntax and parses the
/// inline elements (FR-MD-01 steps 2–4).
///
/// ```
/// use pt_print_render::markdown::{Section, Style, parse_line};
///
/// assert_eq!(
///     parse_line("**fett** _x_"),
///     [
///         Section::Text { text: "fett".into(), style: Style::BOLD },
///         Section::Text { text: " ".into(), style: Style::PLAIN },
///         Section::Text { text: "x".into(), style: Style::ITALIC },
///     ]
/// );
/// ```
pub fn parse_line(line: &str) -> Vec<Section> {
    parse_inline(&neutralize(line.trim_matches([' ', '\t'])))
}

/// Inserts `\` so that block syntax at the start of a trimmed line stays text (FR-MD-01 step 3);
/// an autolink at the start stays a link (Q-62).
///
/// ```
/// use pt_print_render::markdown::neutralize;
///
/// assert_eq!(neutralize("# x"), "\\# x");
/// assert_eq!(neutralize("1. Lager"), "1\\. Lager");
/// assert_eq!(neutralize("snake_case"), "snake_case");
/// ```
pub fn neutralize(line: &str) -> String {
    let bytes = line.as_bytes();
    let escape_at = match bytes {
        [b'<', ..] if autolink(line).is_some() => None,
        [b'#' | b'>' | b'<' | b'|', ..]
        | [b'`', b'`', b'`', ..]
        | [b'~', b'~', b'~', ..]
        | [b'-' | b'+' | b'*', b' ', ..] => Some(0),
        _ => {
            let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
            let numbered = (1..=MAX_LIST_DIGITS).contains(&digits)
                && matches!(bytes.get(digits), Some(b'.' | b')'))
                && matches!(bytes.get(digits + 1), None | Some(b' '));
            numbered.then_some(digits)
        }
    };
    match escape_at {
        Some(at) => format!("{}\\{}", &line[..at], &line[at..]),
        None => line.to_owned(),
    }
}

/// Parses inline Markdown without neutralizing block syntax (FR-MD-01 step 4).
pub fn parse_inline(text: &str) -> Vec<Section> {
    let mut parser = Parser {
        src: text,
        pos: 0,
        nodes: Vec::new(),
        delims: Vec::new(),
        brackets: Vec::new(),
    };
    parser.run();
    parser.process_emphasis(0);
    flatten(parser.nodes)
}

/// Longest list number of CommonMark (9 digits).
const MAX_LIST_DIGITS: usize = 9;

/// Longest scheme of an autolink (CommonMark 6.5).
const MAX_SCHEME_LEN: usize = 32;

/// Longest decimal (7) and hexadecimal (6) numeric character reference (CommonMark 2.5).
const MAX_DECIMAL_DIGITS: usize = 7;
const MAX_HEX_DIGITS: usize = 6;

/// Characters that may start something other than plain text.
const SPECIAL: &[u8] = b"\\`*_~+[]!<&";

#[derive(Debug)]
enum Node {
    Text { text: String, style: Style },
    Image(String),
    Hidden,
}

/// An entry of the delimiter stack; `node` is the index of its text node.
#[derive(Debug)]
struct Delim {
    node: usize,
    ch: u8,
    len: usize,
    orig: usize,
    can_open: bool,
    can_close: bool,
}

/// An entry of the bracket stack (`[` or `![`).
#[derive(Debug)]
struct Bracket {
    node: usize,
    image: bool,
    active: bool,
    delim_bottom: usize,
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    nodes: Vec<Node>,
    delims: Vec<Delim>,
    brackets: Vec<Bracket>,
}

impl Parser<'_> {
    fn run(&mut self) {
        while self.pos < self.src.len() {
            let rest = &self.src[self.pos..];
            match rest.as_bytes()[0] {
                b'\\' => self.backslash(),
                b'`' => self.code_span(),
                b'*' | b'_' | b'~' | b'+' => self.delimiter_run(),
                b'[' => self.open_bracket(false, 1),
                b'!' if rest.as_bytes().get(1) == Some(&b'[') => self.open_bracket(true, 2),
                b']' => self.close_bracket(),
                b'<' => self.angle(),
                b'&' => self.entity(),
                _ => {
                    // at least one character, then up to the next special byte
                    let first = rest.chars().next().map_or(1, char::len_utf8);
                    let end = rest[first..]
                        .bytes()
                        .position(|b| SPECIAL.contains(&b))
                        .map_or(rest.len(), |p| p + first);
                    self.push_text(&rest[..end]);
                    self.pos += end;
                }
            }
        }
    }

    fn push_text(&mut self, text: &str) -> usize {
        self.push_styled(text.to_owned(), Style::PLAIN)
    }

    fn push_styled(&mut self, text: String, style: Style) -> usize {
        self.nodes.push(Node::Text { text, style });
        self.nodes.len() - 1
    }

    /// FR-MD-03: `\` before ASCII punctuation is the character; otherwise the backslash stays.
    fn backslash(&mut self) {
        match self.src[self.pos + 1..].chars().next() {
            Some(c) if c.is_ascii_punctuation() => {
                self.push_text(&c.to_string());
                self.pos += 2;
            }
            _ => {
                self.push_text("\\");
                self.pos += 1;
            }
        }
    }

    /// Code span (CommonMark 6.1, FR-MD-07): content is literal; one space on both sides is
    /// removed if the content is not only spaces.
    fn code_span(&mut self) {
        let rest = &self.src[self.pos..];
        let n = run_length(rest.as_bytes(), b'`');
        let mut search = n;
        while search < rest.len() {
            let Some(start) = rest[search..].find('`').map(|p| p + search) else {
                break;
            };
            let len = run_length(&rest.as_bytes()[start..], b'`');
            if len == n {
                let mut content = &rest[n..start];
                if content.len() >= 2
                    && content.starts_with(' ')
                    && content.ends_with(' ')
                    && !content.bytes().all(|b| b == b' ')
                {
                    content = &content[1..content.len() - 1];
                }
                self.push_styled(content.to_owned(), Style::CODE);
                self.pos += start + n;
                return;
            }
            search = start + len;
        }
        self.push_text(&rest[..n]);
        self.pos += n;
    }

    /// A run of `*`, `_`, `~` or `+` (CommonMark 6.2). `~` and `+` are delimiters only as a run
    /// of exactly two (FR-MD-02).
    fn delimiter_run(&mut self) {
        let rest = &self.src[self.pos..];
        let ch = rest.as_bytes()[0];
        let len = run_length(rest.as_bytes(), ch);
        let before = self.src[..self.pos].chars().next_back();
        let after = rest[len..].chars().next();
        let node = self.push_text(&rest[..len]);
        self.pos += len;
        if matches!(ch, b'~' | b'+') && len != 2 {
            return;
        }
        let left = !is_space(after) && (!is_punct(after) || is_space(before) || is_punct(before));
        let right = !is_space(before) && (!is_punct(before) || is_space(after) || is_punct(after));
        let (can_open, can_close) = if ch == b'_' {
            (
                left && (!right || is_punct(before)),
                right && (!left || is_punct(after)),
            )
        } else {
            (left, right)
        };
        if can_open || can_close {
            self.delims.push(Delim {
                node,
                ch,
                len,
                orig: len,
                can_open,
                can_close,
            });
        }
    }

    fn open_bracket(&mut self, image: bool, len: usize) {
        let node = self.push_text(&self.src[self.pos..self.pos + len]);
        self.pos += len;
        self.brackets.push(Bracket {
            node,
            image,
            active: true,
            delim_bottom: self.delims.len(),
        });
    }

    /// `]`: an inline link or image if `(destination "title")` follows (CommonMark 6.3, 6.4).
    /// Reference links have no definitions in a single line and stay text.
    fn close_bracket(&mut self) {
        self.pos += 1;
        let Some(bracket) = self.brackets.pop() else {
            self.push_text("]");
            return;
        };
        let link = if bracket.active {
            inline_link(self.src, self.pos)
        } else {
            None
        };
        let Some((destination, end)) = link else {
            self.push_text("]");
            return;
        };
        self.pos = end;
        self.process_emphasis(bracket.delim_bottom);
        if bracket.image {
            // FR-MD-05: the alt text is not shown
            for node in &mut self.nodes[bracket.node..] {
                *node = Node::Hidden;
            }
            self.nodes.push(Node::Image(destination));
        } else {
            // links render as their text (FR-MD-01); no links in links
            self.nodes[bracket.node] = Node::Hidden;
            for earlier in self.brackets.iter_mut().filter(|b| !b.image) {
                earlier.active = false;
            }
        }
    }

    /// `<`: autolink (text = URL), raw HTML (shown as text) or a plain `<`.
    fn angle(&mut self) {
        let rest = &self.src[self.pos..];
        if let Some(len) = autolink(rest) {
            self.push_text(&rest[1..len - 1]);
            self.pos += len;
        } else if let Some(len) = raw_html(rest) {
            self.push_text(&rest[..len]);
            self.pos += len;
        } else {
            self.push_text("<");
            self.pos += 1;
        }
    }

    fn entity(&mut self) {
        let rest = &self.src[self.pos..];
        if let Some((text, len)) = entity(rest) {
            self.push_text(&text);
            self.pos += len;
        } else {
            self.push_text("&");
            self.pos += 1;
        }
    }

    /// "Process emphasis" of CommonMark for the delimiters from index `bottom` on; afterwards
    /// they are removed from the stack.
    fn process_emphasis(&mut self, bottom: usize) {
        // lowest node index an opener may have, per delimiter kind (finer keys only search more)
        let mut openers_bottom = [[[0usize; 3]; 2]; 4];
        let mut current = bottom;
        while current < self.delims.len() {
            if !self.delims[current].can_close {
                current += 1;
                continue;
            }
            let closer = &self.delims[current];
            let key = (
                kind_index(closer.ch),
                usize::from(closer.can_open),
                closer.orig % 3,
            );
            let floor = openers_bottom[key.0][key.1][key.2];
            let opener = (bottom..current).rev().find(|&j| {
                let o = &self.delims[j];
                o.node >= floor && o.ch == closer.ch && o.can_open && !odd_match(o, closer)
            });
            let Some(opener) = opener else {
                openers_bottom[key.0][key.1][key.2] = closer.node;
                if closer.can_open {
                    current += 1;
                } else {
                    self.delims.remove(current);
                }
                continue;
            };
            let (style, used) = match closer.ch {
                b'~' => (Style::STRIKE, 2),
                b'+' => (Style::UNDERLINE, 2),
                _ if self.delims[opener].len >= 2 && closer.len >= 2 => (Style::BOLD, 2),
                _ => (Style::ITALIC, 1),
            };
            let (open_node, close_node) = (self.delims[opener].node, closer.node);
            for node in &mut self.nodes[open_node + 1..close_node] {
                if let Node::Text { style: s, .. } = node {
                    *s |= style;
                }
            }
            if let Node::Text { text, .. } = &mut self.nodes[open_node] {
                text.truncate(text.len() - used);
            }
            if let Node::Text { text, .. } = &mut self.nodes[close_node] {
                text.drain(..used);
            }
            self.delims[opener].len -= used;
            self.delims[current].len -= used;
            self.delims.drain(opener + 1..current);
            current = opener + 1;
            if self.delims[opener].len == 0 {
                self.delims.remove(opener);
                current = opener;
            }
            if self.delims[current].len == 0 {
                self.delims.remove(current);
            }
        }
        self.delims.truncate(bottom);
    }
}

/// Rule of 3 (CommonMark 6.2, rules 9 and 10) for `*` and `_`.
fn odd_match(opener: &Delim, closer: &Delim) -> bool {
    matches!(closer.ch, b'*' | b'_')
        && (opener.can_close || closer.can_open)
        && (opener.orig + closer.orig).is_multiple_of(3)
        && !(opener.orig.is_multiple_of(3) && closer.orig.is_multiple_of(3))
}

fn kind_index(ch: u8) -> usize {
    match ch {
        b'*' => 0,
        b'_' => 1,
        b'~' => 2,
        _ => 3,
    }
}

fn run_length(bytes: &[u8], ch: u8) -> usize {
    bytes.iter().take_while(|&&b| b == ch).count()
}

/// Unicode whitespace; the start and end of the line count as whitespace (CommonMark 2.1).
fn is_space(c: Option<char>) -> bool {
    c.is_none_or(char::is_whitespace)
}

/// Unicode punctuation (CommonMark 2.1: categories P and S). Outside ASCII approximated as
/// "not alphanumeric, not whitespace, not a control character".
fn is_punct(c: Option<char>) -> bool {
    c.is_some_and(|c| {
        c.is_ascii_punctuation()
            || (!c.is_ascii() && !c.is_alphanumeric() && !c.is_whitespace() && !c.is_control())
    })
}

/// Parses `(destination "title")` at `pos`; returns the unescaped destination and the end.
fn inline_link(src: &str, pos: usize) -> Option<(String, usize)> {
    let bytes = src.as_bytes();
    if bytes.get(pos) != Some(&b'(') {
        return None;
    }
    let mut i = skip_spaces(bytes, pos + 1);
    let destination = if bytes.get(i) == Some(&b'<') {
        let start = i + 1;
        let mut j = start;
        loop {
            match bytes.get(j)? {
                b'>' => break,
                b'<' | b'\n' => return None,
                b'\\' if bytes.get(j + 1).is_some_and(u8::is_ascii_punctuation) => j += 2,
                _ => j += 1,
            }
        }
        i = j + 1;
        &src[start..j]
    } else {
        let start = i;
        let mut depth = 0usize;
        while let Some(&b) = bytes.get(i) {
            match b {
                b'\\' if bytes.get(i + 1).is_some_and(u8::is_ascii_punctuation) => i += 2,
                b'(' => {
                    depth += 1;
                    i += 1;
                }
                b')' if depth == 0 => break,
                b')' => {
                    depth -= 1;
                    i += 1;
                }
                b if b == b' ' || b.is_ascii_control() => break,
                _ => i += 1,
            }
        }
        if depth != 0 {
            return None;
        }
        &src[start..i]
    };
    let after_destination = i;
    i = skip_spaces(bytes, i);
    if let Some(close) = match bytes.get(i) {
        Some(b'"') => Some(b'"'),
        Some(b'\'') => Some(b'\''),
        Some(b'(') => Some(b')'),
        _ => None,
    } {
        // a title must be separated from the destination by whitespace
        if i == after_destination && !destination.is_empty() {
            return None;
        }
        let open = bytes[i];
        let mut j = i + 1;
        loop {
            match *bytes.get(j)? {
                b'\\' if bytes.get(j + 1).is_some_and(u8::is_ascii_punctuation) => j += 2,
                b if b == close => break,
                b'(' if open == b'(' => return None,
                _ => j += 1,
            }
        }
        i = skip_spaces(bytes, j + 1);
    }
    (bytes.get(i) == Some(&b')')).then(|| (unescape(destination), i + 1))
}

fn skip_spaces(bytes: &[u8], mut i: usize) -> usize {
    while matches!(bytes.get(i), Some(b' ' | b'\t' | b'\n')) {
        i += 1;
    }
    i
}

/// Resolves backslash escapes and entities (link destinations, CommonMark 6.3).
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let mut chars = rest.chars();
        match chars.next() {
            Some('\\') if chars.next().is_some_and(|c| c.is_ascii_punctuation()) => {
                out.push_str(&rest[1..2]);
                i += 2;
            }
            Some('&') if entity(rest).is_some() => {
                let (text, len) = entity(rest).unwrap_or_default();
                out.push_str(&text);
                i += len;
            }
            Some(c) => {
                out.push(c);
                i += c.len_utf8();
            }
            None => break,
        }
    }
    out
}

/// An entity or numeric character reference at the start of `text`: characters and length.
fn entity(text: &str) -> Option<(String, usize)> {
    let end = text.find(';')?;
    let body = &text[1..end];
    let len = end + 1;
    if let Some(number) = body.strip_prefix('#') {
        let (digits, radix, max) = match number.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16, MAX_HEX_DIGITS),
            None => (number, 10, MAX_DECIMAL_DIGITS),
        };
        if digits.is_empty() || digits.len() > max || !digits.chars().all(|c| c.is_digit(radix)) {
            return None;
        }
        let code = u32::from_str_radix(digits, radix).ok()?;
        let c = char::from_u32(code)
            .filter(|&c| c != '\0')
            .unwrap_or('\u{FFFD}');
        return Some((c.to_string(), len));
    }
    if body.is_empty() || !body.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let index = ENTITIES
        .binary_search_by(|(name, _)| (*name).cmp(body))
        .ok()?;
    Some((ENTITIES[index].1.to_owned(), len))
}

/// Length of an autolink `<scheme:…>` or `<user@host>` at the start of `text` (CommonMark 6.5).
fn autolink(text: &str) -> Option<usize> {
    let end = text.find('>')?;
    let inner = &text[1..end];
    if let Some((scheme, rest)) = inner.split_once(':') {
        let scheme_ok = (2..=MAX_SCHEME_LEN).contains(&scheme.len())
            && scheme.as_bytes()[0].is_ascii_alphabetic()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'));
        let rest_ok = !rest
            .bytes()
            .any(|b| b == b' ' || b == b'<' || b.is_ascii_control());
        if scheme_ok && rest_ok {
            return Some(end + 1);
        }
    }
    let (local, domain) = inner.split_once('@')?;
    let local_ok = !local.is_empty()
        && local
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&b));
    let domain_ok = domain.split('.').all(|label| {
        let bytes = label.as_bytes();
        (1..=63).contains(&bytes.len())
            && bytes[0].is_ascii_alphanumeric()
            && bytes[bytes.len() - 1].is_ascii_alphanumeric()
            && bytes
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
    });
    (local_ok && domain_ok).then_some(end + 1)
}

/// Length of raw HTML at the start of `text` (CommonMark 6.6); shown as text (FR-MD-01).
fn raw_html(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    if let Some(rest) = text.strip_prefix("<!--") {
        if rest.starts_with('>') {
            return Some(5);
        }
        if rest.starts_with("->") {
            return Some(6);
        }
        return rest.find("-->").map(|p| 4 + p + 3);
    }
    if let Some(rest) = text.strip_prefix("<?") {
        return rest.find("?>").map(|p| 2 + p + 2);
    }
    if let Some(rest) = text.strip_prefix("<![CDATA[") {
        return rest.find("]]>").map(|p| 9 + p + 3);
    }
    if text.starts_with("<!") && bytes.get(2).is_some_and(u8::is_ascii_alphabetic) {
        return text.find('>').map(|p| p + 1);
    }
    if let Some(rest) = text.strip_prefix("</") {
        let name = tag_name(rest.as_bytes())?;
        let i = skip_spaces(rest.as_bytes(), name);
        return (rest.as_bytes().get(i) == Some(&b'>')).then_some(2 + i + 1);
    }
    open_tag(bytes)
}

fn tag_name(bytes: &[u8]) -> Option<usize> {
    if !bytes.first()?.is_ascii_alphabetic() {
        return None;
    }
    Some(
        bytes
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || **b == b'-')
            .count(),
    )
}

/// `<name attr="value" …/>`.
fn open_tag(bytes: &[u8]) -> Option<usize> {
    let mut i = 1 + tag_name(&bytes[1..])?;
    loop {
        let after_space = skip_spaces(bytes, i);
        let had_space = after_space > i;
        i = after_space;
        match bytes.get(i)? {
            b'>' => return Some(i + 1),
            b'/' => return (bytes.get(i + 1) == Some(&b'>')).then_some(i + 2),
            b if had_space && (b.is_ascii_alphabetic() || matches!(b, b'_' | b':')) => {
                i += bytes[i..]
                    .iter()
                    .take_while(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-')
                    })
                    .count();
                let before_eq = skip_spaces(bytes, i);
                if bytes.get(before_eq) == Some(&b'=') {
                    i = skip_spaces(bytes, before_eq + 1);
                    i = attribute_value(bytes, i)?;
                }
            }
            _ => return None,
        }
    }
}

fn attribute_value(bytes: &[u8], i: usize) -> Option<usize> {
    if let quote @ (b'"' | b'\'') = bytes.get(i)? {
        let len = bytes[i + 1..].iter().position(|b| b == quote)?;
        return Some(i + 1 + len + 1);
    }
    let len = bytes[i..]
        .iter()
        .take_while(|b| !b" \t\n\"'=<>`".contains(b))
        .count();
    (len > 0).then_some(i + len)
}

/// Joins neighbouring text nodes of the same style and drops empty ones.
fn flatten(nodes: Vec<Node>) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for node in nodes {
        match node {
            Node::Text { text, .. } if text.is_empty() => {}
            Node::Text { text, style } => match sections.last_mut() {
                Some(Section::Text {
                    text: last,
                    style: last_style,
                }) if *last_style == style => last.push_str(&text),
                _ => sections.push(Section::Text { text, style }),
            },
            Node::Image(path) => sections.push(Section::Image { path }),
            Node::Hidden => {}
        }
    }
    sections
}

#[cfg(test)]
#[path = "inline_tests.rs"]
mod tests;
