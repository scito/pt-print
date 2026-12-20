// SPDX-License-Identifier: GPL-3.0-only
//! Table-driven tests of the inline parser (NFR-02): examples of FR-MD-01…07.

use super::*;
use proptest::prelude::*;

/// Compact form of sections: text as `"…"` with style letters before it (b, i, u, s, c),
/// images as `img(path)`, separated by spaces.
fn show(sections: &[Section]) -> String {
    sections
        .iter()
        .map(|section| match section {
            Section::Text { text, style } => {
                let flags: String = [
                    (Style::BOLD, 'b'),
                    (Style::ITALIC, 'i'),
                    (Style::UNDERLINE, 'u'),
                    (Style::STRIKE, 's'),
                    (Style::CODE, 'c'),
                ]
                .iter()
                .filter(|(flag, _)| style.contains(*flag))
                .map(|(_, letter)| *letter)
                .collect();
                format!("{flags}{text:?}")
            }
            Section::Image { path } => format!("img({path})"),
            Section::Formula { tex, style } => format!("tex{:?}({tex})", style.0),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn check(cases: &[(&str, &str)]) {
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|(input, expected)| {
            let actual = show(&parse_line(input));
            (actual != *expected).then(|| format!("{input:?}: {actual} (expected {expected})"))
        })
        .collect();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn fr_md_01_block_syntax_is_text() {
    check(&[
        ("# x", r##""# x""##),
        ("1. Lager", r#""1. Lager""#),
        ("2) b", r#""2) b""#),
        ("> x", r#""> x""#),
        ("- x", r#""- x""#),
        ("+ x", r#""+ x""#),
        ("* x", r#""* x""#),
        ("| a | b |", r#""| a | b |""#),
        ("```", r#""```""#),
        ("```rust", r#""```rust""#),
        ("~~~", r#""~~~""#),
        ("  **x**  ", r#"b"x""#),
        ("\t*x*\t", r#"i"x""#),
        ("3.5 mm", r#""3.5 mm""#),
        ("", ""),
    ]);
}

#[test]
fn fr_md_01_links_html_entities_are_text() {
    check(&[
        ("[a](b)", r#""[a](b)""#),
        ("<https://x.ch> Web", r#""<https://x.ch> Web""#),
        ("<a@b.ch>", r#""<a@b.ch>""#),
        ("x <b>fett</b>", r#""x <b>fett</b>""#),
        ("<!-- x -->", r#""<!-- x -->""#),
        ("A &amp; B", r#""A &amp; B""#),
        ("&#42;x&#42;", r#""&#42;x&#42;""#),
        ("**[a](b)**", r#"b"[a](b)""#),
        ("*<b>*", r#"i"<b>""#),
    ]);
}

#[test]
fn fr_md_02_styles() {
    check(&[
        ("**x**", r#"b"x""#),
        ("__x__", r#"b"x""#),
        ("*x*", r#"i"x""#),
        ("_x_", r#"i"x""#),
        ("++x++", r#"u"x""#),
        ("~~x~~", r#"s"x""#),
        ("`x`", r#"c"x""#),
        ("***x***", r#"bi"x""#),
        ("**_x_**", r#"bi"x""#),
        ("~~**x**~~", r#"bs"x""#),
        ("++**x**++", r#"bu"x""#),
        ("a **b** c", r#""a " b"b" " c""#),
        ("*foo bar*", r#"i"foo bar""#),
        ("+x+", r#""+x+""#),
        ("+++x+++", r#""+++x+++""#),
        ("~x~", r#""~x~""#),
        ("~~~x~~~", r#""~~~x~~~""#),
        ("** x**", r#""** x**""#),
        ("**x **", r#""**x **""#),
        ("++a ~~b++ c~~", r#"u"a ~~b" " c~~""#),
        ("*foo _bar* baz_", r#"i"foo _bar" " baz_""#),
    ]);
}

#[test]
fn fr_md_02_word_boundary() {
    // Q-70: markers open only at the start of a word and close only at its end
    check(&[
        ("snake_case", r#""snake_case""#),
        ("snake_case_name", r#""snake_case_name""#),
        ("C++ und C++", r#""C++ und C++""#),
        ("**offen x", r#""**offen x""#),
        ("5*3*2", r#""5*3*2""#),
        (r"5\*3\*2", r#""5*3*2""#),
        ("foo*bar*", r#""foo*bar*""#),
        ("*foo*bar", r#""*foo*bar""#),
        ("foo**bar**baz", r#""foo**bar**baz""#),
        ("_x_y", r#""_x_y""#),
        ("a * b *", r#""a * b *""#),
        ("*a *b*", r#""*a " i"b""#),
        ("**fett**.", r#"b"fett" ".""#),
        ("(**x**)", r#""(" b"x" ")""#),
        ("*(foo)*", r#"i"(foo)""#),
        ("**[x]**", r#"b"[x]""#),
    ]);
}

#[test]
fn fr_md_02_unicode_punctuation() {
    // Q-84 (a): every character that is neither letter, digit nor space counts as punctuation
    check(&[
        ("«**x**»", r#""«" b"x" "»""#),
        ("„*x*“", r#""„" i"x" "“""#),
        ("a–*b*–c", r#""a–" i"b" "–c""#),
        ("ä*b*", r#""ä*b*""#),
        ("*b*ü", r#""*b*ü""#),
        ("пристаням_стремятся_", r#""пристаням_стремятся_""#),
    ]);
}

#[test]
fn fr_md_02_runs() {
    // Q-83 (b): runs are split when pairing, as CommonMark "process emphasis"
    check(&[
        ("**a*", r#""*" i"a""#),
        ("*a**", r#"i"a" "*""#),
        ("***x** y*", r#"bi"x" i" y""#),
        ("***a* b**", r#"bi"a" b" b""#),
        ("*a **b***", r#"i"a " bi"b""#),
        ("****x****", r#"b"x""#),
        ("_____x_____", r#"bi"x""#),
        ("*x **y** z*", r#"i"x " bi"y" i" z""#),
        ("**a *b* c**", r#"b"a " bi"b" b" c""#),
        ("__a _b_ c__", r#"b"a " bi"b" b" c""#),
        ("*****", r#""*****""#),
        ("x ***", r#""x ***""#),
        ("++++x++++", r#""++++x++++""#),
    ]);
}

#[test]
fn fr_md_02_rule_of_3() {
    // Q-105 (b): `**` between two full stops can open and close; 1 + 2 is a multiple of 3
    check(&[
        ("*foo.**.bar*", r#"i"foo.**.bar""#),
        ("**foo.*.bar**", r#"b"foo.*.bar""#),
        ("*a.***.b*", r#"i"a." "*" i".b""#),
    ]);
}

#[test]
fn fr_md_03_escapes() {
    check(&[
        (r"\*x\*", r#""*x*""#),
        (r"\a", r#""\\a""#),
        (r"\φ", r#""\\φ""#),
        (r"x\", r#""x\\""#),
        (r"\\*x*", r#""\\" i"x""#),
        (r"`\*`", r#"c"\\*""#),
        (r"\`x`", r#""`x`""#),
        (r"\++x++", r#""++x++""#),
        (r"\![a](x.png)", r#""![a](x.png)""#),
        (
            r#"\!\"\#\$\%\&\'\(\)\*\+\,\-\.\/\:\;\<\=\>\?\@\[\\\]\^\_\`\{\|\}\~"#,
            r##""!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~""##,
        ),
    ]);
}

#[test]
fn fr_md_05_images() {
    check(&[
        ("![alt](logo.png)", "img(logo.png)"),
        ("![](logo.png)", "img(logo.png)"),
        ("![a](<mein logo.png>)", "img(mein logo.png)"),
        (r#"![a](x.png "Titel")"#, "img(x.png)"),
        ("![a](x.png 'Titel')", "img(x.png)"),
        ("![a](  x.png  )", "img(x.png)"),
        ("![a](file:///tmp/x.png)", "img(file:///tmp/x.png)"),
        ("![a](logo(1).png)", "img(logo(1).png)"),
        (r"![a](x\).png)", "img(x).png)"),
        ("a ![b](c.png) d", r#""a " img(c.png) " d""#),
        ("![**a**](x.png)", "img(x.png)"),
        ("**![a](x.png) b**", r#"img(x.png) b" b""#),
        ("![a](x", r#""![a](x""#),
        ("![a]", r#""![a]""#),
        ("![a] (x.png)", r#""![a] (x.png)""#),
        ("![a](mein logo.png)", r#""![a](mein logo.png)""#),
        (r#"![a](x.png"Titel")"#, r#"img(x.png"Titel")"#),
        ("![a](x(.png)", r#""![a](x(.png)""#),
        ("![a](<x.png)", r#""![a](<x.png)""#),
        ("!x", r#""!x""#),
    ]);
}

#[test]
fn fr_md_07_code() {
    check(&[
        ("``a`b``", r#"c"a`b""#),
        ("```a```", r#"c"a""#),
        ("` a `", r#"c"a""#),
        ("` a`", r#"c" a""#),
        ("`  `", r#"c"  ""#),
        ("` `` `", r#"c"``""#),
        ("`**x**`", r#"c"**x**""#),
        ("`[a](b)`", r#"c"[a](b)""#),
        ("**a `b` c**", r#"b"a " bc"b" b" c""#),
        ("~~`x`~~", r#"sc"x""#),
        ("*a `*`*", r#"i"a " ic"*""#),
        ("*foo`*`", r#""*foo" c"*""#),
        ("`x", r#""`x""#),
        ("``x`", r#""``x`""#),
        ("`foo``bar``", r#""`foo" c"bar""#),
    ]);
}

#[test]
fn style_bits_combine() {
    let style = Style::BOLD | Style::CODE;
    assert!(style.contains(Style::BOLD) && style.contains(Style::CODE));
    assert!(!style.contains(Style::ITALIC));
    assert!(Style::PLAIN.contains(Style::PLAIN));
}

/// Plain text: characters that can never start Markdown syntax.
fn plain_text() -> impl Strategy<Value = String> {
    "[a-zA-Z0-9äöüé ,.;:?#<>&|()\\[\\]-]{0,40}"
}

proptest! {
    #[test]
    fn nfr_02_parser_never_panics(line in "\\PC{0,60}") {
        let _ = parse_line(&line);
    }

    #[test]
    fn nfr_02_parser_never_panics_on_syntax(line in "[*_~+`\\[\\]()<>!\"'\\\\aä. ]{0,40}") {
        let _ = parse_line(&line);
    }

    #[test]
    fn fr_md_01_plain_text_is_one_section(text in plain_text()) {
        let text = text.trim_matches(' ').to_owned();
        let sections = parse_line(&text);
        if text.is_empty() {
            prop_assert!(sections.is_empty());
        } else {
            prop_assert_eq!(sections, vec![Section::Text { text, style: Style::PLAIN }]);
        }
    }

    #[test]
    fn fr_md_03_escaped_punctuation_is_literal(text in "[ -~]{0,40}") {
        let escaped: String = text
            .chars()
            .flat_map(|c| {
                let escape = c.is_ascii_punctuation().then_some('\\');
                escape.into_iter().chain(std::iter::once(c))
            })
            .collect();
        let joined: String = parse_line(&escaped)
            .iter()
            .map(|s| match s {
                Section::Text { text, style } => {
                    assert_eq!(*style, Style::PLAIN);
                    text.clone()
                }
                other => panic!("{other:?}"),
            })
            .collect();
        prop_assert_eq!(joined, text.trim_matches(' '));
    }

    #[test]
    fn fr_md_02_wrapped_text_gets_style(text in "[a-zA-Z0-9][a-zA-Z0-9 ]{0,20}[a-zA-Z0-9]") {
        for (marker, style) in [
            ("**", Style::BOLD),
            ("__", Style::BOLD),
            ("*", Style::ITALIC),
            ("_", Style::ITALIC),
            ("***", Style::BOLD | Style::ITALIC),
            ("++", Style::UNDERLINE),
            ("~~", Style::STRIKE),
        ] {
            let sections = parse_line(&format!("{marker}{text}{marker}"));
            prop_assert_eq!(sections, vec![Section::Text { text: text.clone(), style }]);
        }
    }
}

/// FR-TEX-01: formulas only with `--latex`; escapes and code spans take precedence, markers
/// inside a formula are part of it, styles around it apply to it.
#[test]
fn fr_tex_01_formulas_in_markdown() {
    let failures: Vec<String> = [
        ("a $x_1$ b", r#""a " tex0(x_1) " b""#.to_owned()),
        ("$a_1 * b_1$ * c", r#"tex0(a_1 * b_1) " * c""#.to_owned()),
        ("`$x$`", r#"c"$x$""#.to_owned()),
        (r"\$x$", r#""$x$""#.to_owned()),
        ("5 $ and 6 $", r#""5 $ and 6 $""#.to_owned()),
        ("$`$ `", r#"tex0(`) " `""#.to_owned()),
        ("++$x$++", format!("tex{}(x)", Style::UNDERLINE.0)),
        ("~~a $x$~~", format!(r#"s"a " tex{}(x)"#, Style::STRIKE.0)),
        ("**a $x$**", format!(r#"b"a " tex{}(x)"#, Style::BOLD.0)),
    ]
    .iter()
    .filter_map(|(input, expected)| {
        let actual = show(&parse_line_with_formulas(input));
        (actual != *expected).then(|| format!("{input:?}: {actual} (expected {expected})"))
    })
    .collect();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    check(&[("a $x_1$ b", r#""a $x_1$ b""#)]);
}
