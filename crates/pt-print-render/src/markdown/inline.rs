// SPDX-License-Identifier: GPL-3.0-only
//! Inline Markdown of one line (FR-MD-01…03, FR-MD-05, FR-MD-07): bold, italic, `++`
//! (underline), `~~` (strikethrough), code, images and escapes; everything else is text.
//!
//! One pass turns the line into a flat list of nodes; runs of marker characters are text nodes
//! with an entry on a delimiter stack. Pairing follows "process emphasis" of CommonMark, with the
//! word-boundary rule of FR-MD-02 instead of the flanking rules. Because the result is a flat
//! list of sections with style bits, a matched pair adds its style to all nodes between opener
//! and closer.

use crate::literal::is_literal;
use std::ops::{BitOr, BitOrAssign};

use crate::math::formula_length;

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

/// A part of a line: text with style or an image (FR-MD-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Section {
    /// Text; code is text with [`Style::CODE`].
    Text {
        /// The text, escapes resolved.
        text: String,
        /// Style bits.
        style: Style,
    },
    /// `![alt](path)`: the destination as written (escapes resolved).
    Image {
        /// Destination; `file://` is removed when rendering (FR-MD-05).
        path: String,
    },
    /// `$…$` with `--latex` (FR-TEX-01).
    Formula {
        /// The formula without the `$`.
        tex: String,
        /// Style bits; only underline and strikethrough show.
        style: Style,
    },
}

/// Parses one line that is not a rule: trims spaces and tabs and parses the inline elements
/// (FR-MD-01).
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
    parse(line, false)
}

/// [`parse_line`] with formulas `$…$` (`-m --latex`, FR-TEX-01).
pub fn parse_line_with_formulas(line: &str) -> Vec<Section> {
    parse(line, true)
}

fn parse(line: &str, formulas: bool) -> Vec<Section> {
    let mut parser = Parser {
        src: line.trim_matches([' ', '\t']),
        pos: 0,
        nodes: Vec::new(),
        delims: Vec::new(),
        formulas,
    };
    parser.run();
    parser.pair_delimiters();
    flatten(parser.nodes)
}

/// Bytes that may start something other than plain text.
const SPECIAL: &[u8] = b"\\`*_~+!$";

#[derive(Debug)]
enum Node {
    Text { text: String, style: Style },
    Image(String),
    Formula { tex: String, style: Style },
}

/// An entry of the delimiter stack: a run of `*`, `_`, `~~` or `++` in the text node `node`.
#[derive(Debug)]
struct Delim {
    node: usize,
    ch: u8,
    /// Characters not used by a pair yet.
    len: usize,
    /// Length of the run as written (rule of 3).
    orig: usize,
    can_open: bool,
    can_close: bool,
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    nodes: Vec<Node>,
    delims: Vec<Delim>,
    /// Whether `$…$` is a formula (`--latex`).
    formulas: bool,
}

impl Parser<'_> {
    fn run(&mut self) {
        while self.pos < self.src.len() {
            let rest = &self.src[self.pos..];
            match rest.as_bytes()[0] {
                b'\\' => self.backslash(),
                b'`' => self.code_span(),
                b'*' | b'_' | b'~' | b'+' => self.delimiter_run(),
                b'!' if rest.starts_with("![") => self.image(),
                b'$' if self.formulas => self.formula(),
                _ => {
                    // at least one character, then up to the next special byte
                    let first = rest.chars().next().map_or(1, char::len_utf8);
                    let end = rest[first..]
                        .bytes()
                        .position(|b| SPECIAL.contains(&b))
                        .map_or(rest.len(), |p| p + first);
                    self.push_text(&rest[..end], Style::PLAIN);
                    self.pos += end;
                }
            }
        }
    }

    fn push_text(&mut self, text: &str, style: Style) -> usize {
        self.nodes.push(Node::Text {
            text: text.to_owned(),
            style,
        });
        self.nodes.len() - 1
    }

    /// FR-MD-03: `\` before ASCII punctuation is the character; otherwise the backslash stays.
    fn backslash(&mut self) {
        match self.src.as_bytes().get(self.pos + 1) {
            Some(&b) if b.is_ascii_punctuation() => {
                self.push_text(&self.src[self.pos + 1..self.pos + 2], Style::PLAIN);
                self.pos += 2;
            }
            _ => {
                self.push_text("\\", Style::PLAIN);
                self.pos += 1;
            }
        }
    }

    /// `$…$` (FR-TEX-01); a `$` without a partner is text.
    fn formula(&mut self) {
        let rest = &self.src[self.pos..];
        if let Some(length) = formula_length(rest) {
            self.nodes.push(Node::Formula {
                tex: rest[1..length - 1].to_owned(),
                style: Style::PLAIN,
            });
            self.pos += length;
        } else {
            self.push_text("$", Style::PLAIN);
            self.pos += 1;
        }
    }

    /// Code span (FR-MD-07): a run of n backticks up to the next run of exactly n; the content
    /// is literal, one space on both sides is removed if the content is not only spaces.
    fn code_span(&mut self) {
        let rest = &self.src[self.pos..];
        let n = run_length(rest.as_bytes(), b'`');
        if let Some(length) = code_span_length(rest) {
            let mut content = &rest[n..length - n];
            if content.len() >= 2
                && content.starts_with(' ')
                && content.ends_with(' ')
                && !content.bytes().all(|b| b == b' ')
            {
                content = &content[1..content.len() - 1];
            }
            self.push_text(content, Style::CODE);
            self.pos += length;
            return;
        }
        self.push_text(&rest[..n], Style::PLAIN);
        self.pos += n;
    }

    /// A run of `*`, `_`, `~` or `+` (FR-MD-02). `~` and `+` are markers only as a run of exactly
    /// two. Word-boundary rule: a run opens at the start of a word (before it the start of the
    /// line, a space or punctuation, after it no space) and closes at the end of a word (before
    /// it no space, after it the end of the line, a space or punctuation).
    fn delimiter_run(&mut self) {
        let rest = &self.src[self.pos..];
        let ch = rest.as_bytes()[0];
        let len = run_length(rest.as_bytes(), ch);
        let before = self.src[..self.pos].chars().next_back();
        let after = rest[len..].chars().next();
        let node = self.push_text(&rest[..len], Style::PLAIN);
        self.pos += len;
        if matches!(ch, b'~' | b'+') && len != 2 {
            return;
        }
        let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && !is_literal(c));
        let can_open = boundary(before) && after.is_some_and(|c| !c.is_whitespace());
        let can_close = before.is_some_and(|c| !c.is_whitespace()) && boundary(after);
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

    /// `![alt](path)` is an image (FR-MD-05); anything incomplete starts as text `!`.
    fn image(&mut self) {
        if let Some((path, len)) = image(&self.src[self.pos..]) {
            self.nodes.push(Node::Image(path));
            self.pos += len;
        } else {
            self.push_text("!", Style::PLAIN);
            self.pos += 1;
        }
    }

    /// Pairs closers with the nearest opener of the same character ("process emphasis" of
    /// CommonMark, FR-MD-02). Runs left between a pair and characters left over stay text.
    fn pair_delimiters(&mut self) {
        let mut current = 0;
        while current < self.delims.len() {
            let closer = &self.delims[current];
            let opener = (0..current).rev().find(|&j| {
                let o = &self.delims[j];
                closer.can_close && o.ch == closer.ch && o.can_open && !rule_of_3(o, closer)
            });
            let Some(opener) = opener else {
                current += 1;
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
                if let Node::Text { style: s, .. } | Node::Formula { style: s, .. } = node {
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
    }
}

/// Rule of 3 (CommonMark 6.2, rules 9 and 10; FR-MD-02): if one of the runs can both open and
/// close, the sum of their lengths must not be a multiple of 3, unless both are.
fn rule_of_3(opener: &Delim, closer: &Delim) -> bool {
    (opener.can_close || closer.can_open)
        && (opener.orig + closer.orig).is_multiple_of(3)
        && !(opener.orig.is_multiple_of(3) && closer.orig.is_multiple_of(3))
}

/// Length of the code span at the start of `text` including its backticks (FR-MD-07); `None` if
/// the run of backticks has no partner.
pub(crate) fn code_span_length(text: &str) -> Option<usize> {
    let n = run_length(text.as_bytes(), b'`');
    let mut search = n;
    while let Some(start) = text[search..].find('`').map(|p| p + search) {
        let len = run_length(&text.as_bytes()[start..], b'`');
        if len == n {
            return Some(start + n);
        }
        search = start + len;
    }
    None
}

fn run_length(bytes: &[u8], ch: u8) -> usize {
    bytes.iter().take_while(|&&b| b == ch).count()
}

/// Whether `bytes[i]` starts a backslash escape (`\` before ASCII punctuation).
fn escape_at(bytes: &[u8], i: usize) -> bool {
    bytes[i] == b'\\' && bytes.get(i + 1).is_some_and(u8::is_ascii_punctuation)
}

/// `![alt](destination "title")` at the start of `text` (FR-MD-05): the destination with escapes
/// resolved and the length. The alt text ends at the first `]`; the destination is `<…>` or
/// has no spaces (parentheses balanced); the title is `"…"` or `'…'`.
fn image(text: &str) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let mut i = 2;
    while *bytes.get(i)? != b']' {
        i += if escape_at(bytes, i) { 2 } else { 1 };
    }
    i += 1;
    if bytes.get(i) != Some(&b'(') {
        return None;
    }
    i = skip_spaces(bytes, i + 1);
    let destination = if bytes.get(i) == Some(&b'<') {
        let start = i + 1;
        i = start;
        loop {
            match bytes.get(i)? {
                b'>' => break,
                b'<' => return None,
                _ => i += if escape_at(bytes, i) { 2 } else { 1 },
            }
        }
        i += 1;
        &text[start..i - 1]
    } else {
        let start = i;
        let mut depth = 0usize;
        while let Some(&b) = bytes.get(i) {
            match b {
                b'(' => depth += 1,
                b')' if depth == 0 => break,
                b')' => depth -= 1,
                b' ' => break,
                _ if b.is_ascii_control() => break,
                _ => {}
            }
            i += if escape_at(bytes, i) { 2 } else { 1 };
        }
        if depth != 0 {
            return None;
        }
        &text[start..i]
    };
    let after_destination = i;
    i = skip_spaces(bytes, i);
    if let Some(&quote @ (b'"' | b'\'')) = bytes.get(i) {
        // a title must be separated from the destination by a space
        if i == after_destination && !destination.is_empty() {
            return None;
        }
        i += 1;
        while *bytes.get(i)? != quote {
            i += if escape_at(bytes, i) { 2 } else { 1 };
        }
        i = skip_spaces(bytes, i + 1);
    }
    (bytes.get(i) == Some(&b')')).then(|| (unescape(destination), i + 1))
}

/// The length of the image at the start of `text`, if there is one (FR-MD-05).
pub(crate) fn image_length(text: &str) -> Option<usize> {
    text.starts_with("![")
        .then(|| image(text))
        .flatten()
        .map(|(_, length)| length)
}

fn skip_spaces(bytes: &[u8], mut i: usize) -> usize {
    while matches!(bytes.get(i), Some(b' ' | b'\t')) {
        i += 1;
    }
    i
}

/// Resolves backslash escapes (image destinations, FR-MD-03).
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            Some(&next) if c == '\\' && next.is_ascii_punctuation() => {
                out.push(next);
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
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
            Node::Formula { tex, style } => sections.push(Section::Formula { tex, style }),
        }
    }
    sections
}

#[cfg(test)]
#[path = "inline_tests.rs"]
mod tests;
