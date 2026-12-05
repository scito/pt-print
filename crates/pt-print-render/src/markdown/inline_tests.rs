// SPDX-License-Identifier: GPL-3.0-only
//! Table-driven tests of the inline parser (NFR-02): examples of FR-MD-01…07 and single-line
//! examples of the CommonMark 0.31 specification (numbers in the comments).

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
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn check(cases: &[(&str, &str)], parse: fn(&str) -> Vec<Section>) {
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|(input, expected)| {
            let actual = show(&parse(input));
            (actual != *expected).then(|| format!("{input:?}: {actual} (expected {expected})"))
        })
        .collect();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn fr_md_01_block_syntax_stays_text() {
    check(
        &[
            ("# x", r##""# x""##),
            ("1. Lager", r#""1. Lager""#),
            ("2) b", r#""2) b""#),
            ("> x", r#""> x""#),
            ("- x", r#""- x""#),
            ("+ x", r#""+ x""#),
            ("* x", r#""* x""#),
            ("| a | b |", r#""| a | b |""#),
            ("<div>", r#""<div>""#),
            ("<https://x.ch> Web", r#""https://x.ch Web""#),
            ("```a```", r#""```a```""#),
            ("~~~", r#""~~~""#),
            ("snake_case", r#""snake_case""#),
            ("**offen x", r#""**offen x""#),
            ("C++ und C++", r#""C++ und C++""#),
            ("  **x**  ", r#"b"x""#),
            ("3.5 mm", r#""3.5 mm""#),
        ],
        parse_line,
    );
}

#[test]
fn fr_md_01_neutralize() {
    for (input, expected) in [
        ("# x", "\\# x"),
        (">x", "\\>x"),
        ("<b>", "\\<b>"),
        ("<https://x.ch> y", "<https://x.ch> y"),
        ("<a@b.ch>", "<a@b.ch>"),
        ("|x", "\\|x"),
        ("- x", "\\- x"),
        ("-x", "-x"),
        ("+ x", "\\+ x"),
        ("* x", "\\* x"),
        ("*x*", "*x*"),
        ("```", "\\```"),
        ("~~~x", "\\~~~x"),
        ("~~x~~", "~~x~~"),
        ("1. a", "1\\. a"),
        ("12)", "12\\)"),
        ("1.5", "1.5"),
        ("1234567890. a", "1234567890. a"),
        ("x", "x"),
        ("", ""),
    ] {
        assert_eq!(neutralize(input), expected, "{input:?}");
    }
}

#[test]
fn fr_md_01_links_html_entities() {
    check(
        &[
            ("[a](b)", r#""a""#),
            (
                "x <https://example.com/a?b=1> y",
                r#""x https://example.com/a?b=1 y""#,
            ),
            ("<b>fett</b>", r#""<b>fett</b>""#),
            ("x <b>fett</b>", r#""x <b>fett</b>""#),
            ("A &amp; B", r#""A & B""#),
            ("**[a](b)**", r#"b"a""#),
            ("[**a**](b)", r#"b"a""#),
        ],
        parse_line,
    );
}

#[test]
fn fr_md_02_styles() {
    check(
        &[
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
            ("5*3*2", r#""5" i"3" "2""#),
            (r"5\*3\*2", r#""5*3*2""#),
            ("+x+", r#""+x+""#),
            ("+++x+++", r#""+++x+++""#),
            ("~x~", r#""~x~""#),
            ("** x**", r#""** x**""#),
            ("++a ~~b++ c~~", r#"u"a ~~b" " c~~""#),
        ],
        parse_line,
    );
}

#[test]
fn fr_md_03_escapes() {
    check(
        &[
            (r"\*x\*", r#""*x*""#),
            (r"\a", r#""\\a""#),
            (r"x\", r#""x\\""#),
            (r"\\*x*", r#""\\" i"x""#),
            (r"`\*`", r#"c"\\*""#),
            (r"\`x`", r#""`x`""#),
            (r"\++x++", r#""++x++""#),
        ],
        parse_line,
    );
}

#[test]
fn fr_md_05_images() {
    check(
        &[
            ("![alt](logo.png)", "img(logo.png)"),
            ("![a](<mein logo.png>)", "img(mein logo.png)"),
            (r#"![a](x.png "Titel")"#, "img(x.png)"),
            ("![a](file:///tmp/x.png)", "img(file:///tmp/x.png)"),
            ("a ![b](c.png) d", r#""a " img(c.png) " d""#),
            ("![a](x", r#""![a](x""#),
            ("![a](mein logo.png)", r#""![a](mein logo.png)""#),
            ("**![a](x.png) b**", r#"img(x.png) b" b""#),
            ("![**a**](x.png)", "img(x.png)"),
        ],
        parse_line,
    );
}

#[test]
fn fr_md_07_code() {
    check(
        &[
            ("``a`b``", r#"c"a`b""#),
            ("` a `", r#"c"a""#),
            ("`  `", r#"c"  ""#),
            ("`**x**`", r#"c"**x**""#),
            ("**a `b` c**", r#"b"a " bc"b" b" c""#),
            ("~~`x`~~", r#"sc"x""#),
            ("`x", r#""`x""#),
            ("``x`", r#""``x`""#),
        ],
        parse_line,
    );
}

#[test]
fn commonmark_backslash_escapes() {
    check(
        &[
            // 12
            (
                r#"\!\"\#\$\%\&\'\(\)\*\+\,\-\.\/\:\;\<\=\>\?\@\[\\\]\^\_\`\{\|\}\~"#,
                r##""!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~""##,
            ),
            // 13
            (
                "\\\t\\A\\a\\ \\3\\φ\\«",
                "\"\\\\\\t\\\\A\\\\a\\\\ \\\\3\\\\φ\\\\«\"",
            ),
            // 14
            (r"\*not emphasized*", r#""*not emphasized*""#),
            // 15
            (r"\\*emphasis*", r#""\\" i"emphasis""#),
            // 18
            (r"`` \[\` ``", r#"c"\\[\\`""#),
            // 21
            (
                r"<https://example.com?find=\*>",
                r#""https://example.com?find=\\*""#,
            ),
            // 22
            (r#"<a href="/bar\/)">"#, r#""<a href=\"/bar\\/)\">""#),
            // 23
            (r#"[foo](/bar\* "ti\*tle")"#, r#""foo""#),
        ],
        parse_inline,
    );
}

#[test]
fn commonmark_entities() {
    check(
        &[
            // 25
            (
                "&nbsp; &amp; &copy; &AElig; &Dcaron;",
                "\"\\u{a0} & © Æ Ď\"",
            ),
            ("&frac34; &HilbertSpace; &DifferentialD;", "\"¾ ℋ ⅆ\""),
            ("&ClockwiseContourIntegral; &ngE;", "\"∲ ≧\\u{338}\""),
            // 26
            ("&#35; &#1234; &#992; &#0;", "\"# Ӓ Ϡ \u{fffd}\""),
            // 27
            ("&#X22; &#XD06; &#xcab;", "\"\\\" ആ ಫ\""),
            // 28
            (
                "&nbsp &x; &#; &#x; &#87654321; &#abcdef0; &ThisIsNotDefined; &hi?;",
                r#""&nbsp &x; &#; &#x; &#87654321; &#abcdef0; &ThisIsNotDefined; &hi?;""#,
            ),
            // 29
            ("&copy", r#""&copy""#),
            // 30
            ("&MadeUpEntity;", r#""&MadeUpEntity;""#),
            // 33
            (r#"[foo](/f&ouml;&ouml; "f&ouml;&ouml;")"#, r#""foo""#),
            // 35
            ("`f&ouml;&ouml;`", r#"c"f&ouml;&ouml;""#),
            // 37
            ("&#42;foo&#42;", r#""*foo*""#),
            ("&#42;foo*", r#""*foo*""#),
        ],
        parse_inline,
    );
}

#[test]
fn commonmark_code_spans() {
    check(
        &[
            ("`foo`", r#"c"foo""#),                                     // 328
            ("`` foo ` bar ``", r#"c"foo ` bar""#),                     // 329
            ("` `` `", r#"c"``""#),                                     // 330
            ("`  ``  `", r#"c" `` ""#),                                 // 331
            ("` a`", r#"c" a""#),                                       // 332
            ("` `", r#"c" ""#),                                         // 334
            ("`foo\\`bar`", r#"c"foo\\" "bar`""#),                      // 338
            ("``foo`bar``", r#"c"foo`bar""#),                           // 339
            ("` foo `` bar `", r#"c"foo `` bar""#),                     // 340
            ("*foo`*`", r#""*foo" c"*""#),                              // 341
            ("[not a `link](/foo`)", r#""[not a " c"link](/foo" ")""#), // 342
            ("`<a href=\"`\">`", r#"c"<a href=\"" "\">`""#),            // 343
            ("<a href=\"`\">`", r#""<a href=\"`\">`""#),                // 344
            (
                "`<https://foo.bar.`baz>`",
                r#"c"<https://foo.bar." "baz>`""#,
            ), // 345
            ("<https://foo.bar.`baz>`", r#""https://foo.bar.`baz`""#),  // 346
            ("```foo``", r#""```foo``""#),                              // 347
            ("`foo", r#""`foo""#),                                      // 348
            ("`foo``bar``", r#""`foo" c"bar""#),                        // 349
        ],
        parse_inline,
    );
}

#[test]
fn commonmark_emphasis() {
    check(
        &[
            ("*foo bar*", r#"i"foo bar""#),                        // 350
            ("a * foo bar*", r#""a * foo bar*""#),                 // 351
            ("a*\"foo\"*", r#""a*\"foo\"*""#),                     // 352
            ("* a *", r#""* a *""#),                               // 353
            ("foo*bar*", r#""foo" i"bar""#),                       // 355
            ("5*6*78", r#""5" i"6" "78""#),                        // 356
            ("_foo bar_", r#"i"foo bar""#),                        // 357
            ("_ foo bar_", r#""_ foo bar_""#),                     // 358
            ("a_\"foo\"_", r#""a_\"foo\"_""#),                     // 359
            ("foo_bar_", r#""foo_bar_""#),                         // 360
            ("5_6_78", r#""5_6_78""#),                             // 361
            ("пристаням_стремятся_", r#""пристаням_стремятся_""#), // 362
            ("aa_\"bb\"_cc", r#""aa_\"bb\"_cc""#),                 // 363
            ("foo-_(bar)_", r#""foo-" i"(bar)""#),                 // 364
            ("_foo*", r#""_foo*""#),                               // 365
            ("*foo bar *", r#""*foo bar *""#),                     // 366
            ("*(*foo)", r#""*(*foo)""#),                           // 368
            ("*(*foo*)*", r#"i"(foo)""#),                          // 369
            ("*foo*bar", r#"i"foo" "bar""#),                       // 370
            ("_foo bar _", r#""_foo bar _""#),                     // 371
            ("_(_foo)", r#""_(_foo)""#),                           // 372
            ("_(_foo_)_", r#"i"(foo)""#),                          // 373
            ("_foo_bar", r#""_foo_bar""#),                         // 374
            ("_foo_bar_baz_", r#"i"foo_bar_baz""#),                // 376
            ("_(bar)_.", r#"i"(bar)" ".""#),                       // 377
        ],
        parse_inline,
    );
}

#[test]
fn commonmark_strong_emphasis() {
    check(
        &[
            ("**foo bar**", r#"b"foo bar""#),                            // 378
            ("** foo bar**", r#""** foo bar**""#),                       // 379
            ("a**\"foo\"**", r#""a**\"foo\"**""#),                       // 380
            ("foo**bar**", r#""foo" b"bar""#),                           // 381
            ("__foo bar__", r#"b"foo bar""#),                            // 382
            ("__ foo bar__", r#""__ foo bar__""#),                       // 383
            ("foo__bar__", r#""foo__bar__""#),                           // 386
            ("5__6__78", r#""5__6__78""#),                               // 387
            ("**foo bar **", r#""**foo bar **""#),                       // 391
            ("**(**foo)", r#""**(**foo)""#),                             // 392
            ("*(**foo**)*", r#"i"(" bi"foo" i")""#),                     // 393
            ("**foo \"*bar*\" foo**", r#"b"foo \"" bi"bar" b"\" foo""#), // 395
            ("**foo**bar", r#"b"foo" "bar""#),                           // 396
            ("__foo bar __", r#""__foo bar __""#),                       // 397
            ("__(__foo)", r#""__(__foo)""#),                             // 398
            ("__foo__bar", r#""__foo__bar""#),                           // 400
            ("__foo__bar__baz__", r#"b"foo__bar__baz""#),                // 402
            ("__(bar)__.", r#"b"(bar)" ".""#),                           // 403
            ("*foo [bar](/url)*", r#"i"foo bar""#),                      // 404
            ("_foo __bar__ baz_", r#"i"foo " bi"bar" i" baz""#),         // 406
            ("_foo _bar_ baz_", r#"i"foo bar baz""#),                    // 407
            ("__foo_ bar_", r#"i"foo bar""#),                            // 408 (nested italic)
            ("*foo *bar**", r#"i"foo bar""#),                            // 409
            ("*foo **bar** baz*", r#"i"foo " bi"bar" i" baz""#),         // 410
            ("*foo**bar**baz*", r#"i"foo" bi"bar" i"baz""#),             // 411
            ("*foo**bar*", r#"i"foo**bar""#),                            // 412
            ("***foo** bar*", r#"bi"foo" i" bar""#),                     // 413
            ("*foo **bar***", r#"i"foo " bi"bar""#),                     // 414
            ("foo***bar***baz", r#""foo" bi"bar" "baz""#),               // 416
            ("foo******bar*********baz", r#""foo" b"bar" "***baz""#),    // 417
            ("*foo [*bar*](/url)*", r#"i"foo bar""#),                    // 419
            (
                "** is not an empty emphasis",
                r#""** is not an empty emphasis""#,
            ), // 420
            (
                "**** is not an empty strong emphasis",
                r#""**** is not an empty strong emphasis""#,
            ), // 421
            ("**foo [bar](/url)**", r#"b"foo bar""#),                    // 422
            ("__foo _bar_ baz__", r#"b"foo " bi"bar" b" baz""#),         // 424
            ("__foo __bar__ baz__", r#"b"foo bar baz""#),                // 425
            ("____foo__ bar__", r#"b"foo bar""#),                        // 426
            ("**foo **bar****", r#"b"foo bar""#),                        // 427
            ("**foo *bar* baz**", r#"b"foo " bi"bar" b" baz""#),         // 428
            ("**foo*bar*baz**", r#"b"foo" bi"bar" b"baz""#),             // 429
            ("***foo* bar**", r#"bi"foo" b" bar""#),                     // 430
            ("**foo *bar***", r#"b"foo " bi"bar""#),                     // 431
            (
                "__ is not an empty emphasis",
                r#""__ is not an empty emphasis""#,
            ), // 434
            ("foo ***", r#""foo ***""#),                                 // 436
            (r"foo *\**", r#""foo " i"*""#),                             // 437
            ("foo *_*", r#""foo " i"_""#),                               // 438
            ("foo *****", r#""foo *****""#),                             // 439
            (r"foo **\***", r#""foo " b"*""#),                           // 440
            ("foo **_**", r#""foo " b"_""#),                             // 441
            ("**foo*", r#""*" i"foo""#),                                 // 442
            ("*foo**", r#"i"foo" "*""#),                                 // 443
            ("***foo**", r#""*" b"foo""#),                               // 444
            ("****foo*", r#""***" i"foo""#),                             // 445
            ("**foo***", r#"b"foo" "*""#),                               // 446
            ("*foo****", r#"i"foo" "***""#),                             // 447
            ("foo ___", r#""foo ___""#),                                 // 448
            ("**foo**", r#"b"foo""#),                                    // 459
            ("*_foo_*", r#"i"foo""#),                                    // 460 (nested italic)
            ("__foo__", r#"b"foo""#),                                    // 461
            ("****foo****", r#"b"foo""#),                                // 463
            ("******foo******", r#"b"foo""#),                            // 465
            ("***foo***", r#"bi"foo""#),                                 // 466
            ("_____foo_____", r#"bi"foo""#),                             // 467
            ("*foo _bar* baz_", r#"i"foo _bar" " baz_""#),               // 468
            (
                "*foo __bar *baz bim__ bam*",
                r#"i"foo " bi"bar *baz bim" i" bam""#,
            ), // 469
            ("**foo **bar baz**", r#""**foo " b"bar baz""#),             // 470
            ("*foo *bar baz*", r#""*foo " i"bar baz""#),                 // 471
            ("*[bar*](/url)", r#""*bar*""#),                             // 472
            ("_foo [bar_](/url)", r#""_foo bar_""#),                     // 473
            (
                "*<img src=\"foo\" title=\"*\"/>",
                r#""*<img src=\"foo\" title=\"*\"/>""#,
            ), // 474
            ("**<a href=\"**\">", r#""**<a href=\"**\">""#),             // 475
            ("*a `*`*", r#"i"a " ic"*""#),                               // 477
            ("_a `_`_", r#"i"a " ic"_""#),                               // 478
            (
                "**a<https://foo.bar/?q=**>",
                r#""**ahttps://foo.bar/?q=**""#,
            ), // 479
        ],
        parse_inline,
    );
}

#[test]
fn commonmark_links_and_images() {
    check(
        &[
            ("[link](/uri \"title\")", r#""link""#),               // 482
            ("[link](/uri)", r#""link""#),                         // 483
            ("[](./target.md)", ""),                               // 484
            ("[link]()", r#""link""#),                             // 485
            ("[link](<>)", r#""link""#),                           // 486
            ("[link](/my uri)", r#""[link](/my uri)""#),           // 488
            ("[link](</my uri>)", r#""link""#),                    // 489
            ("[a](<b)c>)", r#""a""#),                              // 492
            ("[link](\\(foo\\))", r#""link""#),                    // 494
            ("[link](foo(and(bar)))", r#""link""#),                // 495
            ("[link](foo(and(bar))", r#""[link](foo(and(bar))""#), // 496
            ("[link](foo\\)\\:)", r#""link""#),                    // 499
            ("[link](/url \"title \\\"&quot;\")", r#""link""#),    // 506
            ("[link](/url \"title\")", r#""link""#),               // 507
            (
                "[link](/url \"title \"and\" title\")",
                r#""[link](/url \"title \"and\" title\")""#,
            ), // 508
            ("[link [foo [bar]]](/uri)", r#""link [foo [bar]]""#), // 512
            ("[link] bar](/uri)", r#""[link] bar](/uri)""#),       // 513
            ("[link [bar](/uri)", r#""[link bar""#),               // 514
            ("[link \\[bar](/uri)", r#""link [bar""#),             // 515
            (
                "[link *foo **bar** `#`*](/uri)",
                r##""link " i"foo " bi"bar" i" " ic"#""##,
            ), // 516
            ("[foo [bar](/uri)](/uri)", r#""[foo bar](/uri)""#),   // 518
            (
                "[foo *[bar [baz](/uri)](/uri)*](/uri)",
                r#""[foo " i"[bar baz](/uri)" "](/uri)""#,
            ), // 519
            ("![[[foo](uri1)](uri2)](uri3)", "img(uri3)"),         // 520
            ("*[foo*](/uri)", r#""*foo*""#),                       // 521
            ("[foo *bar](baz*)", r#""foo *bar""#),                 // 522
            ("*foo [bar* baz]", r#"i"foo [bar" " baz]""#),         // 523
            (
                "[foo <bar attr=\"](baz)\">",
                r#""[foo <bar attr=\"](baz)\">""#,
            ), // 524
            ("[foo`](/uri)`", r#""[foo" c"](/uri)""#),             // 525
            (
                "[foo<https://example.com/?search=](uri)>",
                r#""[foohttps://example.com/?search=](uri)""#,
            ), // 526
            ("![foo](/url \"title\")", "img(/url)"),               // 572
            (
                "![foo *bar*](train.jpg \"train & tracks\")",
                "img(train.jpg)",
            ), // 573
            ("![foo ![bar](/url)](/url2)", "img(/url2)"),          // 574
            ("![foo [bar](/url)](/url2)", "img(/url2)"),           // 575
            (
                "My ![foo bar](/path/to/train.jpg  \"title\"   )",
                r#""My " img(/path/to/train.jpg)"#,
            ), // 578
            ("![foo](<url>)", "img(url)"),                         // 579
            ("![](/url)", "img(/url)"),                            // 580
            ("!\\[foo]", r#""![foo]""#),                           // 592
            ("\\![foo]", r#""![foo]""#),                           // 593
            ("<http://foo.bar.baz>", r#""http://foo.bar.baz""#),   // 594
            ("<irc://foo.bar:2233/baz>", r#""irc://foo.bar:2233/baz""#), // 597
            ("<MAILTO:FOO@BAR.BAZ>", r#""MAILTO:FOO@BAR.BAZ""#),   // 598
            ("<foo@bar.example.com>", r#""foo@bar.example.com""#), // 607
            ("<foo\\+@bar.example.com>", r#""<foo+@bar.example.com>""#), // 609
            ("<>", r#""<>""#),                                     // 610
            ("< https://foo.bar >", r#""< https://foo.bar >""#),   // 611
            ("<m:abc>", r#""<m:abc>""#),                           // 612
            ("<foo.bar.baz>", r#""<foo.bar.baz>""#),               // 613
        ],
        parse_inline,
    );
}

#[test]
fn commonmark_raw_html() {
    check(
        &[
            ("<a><bab><c2c>", r#""<a><bab><c2c>""#),         // 614
            ("<a/><b2/>", r#""<a/><b2/>""#),                 // 615
            ("<33> <__>", r#""<33> <__>""#),                 // 618
            ("<a h*#ref=\"hi\">", r#""<a h*#ref=\"hi\">""#), // 619
            (
                "foo <!-- this is a --\ncomment - with hyphens -->",
                "\"foo <!-- this is a --\\ncomment - with hyphens -->\"",
            ), // 625
            ("foo <!--> foo -->", r#""foo <!--> foo -->""#), // 626
            ("foo <?php echo $a; ?>", r#""foo <?php echo $a; ?>""#), // 627
            ("foo <![CDATA[>&<]]>", r#""foo <![CDATA[>&<]]>""#), // 629
            ("<a href=\"*\">*x*", r#""<a href=\"*\">" i"x""#),
        ],
        parse_inline,
    );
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
    "[a-zA-Z0-9äöüé ,.;:?-]{0,40}"
}

proptest! {
    #[test]
    fn nfr_02_parser_never_panics(line in "\\PC{0,60}") {
        let _ = parse_line(&line);
    }

    #[test]
    fn nfr_02_parser_never_panics_on_syntax(line in "[*_~+`\\[\\]()!<>&#\\\\a ;]{0,40}") {
        let _ = parse_line(&line);
    }

    #[test]
    fn fr_md_01_plain_text_is_one_section(text in plain_text()) {
        let sections = parse_inline(&text);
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
        let sections = parse_inline(&escaped);
        let joined: String = sections
            .iter()
            .map(|s| match s {
                Section::Text { text, style } => {
                    assert_eq!(*style, Style::PLAIN);
                    text.clone()
                }
                Section::Image { .. } => panic!("image"),
            })
            .collect();
        prop_assert_eq!(joined, text);
    }

    #[test]
    fn fr_md_02_wrapped_text_gets_style(text in "[a-zA-Z0-9][a-zA-Z0-9 ]{0,20}[a-zA-Z0-9]") {
        for (marker, style) in [
            ("**", Style::BOLD),
            ("*", Style::ITALIC),
            ("++", Style::UNDERLINE),
            ("~~", Style::STRIKE),
        ] {
            let sections = parse_inline(&format!("{marker}{text}{marker}"));
            prop_assert_eq!(sections, vec![Section::Text { text: text.clone(), style }]);
        }
    }
}
