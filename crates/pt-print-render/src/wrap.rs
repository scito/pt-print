// SPDX-License-Identifier: GPL-3.0-only
//! Word wrap `-W` (FR-LAY-05, M11.9, Q-132, Q-146): the lines of a text block are wrapped at
//! whitespace so that the block fits `--max-length` or `--fixed-length` as large as possible, with
//! balanced line breaks.

use std::collections::HashMap;
use std::rc::Rc;

use crate::bidi::Direction;
use crate::compose::{Context, LabelStyle, RenderError, plain_text, tolerated};
use crate::font_size::FontSize;
use crate::line::{self, Line, LineFont};
use crate::max_len::{self, Limit};
use crate::numeric::extent;
use crate::settings::FontSettings;
use crate::text::{MEASURE_SUFFIX, Rendered, SizedFace, TextEngine, TextError};
use crate::vertical::Measures;

/// A hard line of a block (`-t`, `-n`, `\n`) with its font (FR-LAY-05).
struct HardLine {
    words: Vec<String>,
    /// With the face in the fixed direction.
    font: LineFont,
    /// The fixed direction, which the parts of the line keep (FR-EXT-18).
    direction: Direction,
}

/// Widths of the word ranges at one size: `widths[h][i][j]` is the ink width of the words
/// `i..=j` of hard line `h`, joined by one space; `None` past the first range wider than the
/// limit (wider ranges are never used).
type Widths = Vec<Vec<Vec<Option<i64>>>>;

/// The words of `text`; leading, trailing and repeated whitespace is dropped (Q-132).
fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

/// Renders a text block with `-W` in lines of at most `limit` (FR-LAY-05).
///
/// # Errors
/// The errors of the text rendering, and [`TextError::WordTooLong`] if a word does not fit even
/// at `--min-font-size` or at `--font-size`; with `-f` a warning and the block clipped.
pub(crate) fn render_wrapped(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    limit: Limit,
) -> Result<Rendered, RenderError> {
    let settings = &style.settings;
    let whole = plain(lines);
    let mut search = Wrapper::new(hard_lines(context, &whole, style)?, style);
    let limit_px = i64::from(limit.to_px(style.resolution.along));
    let (size, broken) = if line::is_automatic(&search.fonts()) {
        match search.automatic(context.engine, limit_px) {
            Some(found) => found,
            None if !search.height_fits(
                context.engine,
                &vec![1; whole.len()],
                settings.min_size(),
            ) =>
            {
                // the height first (Q-144 (5)): the message of FR-TXT-04
                return plain_text(context, &whole, style, false);
            }
            None => match search.fixed(context.engine, settings.min_size(), limit_px) {
                // every word fits, but not that many lines: the message of FR-TXT-04
                Some(lines) => (settings.min_size(), lines),
                None => return search.word_too_long(context, settings.min_size(), limit),
            },
        }
    } else {
        let size = line::largest(&search.fonts(), FontSize::AUTOMATIC);
        match search.fixed(context.engine, size, limit_px) {
            Some(lines) => (size, lines),
            None => return search.word_too_long(context, size, limit),
        }
    };
    plain_text(context, &broken, &style.with_max_size(Some(size)), false)
}

/// The hard lines without wrapping, with whitespace as in the block.
fn plain(lines: &[Line]) -> Vec<Line> {
    let split = |line: &Line| -> Vec<Line> {
        let part = |text: &str| Line {
            text: text.to_owned(),
            font: Rc::clone(&line.font),
            direction: line.direction,
        };
        line.text.split('\n').map(part).collect()
    };
    lines.iter().flat_map(split).collect()
}

/// The hard lines `whole` as words in their fonts.
fn hard_lines(
    context: &mut Context<'_>,
    whole: &[Line],
    style: &LabelStyle,
) -> Result<Vec<HardLine>, RenderError> {
    let mut hard = Vec::with_capacity(whole.len());
    for line in whole {
        let direction = line.direction.resolved(&line.text);
        let mut font = context.line_font(&line.font, style.settings.ligatures)?;
        font.face = font.face.with_direction(direction);
        hard.push(HardLine {
            words: words(&line.text),
            font,
            direction,
        });
    }
    Ok(hard)
}

/// The search for the line breaks and the font size of one block.
struct Wrapper<'a> {
    hard: Vec<HardLine>,
    /// Whether the hard lines have different fonts or sizes (Q-214).
    mixed: bool,
    style: &'a LabelStyle,
    /// The end of every measuring text.
    suffix: String,
    widths: HashMap<(FontSize, i64), Widths>,
}

impl<'a> Wrapper<'a> {
    fn new(hard: Vec<HardLine>, style: &'a LabelStyle) -> Self {
        let extra = style.settings.measuring_extra(&style.measure_extra);
        let mut wrapper = Self {
            hard,
            mixed: false,
            style,
            suffix: format!("{MEASURE_SUFFIX}{extra}"),
            widths: HashMap::new(),
        };
        wrapper.mixed = line::is_mixed(&wrapper.fonts());
        wrapper
    }

    /// The fonts of the hard lines.
    fn fonts(&self) -> Vec<Rc<FontSettings>> {
        let font = |line: &HardLine| Rc::clone(&line.font.settings);
        self.hard.iter().map(font).collect()
    }

    /// The largest number of lines: one word per line, one line per hard line without words.
    fn most_lines(&self) -> usize {
        self.hard.iter().map(|line| line.words.len().max(1)).sum()
    }

    /// Whether the hard lines, broken into `counts` lines each, fit across the tape at `size`
    /// (FR-TXT-07).
    fn height_fits(&self, engine: &mut TextEngine, counts: &[usize], size: FontSize) -> bool {
        self.height(engine, counts, size) <= i64::from(self.style.print_width)
    }

    /// The height of the block; in one font and size only the sum of `counts` matters. For the
    /// height of any breaks all words in the same font and size are one measuring text (FR-TXT-04).
    fn height(&self, engine: &mut TextEngine, counts: &[usize], size: FontSize) -> i64 {
        self.height_of(&self.measures(engine, size), counts)
    }

    /// The measures of the hard lines at `size`.
    fn measures(&self, engine: &mut TextEngine, size: FontSize) -> Vec<Measures> {
        let resolution = self.style.resolution;
        let fonts: Vec<&LineFont> = self.hard.iter().map(|line| &line.font).collect();
        engine.line_measures(&fonts, size, resolution, |engine, same, font| {
            let words = same.iter().flat_map(|&index| &self.hard[index].words);
            let words: Vec<&str> = words.map(String::as_str).collect();
            let text = format!("{}{}", words.join(" "), self.suffix);
            vec![engine.measure(font, &text)]
        })
    }

    /// The height of the block with these `measures` of the hard lines.
    fn height_of(&self, measures: &[Measures], counts: &[usize]) -> i64 {
        let lines: Vec<Measures> = measures
            .iter()
            .zip(counts)
            .flat_map(|(measures, &count)| std::iter::repeat_n(*measures, count))
            .collect();
        let across = self.style.resolution.across;
        self.style.settings.block_height(&lines, across)
    }

    /// The smallest number of lines of every hard line whose words fit `limit` at `size`: every
    /// line takes as many words as fit. Only these lines are measured, not all [`Widths`].
    fn fewest(&self, engine: &mut TextEngine, size: FontSize, limit: i64) -> Option<Vec<usize>> {
        let resolution = self.style.resolution;
        let fewest = |HardLine { words, font, .. }: &HardLine| {
            let font = font.at(size, resolution);
            let mut lines = 1;
            let mut line = String::new();
            for word in words {
                let first = line.is_empty();
                if !first {
                    line.push(' ');
                }
                line.push_str(word);
                if ink_width(engine, font, &line) <= limit {
                    continue;
                }
                if first || ink_width(engine, font, word) > limit {
                    return None;
                }
                lines += 1;
                line.clone_from(word);
            }
            Some(lines)
        };
        self.hard.iter().map(fewest).collect()
    }

    /// [`automatic`](Self::automatic) for hard lines in different fonts or sizes (Q-214): every
    /// one is broken into as few lines as possible.
    fn automatic_mixed(
        &mut self,
        engine: &mut TextEngine,
        limit: i64,
    ) -> Option<(FontSize, Vec<Line>)> {
        let style = self.style;
        let settings = &style.settings;
        let size = engine.find_size(
            i64::from(self.style.print_width),
            settings.min_size(),
            settings.max_size(),
            |engine, size| match self.fewest(engine, size, limit) {
                Some(counts) => self.height(engine, &counts, size),
                None => i64::MAX,
            },
        )?;
        Some((size, self.wrap_mixed(engine, size, limit)?))
    }

    /// The balanced breaks of every hard line on its own into as few lines as possible.
    fn wrap_mixed(
        &mut self,
        engine: &mut TextEngine,
        size: FontSize,
        limit: i64,
    ) -> Option<Vec<Line>> {
        let counts = self.fewest(engine, size, limit)?;
        let widths = self.widths(engine, size, limit).clone();
        let mut lines = Vec::new();
        for (index, (ranges, count)) in widths.into_iter().zip(counts).enumerate() {
            let one = vec![ranges];
            let most = widest(&one, count)?;
            let breaks = even(&one, count, most, limit)?;
            lines.extend(
                breaks
                    .into_iter()
                    .map(|(_, start, end)| self.line(index, start, end)),
            );
        }
        Some(lines)
    }

    /// The words `start..end` of the hard line `index` as a line.
    fn line(&self, index: usize, start: usize, end: usize) -> Line {
        let hard = &self.hard[index];
        Line {
            text: hard.words.get(start..end).unwrap_or_default().join(" "),
            font: Rc::clone(&hard.font.settings),
            direction: hard.direction,
        }
    }

    /// The widths of the word ranges at `size` up to `limit`.
    fn widths(&mut self, engine: &mut TextEngine, size: FontSize, limit: i64) -> &Widths {
        let (hard, resolution) = (&self.hard, self.style.resolution);
        self.widths.entry((size, limit)).or_insert_with(|| {
            hard.iter()
                .map(|HardLine { words, font, .. }| {
                    let font = font.at(size, resolution);
                    (0..words.len())
                        .map(|start| {
                            let mut row = vec![None; words.len()];
                            for end in start..words.len() {
                                let text = words[start..=end].join(" ");
                                let width = ink_width(engine, font, &text);
                                row[end] = Some(width);
                                if width > limit {
                                    break;
                                }
                            }
                            row
                        })
                        .collect()
                })
                .collect()
        })
    }

    /// The largest size and its lines over all numbers of lines (Q-132 (5)(a), (c)).
    fn automatic(&mut self, engine: &mut TextEngine, limit: i64) -> Option<(FontSize, Vec<Line>)> {
        if self.mixed {
            return self.automatic_mixed(engine, limit);
        }
        let style = self.style;
        let settings = &style.settings;
        let want = i64::from(self.style.print_width);
        // the searches try mostly the same sizes: the fewest lines that fit `limit` and the
        // measures at each of them
        let mut tried: HashMap<FontSize, (Option<usize>, Vec<Measures>)> = HashMap::new();
        let mut best: Option<(FontSize, usize)> = None;
        for lines in self.hard.len()..=self.most_lines() {
            if !self.height_fits(engine, &[lines], settings.min_size()) {
                break;
            }
            let size = engine.find_size(
                want,
                settings.min_size(),
                settings.max_size(),
                |engine, size| {
                    let (fewest, measures) = tried.entry(size).or_insert_with(|| {
                        let fewest = self.fewest(engine, size, limit);
                        let lines = fewest.map(|counts| counts.iter().sum());
                        (lines, self.measures(engine, size))
                    });
                    if fewest.is_some_and(|fewest| fewest <= lines) {
                        self.height_of(measures, &[lines])
                    } else {
                        i64::MAX
                    }
                },
            );
            if let Some(size) = size
                && best.is_none_or(|(found, _)| size > found)
            {
                best = Some((size, lines));
            }
        }
        let (size, lines) = best?;
        let wrapped = self.wrap(engine, size, lines, limit)?;
        Some((size, wrapped))
    }

    /// The lines at a fixed size: the smallest number of lines that fits (Q-146 (3)).
    fn fixed(&mut self, engine: &mut TextEngine, size: FontSize, limit: i64) -> Option<Vec<Line>> {
        if self.mixed {
            return self.wrap_mixed(engine, size, limit);
        }
        let lines = self.fewest(engine, size, limit)?.iter().sum();
        self.wrap(engine, size, lines, limit)
    }

    /// The balanced breaks into `lines` lines at `size` (Q-146 (4)).
    fn wrap(
        &mut self,
        engine: &mut TextEngine,
        size: FontSize,
        lines: usize,
        limit: i64,
    ) -> Option<Vec<Line>> {
        let widths = self.widths(engine, size, limit);
        let most = widest(widths, lines)?;
        let ranges = even(widths, lines, most, limit)?;
        Some(
            ranges
                .into_iter()
                .map(|(h, start, end)| self.line(h, start, end))
                .collect(),
        )
    }

    /// [`TextError::WordTooLong`] for the first word wider than the limit at `size`; with `-f`
    /// the block wrapped as if the limit were the longest word and clipped (Q-146 (2)).
    fn word_too_long(
        &mut self,
        context: &mut Context<'_>,
        size: FontSize,
        limit: Limit,
    ) -> Result<Rendered, RenderError> {
        let resolution = self.style.resolution;
        let limit_px = limit.to_px(resolution.along);
        let mut longest = None;
        let mut first = None;
        for HardLine { words, font, .. } in &self.hard {
            let font = font.at(size, resolution);
            for word in words {
                let ink = context.engine.measure(font, word);
                let width = ink.map_or(0, |ink| extent(i64::from(ink.width())));
                if width > limit_px && first.is_none() {
                    first = Some((word.clone(), width));
                }
                longest = longest.max(Some(width));
            }
        }
        let (word, width) = first.unwrap_or_default();
        let error = TextError::WordTooLong {
            word,
            excess: limit.excess(width, resolution.along),
        };
        let error = tolerated(error, self.style.force)?;
        let wide = i64::from(longest.unwrap_or(limit_px).max(limit_px));
        let wrapped = self.fixed(context.engine, size, wide).unwrap_or_else(|| {
            let whole = |(index, line): (usize, &HardLine)| self.line(index, 0, line.words.len());
            self.hard.iter().enumerate().map(whole).collect()
        });
        // at `--min-font-size` (automatic) or at `--font-size`
        let at_size = if line::is_automatic(&self.fonts()) {
            self.style.with_max_size(Some(size))
        } else {
            self.style.clone()
        };
        let block = plain_text(context, &wrapped, &at_size, false)?;
        context.tolerate(error)?;
        Ok(block.map(|bitmap| max_len::fit_to(&bitmap, limit_px, self.style.align())))
    }
}

/// The ink width of `text`, 0 without ink.
fn ink_width(engine: &mut TextEngine, font: SizedFace<'_>, text: &str) -> i64 {
    let ink = engine.measure(font, text);
    ink.map_or(0, |ink| i64::from(ink.width()))
}

/// The smallest widest line of `lines` lines (Q-132 (5)(b)); `None` if the words cannot be
/// split into that many lines.
fn widest(widths: &Widths, lines: usize) -> Option<i64> {
    // per hard line: the smallest widest line for k lines
    let per_line: Vec<Vec<Option<i64>>> = widths
        .iter()
        .map(|ranges| partitions(ranges, i64::max, Some))
        .collect();
    distribute(&per_line, lines, i64::max).map(|(cost, _)| cost)
}

/// The breaks into `lines` lines with every line at most `most` wide and the smallest sum of
/// `(limit − width)²`, on a tie the later breaks: `(hard line, first word, end)` per line.
fn even(
    widths: &Widths,
    lines: usize,
    most: i64,
    limit: i64,
) -> Option<Vec<(usize, usize, usize)>> {
    let cost = |width: i64| (width <= most).then(|| (limit - width).pow(2));
    let per_line: Vec<Vec<Option<i64>>> = widths
        .iter()
        .map(|ranges| partitions(ranges, |a, b| a + b, cost))
        .collect();
    let (_, counts) = distribute(&per_line, lines, |a, b| a + b)?;
    let mut result = Vec::new();
    for (h, (ranges, count)) in widths.iter().zip(counts).enumerate() {
        if ranges.is_empty() {
            result.push((h, 0, 0));
            continue;
        }
        let breaks = breaks(ranges, count, |a, b| a + b, cost)?;
        result.extend(breaks.into_iter().map(|(start, end)| (h, start, end)));
    }
    Some(result)
}

/// The best cost of every partition of one hard line into k = 1 … words lines: index k − 1;
/// a hard line without words has one line of cost 0.
fn partitions(
    ranges: &[Vec<Option<i64>>],
    combine: impl Fn(i64, i64) -> i64,
    cost: impl Fn(i64) -> Option<i64>,
) -> Vec<Option<i64>> {
    if ranges.is_empty() {
        return vec![Some(0)];
    }
    let words = ranges.len();
    let mut best = table(ranges, words, combine, cost);
    let partitions = best.swap_remove(words).into_iter().skip(1);
    partitions.map(|best| Some(best?.cost)).collect()
}

/// The breaks of one hard line into `count` lines: `(first word, end)` per line.
fn breaks(
    ranges: &[Vec<Option<i64>>],
    count: usize,
    combine: impl Fn(i64, i64) -> i64 + Copy,
    cost: impl Fn(i64) -> Option<i64> + Copy,
) -> Option<Vec<(usize, usize)>> {
    let best = table(ranges, count, combine, cost);
    let mut result = Vec::with_capacity(count);
    let mut end = ranges.len();
    for lines in (1..=count).rev() {
        let start = best[end][lines]?.start;
        result.push((start, end));
        end = start;
    }
    result.reverse();
    Some(result)
}

/// The best way to set the first words of a hard line in a number of lines.
#[derive(Debug, Clone, Copy)]
struct Best {
    cost: i64,
    /// The first word of the last line.
    start: usize,
}

/// Dynamic programming over the first `m` words in `k` lines; on equal cost the later start (the
/// later break, Q-146 (4)).
fn table(
    ranges: &[Vec<Option<i64>>],
    count: usize,
    combine: impl Fn(i64, i64) -> i64,
    cost: impl Fn(i64) -> Option<i64>,
) -> Vec<Vec<Option<Best>>> {
    let words = ranges.len();
    let mut best: Vec<Vec<Option<Best>>> = vec![vec![None; count + 1]; words + 1];
    best[0][0] = Some(Best { cost: 0, start: 0 });
    for end in 1..=words {
        for lines in 1..=count.min(end) {
            for start in lines - 1..end {
                let Some(before) = best[start][lines - 1] else {
                    continue;
                };
                let Some(line) = ranges[start][end - 1].and_then(&cost) else {
                    continue;
                };
                let cost = if lines == 1 {
                    line
                } else {
                    combine(before.cost, line)
                };
                if best[end][lines].is_none_or(|found| cost <= found.cost) {
                    best[end][lines] = Some(Best { cost, start });
                }
            }
        }
    }
    best
}

/// The best distribution of `lines` lines over the hard lines, at least one each: the cost and
/// the number of lines per hard line; on equal cost fewer lines in the earlier hard lines (the
/// later breaks).
fn distribute(
    per_line: &[Vec<Option<i64>>],
    lines: usize,
    combine: impl Fn(i64, i64) -> i64,
) -> Option<(i64, Vec<usize>)> {
    // best[h][j]: the first h hard lines in j lines
    let mut best = vec![vec![None; lines + 1]; per_line.len() + 1];
    let mut chosen = vec![vec![0; lines + 1]; per_line.len() + 1];
    best[0][0] = Some((0, false));
    for (h, costs) in per_line.iter().enumerate() {
        for total in 1..=lines {
            for (index, cost) in costs.iter().enumerate() {
                let count = index + 1;
                let (Some(cost), Some(rest)) = (cost, total.checked_sub(count)) else {
                    continue;
                };
                let Some((before, started)) = best[h][rest] else {
                    continue;
                };
                let value = if started {
                    combine(before, *cost)
                } else {
                    *cost
                };
                // ascending count: `<=` gives a later hard line more lines on a tie, so the
                // earlier ones keep fewer
                if best[h + 1][total].is_none_or(|(found, _)| value <= found) {
                    best[h + 1][total] = Some((value, true));
                    chosen[h + 1][total] = count;
                }
            }
        }
    }
    let (cost, _) = best[per_line.len()][lines]?;
    let mut counts = vec![0; per_line.len()];
    let mut rest = lines;
    for h in (0..per_line.len()).rev() {
        counts[h] = chosen[h + 1][rest];
        rest -= counts[h];
    }
    Some((cost, counts))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Widths of the word ranges of one hard line from the word widths, a space counting 1.
    fn ranges(words: &[i64]) -> Vec<Vec<Option<i64>>> {
        (0..words.len())
            .map(|start| {
                (0..words.len())
                    .map(|end| {
                        (end >= start).then(|| {
                            words[start..=end].iter().sum::<i64>()
                                + i64::try_from(end - start).unwrap()
                        })
                    })
                    .collect()
            })
            .collect()
    }

    proptest::proptest! {
        /// One table for all numbers of lines has the same costs as one table for each.
        #[test]
        fn fr_lay_05_partitions_of_any_words(
            words in proptest::collection::vec(1_i64..20, 0..9),
            limit in 1_i64..60,
        ) {
            let mut ranges = ranges(&words);
            for width in ranges.iter_mut().flatten() {
                *width = width.filter(|width| *width <= limit);
            }
            let cost = |width: i64| (width < limit).then(|| (limit - width).pow(2));
            let single = |sum: bool| -> Vec<Option<i64>> {
                let costs = (1..=words.len()).map(|count| {
                    let best = if sum {
                        table(&ranges, count, |a, b| a + b, cost)
                    } else {
                        table(&ranges, count, i64::max, Some)
                    };
                    best[words.len()][count].map(|best| best.cost)
                });
                if words.is_empty() { vec![Some(0)] } else { costs.collect() }
            };
            proptest::prop_assert_eq!(partitions(&ranges, i64::max, Some), single(false));
            proptest::prop_assert_eq!(partitions(&ranges, |a, b| a + b, cost), single(true));
        }
    }

    #[test]
    fn fr_lay_05_hard_lines() {
        let block = ["  Server   Rack\nRoom 3 ".to_owned(), String::new()];
        let style = LabelStyle::default_for_tests();
        let lines = line::lines_of(&block.into_iter().collect(), &style);
        let words: Vec<_> = plain(&lines).iter().map(|line| words(&line.text)).collect();
        assert_eq!(
            words,
            vec![
                vec!["Server".to_owned(), "Rack".to_owned()],
                vec!["Room".to_owned(), "3".to_owned()],
                vec![],
            ]
        );
    }

    #[test]
    fn fr_lay_05_balanced_breaks() {
        // "Server Rack Room 3": greedy would give "Server Rack Room" / "3"
        let widths = vec![ranges(&[6, 4, 4, 1])];
        assert_eq!(widest(&widths, 1), Some(18));
        assert_eq!(widest(&widths, 2), Some(11));
        assert_eq!(even(&widths, 2, 11, 20), Some(vec![(0, 0, 2), (0, 2, 4)]));
        assert_eq!(widest(&widths, 4), Some(6));
        assert_eq!(widest(&widths, 5), None);
    }

    #[test]
    fn q_146_ties_most_even_then_later_breaks() {
        // widest 5 either way: "aaaaa" | "b c" | "d" against "aaaaa" | "b" | "c d": the same
        // squares, so the later break
        let widths = vec![ranges(&[5, 1, 1, 1])];
        assert_eq!(widest(&widths, 3), Some(5));
        assert_eq!(
            even(&widths, 3, 5, 5),
            Some(vec![(0, 0, 1), (0, 1, 3), (0, 3, 4)])
        );
        // most even: "aaaaa" | "b c" | "d e" rather than "aaaaa" | "b" | "c d e", both with the
        // widest line 5
        let widths = vec![ranges(&[5, 1, 1, 1, 1])];
        assert_eq!(widest(&widths, 3), Some(5));
        assert_eq!(
            even(&widths, 3, 5, 5),
            Some(vec![(0, 0, 1), (0, 1, 3), (0, 3, 5)])
        );
    }

    #[test]
    fn fr_lay_05_hard_lines_stay_apart() {
        // two hard lines: at least one line each, the extra line where it helps
        let widths = vec![ranges(&[3]), ranges(&[4, 4])];
        assert_eq!(widest(&widths, 1), None);
        assert_eq!(widest(&widths, 2), Some(9));
        assert_eq!(widest(&widths, 3), Some(4));
        assert_eq!(
            even(&widths, 3, 4, 10),
            Some(vec![(0, 0, 1), (1, 0, 1), (1, 1, 2)])
        );
        // a hard line without words
        let widths = vec![vec![], ranges(&[2])];
        assert_eq!(widest(&widths, 2), Some(2));
        assert_eq!(even(&widths, 2, 2, 5), Some(vec![(0, 0, 0), (1, 0, 1)]));
    }
}
