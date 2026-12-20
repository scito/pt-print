// SPDX-License-Identifier: GPL-3.0-only
//! Where formulas stand in a text (FR-TEX-01): the delimiters `$…$` and the line breaks `\n`
//! outside them.

use crate::markdown::{Section, Style, code_span_length};

/// Length of the formula at the start of `text` including both `$`; `None` if the `$` there is
/// text. The opening `$` is followed by a non-space, the closing one is the next that follows a
/// non-space and is not followed by a digit; `\$` is a character of the formula.
pub(crate) fn formula_length(text: &str) -> Option<usize> {
    let mut chars = text.strip_prefix('$')?.char_indices().peekable();
    let &(_, first) = chars.peek()?;
    if first.is_whitespace() || first == '$' {
        return None;
    }
    let mut before = first;
    while let Some((at, c)) = chars.next() {
        let next = chars.peek().map(|&(_, next)| next);
        if c == '\\' {
            // an escaped character, also a space, is no delimiter
            chars.next();
            before = c;
            continue;
        }
        if c == '$' && !before.is_whitespace() && !next.is_some_and(|n| n.is_ascii_digit()) {
            return Some(at + 2);
        }
        before = c;
    }
    None
}

/// Splits at `\n` (backslash + n) outside formulas (FR-TXT-01, FR-TEX-01). `markdown`: escapes
/// and code spans as with `-m`, otherwise only `\$` is an escape.
///
/// ```
/// use pt_print_render::math::split_lines;
///
/// assert_eq!(split_lines(r"a\n$\nu \neq 1$", false), ["a", r"$\nu \neq 1$"]);
/// ```
pub fn split_lines(text: &str, markdown: bool) -> Vec<&str> {
    let mut lines = Vec::new();
    let (mut start, mut at) = (0, 0);
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        if rest.starts_with("\\n") {
            lines.push(&text[start..at]);
            at += 2;
            start = at;
            continue;
        }
        at += match c {
            '$' => formula_length(rest).unwrap_or(1),
            '\\' if is_escape(rest, markdown) && !rest.starts_with("\\\\n") => 2,
            // a code span does not reach over a line break
            '`' if markdown => code_span_length(rest)
                .filter(|&length| !rest[..length].contains("\\n"))
                .unwrap_or_else(|| rest.len() - rest.trim_start_matches('`').len()),
            _ => c.len_utf8(),
        };
    }
    lines.push(&text[start..]);
    lines
}

/// Whether `text` starts with an escape: with Markdown `\` before ASCII punctuation (FR-MD-03),
/// otherwise only `\$`.
fn is_escape(text: &str, markdown: bool) -> bool {
    text[1..]
        .bytes()
        .next()
        .is_some_and(|next| next == b'$' || (markdown && next.is_ascii_punctuation()))
}

/// Whether a line without Markdown contains a formula (FR-TEX-01).
pub(crate) fn has_formula(line: &str) -> bool {
    parse_plain(line)
        .iter()
        .any(|section| matches!(section, Section::Formula { .. }))
}

/// The sections of a line without Markdown (FR-TEX-01): text and formulas, `\$` resolved.
pub(crate) fn parse_plain(line: &str) -> Vec<Section> {
    let mut sections = Vec::new();
    let mut text = String::new();
    let mut rest = line.trim_matches([' ', '\t']);
    while let Some(c) = rest.chars().next() {
        if let Some(length) = formula_length(rest) {
            push_text(&mut sections, &mut text);
            sections.push(Section::Formula {
                tex: rest[1..length - 1].to_owned(),
                style: Style::PLAIN,
            });
            rest = &rest[length..];
        } else if rest.starts_with("\\$") {
            text.push('$');
            rest = &rest[2..];
        } else {
            text.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    push_text(&mut sections, &mut text);
    sections
}

fn push_text(sections: &mut Vec<Section>, text: &mut String) {
    if !text.is_empty() {
        sections.push(Section::Text {
            text: std::mem::take(text),
            style: Style::PLAIN,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_tex_01_delimiters() {
        for (text, formula) in [
            ("$x$", Some("$x$")),
            ("$x$.", Some("$x$")),
            (r"$a\$b$ c", Some(r"$a\$b$")),
            ("$a $b$", Some("$a $b$")),
            ("$5$6$", Some("$5$6$")),
            ("$ü$ä", Some("$ü$")),
            ("$", None),
            ("$$", None),
            ("$$x$$", None),
            ("$ x$", None),
            ("$x $", None),
            ("$x$5", None),
            ("$x", None),
            (r"$x\$", None),
            ("x$y$", None),
        ] {
            assert_eq!(
                formula_length(text).map(|length| &text[..length]),
                formula,
                "{text:?}"
            );
        }
    }

    #[test]
    fn fr_tex_01_prices_are_text() {
        for text in ["5 $ and 6 $", "$5 or $6", "from $5 to $10", "a$"] {
            assert_eq!(
                parse_plain(text),
                [Section::Text {
                    text: text.to_owned(),
                    style: Style::PLAIN
                }],
                "{text:?}"
            );
        }
    }

    #[test]
    fn fr_tex_01_line_breaks() {
        for markdown in [false, true] {
            for (text, lines) in [
                (r"a\nb", &["a", "b"][..]),
                (r"$\nu$\n$\neq$", &[r"$\nu$", r"$\neq$"]),
                (r"5 $\n6 $", &["5 $", "6 $"]),
                (r"\$a\nb$", &[r"\$a", "b$"]),
                (r"US$\nCA$", &[r"US$\nCA$"]),
                (r"a\\nb", &[r"a\", "b"]),
                (r"a\n", &["a", ""]),
                ("", &[""]),
            ] {
                assert_eq!(split_lines(text, markdown), lines, "{text:?}");
            }
        }
        // code spans only with Markdown
        let text = r"`$a`\nb$";
        assert_eq!(split_lines(text, true), ["`$a`", "b$"]);
        assert_eq!(split_lines(text, false), [text]);
        assert_eq!(split_lines(r"`a\nb`", true), ["`a", "b`"]);
    }

    #[test]
    fn fr_tex_01_without_formulas_as_before() {
        use proptest::prelude::*;
        proptest!(|(text in "[a-c`*\\\\n $]{0,12}", markdown: bool)| {
            let lines = split_lines(&text, markdown);
            prop_assert_eq!(lines.join("\\n"), text.clone());
            if !text.contains('$') {
                prop_assert_eq!(lines, text.split("\\n").collect::<Vec<_>>());
            }
        });
    }

    #[test]
    fn fr_tex_01_plain_sections() {
        assert_eq!(
            parse_plain(r" *a* \$ $x_1$ b"),
            [
                Section::Text {
                    text: "*a* $ ".into(),
                    style: Style::PLAIN
                },
                Section::Formula {
                    tex: "x_1".into(),
                    style: Style::PLAIN
                },
                Section::Text {
                    text: " b".into(),
                    style: Style::PLAIN
                },
            ]
        );
    }
}
