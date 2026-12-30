// SPDX-License-Identifier: GPL-3.0-only
use std::collections::BTreeSet;

use super::*;

fn roboto() -> Face {
    let bytes = include_bytes!("../../../../tests/fonts/Roboto-Regular.ttf");
    Face::new(FontData::new(&bytes[..], REGULAR_WEIGHT)).unwrap()
}

fn formula(tex: &str) -> Result<Formula, MathError> {
    Formula::new(tex, &roboto(), &mut FormulaFonts::default())
}

fn drawn(tex: &str, size: FontSize) -> Drawn {
    let mut engine = TextEngine::new();
    formula(tex)
        .unwrap()
        .draw(&mut engine, size, Resolution::square(180))
}

#[test]
fn fr_tex_02_supported_commands() {
    for tex in [
        "x^{2}_{i}",
        r"\alpha\beta\Omega\mu",
        r"\frac{a}{b}",
        r"\sqrt[3]{x}",
        r"\sum_{i=1}^{n}",
        r"\prod_{i}^{n}",
        r"\int_0^1",
        r"\left(\frac{a}{b}\right)",
        r"\pm\cdot\times\leq\geq\neq\approx\infty\to",
        r"\mathrm{k}\mathbf{F}\text{Grösse}\vec{B}",
        r"a\,b\ c\quad d",
        r"\begin{pmatrix}a&b\\c&d\end{pmatrix}",
        r"\mathrm{H_2SO_4}",
        r"5\$",
    ] {
        let drawn = drawn(tex, FontSize::points(10));
        assert!(!drawn.dots.is_empty() && drawn.advance > 0, "{tex}");
        assert!(drawn.bounds().unwrap().left >= 0, "{tex}");
    }
}

#[test]
fn fr_tex_02_errors() {
    for (tex, message) in [
        (
            r"\foo{x}",
            r"invalid formula '\foo{x}': Undefined control sequence: \foo",
        ),
        // left out for now (Q-157 (9))
        (
            r"\ce{H2O}",
            r"invalid formula '\ce{H2O}': Undefined control sequence: \ce",
        ),
        (
            r"\rule{1000000em}{1em}",
            r"invalid formula '\rule{1000000em}{1em}': formula too large",
        ),
        (r"\color{red}x", "colors are not supported in formulas"),
        (r"\colorbox{red}{x}", "colors are not supported in formulas"),
        (r"\text{字}", r"no glyph for '字' in formula '\text{字}'"),
    ] {
        assert_eq!(formula(tex).unwrap_err().to_string(), message);
    }
    assert!(matches!(
        formula(r"\frac{1"),
        Err(MathError::Invalid { .. })
    ));
}

#[test]
fn fr_tex_02_no_panic() {
    use proptest::prelude::*;
    proptest!(|(tex in r"([a-c0-3 ^_{}&$%#~']|\\(frac|sqrt|left|right|text|vec|sum|,|\\|\{|\(|begin\{pmatrix\}|end\{pmatrix\})){1,12}")| {
        let _ = formula(&tex);
    });
}

/// The character `µ` is missing in the fonts for formulas and comes from `--font`.
#[test]
fn fr_tex_03_missing_characters_from_the_text_font() {
    let parts = formula(r"5\,\mathrm{µm}").unwrap().parts;
    let hairlines: Vec<f32> = parts
        .iter()
        .filter_map(|part| match part {
            Part::Glyph { hairline, .. } => Some(*hairline),
            _ => None,
        })
        .collect();
    assert_eq!(hairlines, [HAIRLINE_EM, 0.0, HAIRLINE_EM]);
    // the next character starts after it
    let width = roboto().char_measures('µ').unwrap().0;
    let (both, second) = (formula("µm").unwrap().width, formula("m").unwrap().width);
    assert!(
        (both - second - width).abs() < 0.01,
        "{both} {second} {width}"
    );
}

/// Rows in which at least 70 % of the width of the formula is black, neighbours counted once.
fn bars(dots: &[(i32, i32)]) -> usize {
    let dots: BTreeSet<(i32, i32)> = dots.iter().map(|&(x, y)| (y, x)).collect();
    let left = dots.iter().map(|dot| dot.1).min().unwrap_or(0);
    let width = dots.iter().map(|dot| dot.1 + 1 - left).max().unwrap_or(0);
    let rows: BTreeSet<i32> = dots.iter().map(|dot| dot.0).collect();
    let full = |row: i32| {
        let count = dots.range((row, i32::MIN)..=(row, i32::MAX)).count();
        i32::try_from(count * 10).unwrap() >= width * 7
    };
    rows.iter()
        .filter(|&&row| full(row) && !full(row - 1))
        .count()
}

/// Q-157 (6): no bar of a symbol gets lost in a small font size; with the plain threshold `±`
/// lost one at 8.4 pt.
#[test]
fn fr_tex_03_minimum_stroke() {
    for (tex, expected) in [("=", 2), ("+", 1), ("-", 1), (r"\pm", 2), (r"\leq", 1)] {
        for size in (50..=150).map(|tenths| FontSize::centi_points(tenths * 10)) {
            assert_eq!(bars(&drawn(tex, size).dots), expected, "{tex} {size}");
        }
    }
    // the minus of an exponent
    for size in (50..=150).map(|tenths| FontSize::centi_points(tenths * 10)) {
        let all = drawn("10^{-3}", size).dots.len();
        let without = drawn("10^{3}", size).dots.len();
        assert!(all > without, "{size}");
    }
}

#[test]
fn fr_tex_03_large_glyphs_are_not_widened() {
    let face = roboto();
    let id = face.glyph_id('-').unwrap();
    let dots = |hairline: f32, px: f32| {
        let mut dots = Vec::new();
        let glyph = FormulaGlyph {
            face: &face,
            id,
            px,
            hairline,
        };
        let square = Resolution::square(180);
        TextEngine::new().for_each_dot_of_glyph(&glyph, square, |x, y| dots.push((x, y)));
        dots
    };
    assert_eq!(dots(HAIRLINE_EM, 30.0), dots(0.0, 30.0));
    assert!(dots(HAIRLINE_EM, 12.0).len() >= dots(0.0, 12.0).len());
}

/// FR-PRN-07: in high resolution the formula is twice as long in raster lines, not higher.
#[test]
fn fr_tex_03_high_resolution() {
    let formula = formula(r"\frac{a}{b} + \sqrt{x}").unwrap();
    let mut engine = TextEngine::new();
    for size in [FontSize::points(8), FontSize::points(20)] {
        let normal = formula.draw(&mut engine, size, Resolution::square(180));
        let high = formula.draw(&mut engine, size, Resolution::high(180));
        assert!((high.advance - 2 * normal.advance).abs() <= 1);
        let height = |drawn: &Drawn| drawn.bounds().unwrap().height();
        assert!((height(&high) - height(&normal)).abs() <= 1);
    }
}
