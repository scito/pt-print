// SPDX-License-Identifier: GPL-3.0-only
//! The elements of a label before they are drawn (FR-OUT-01, FR-OUT-10, FR-OUT-11): the print
//! commands that `--overlay` or `--below` joins with the settings in effect, and what depends on the elements around them.

use super::style::LabelStyle;
use crate::job::{Job, Overlay, RowHeight};
use crate::qr::Neighbours;
use crate::settings::Setting;
use crate::text::Align;

/// A print command with the settings in effect (FR-CLI-03).
pub(super) struct PrintCommand<'a> {
    /// The index of the job.
    pub(super) index: usize,
    pub(super) job: &'a Job,
    pub(super) style: LabelStyle,
    /// Its place along the tape within a longer element (`-a`, FR-OUT-10, Q-259).
    pub(super) place: Align,
    /// `--vmargin` was given before it, not only the configuration key (Q-168).
    pub(super) vmargin_given: bool,
    /// `--frame` or `--no-frame` stands between the print command before it and this one.
    pub(super) frame_given: bool,
}

/// How a print command belongs to the one before it.
#[derive(Debug, Clone, Copy)]
pub(super) enum Joint {
    /// On top of it (`--overlay`, FR-OUT-10).
    Over(Overlay),
    /// In a row below it (`--below`, FR-OUT-11).
    Below(Option<RowHeight>),
}

impl Joint {
    /// How its dots are drawn.
    pub(super) fn ink(self) -> Overlay {
        match self {
            Self::Over(ink) => ink,
            Self::Below(_) => Overlay::Black,
        }
    }
}

/// A print command with those that `--overlay` draws on top of it (FR-OUT-10) or `--below` below
/// it (FR-OUT-11).
pub(super) struct Element<'a> {
    /// Its frame and `--invert` apply to the whole element.
    pub(super) base: PrintCommand<'a>,
    pub(super) joined: Vec<(Joint, PrintCommand<'a>)>,
}

/// The elements of `jobs` in their order; `style` has the settings before the first of their
/// options (Q-91, Q-212).
pub(super) fn elements<'a>(jobs: &'a [Job], style: &LabelStyle) -> Vec<Element<'a>> {
    let mut current = style.clone();
    let (mut vmargin_given, mut frame_given) = (false, false);
    let mut joint = None;
    let mut elements: Vec<Element> = Vec::new();
    for (index, job) in jobs.iter().enumerate() {
        match job {
            Job::Setting(setting) => {
                vmargin_given |= matches!(setting, Setting::VMargin(_));
                frame_given |= matches!(setting, Setting::Frame(_));
                current.settings.apply(setting.clone());
            }
            Job::Overlay(ink) => joint = Some(Joint::Over(*ink)),
            Job::Below(height) => joint = Some(Joint::Below(*height)),
            Job::Text(_)
            | Job::Image { .. }
            | Job::Cutmark
            | Job::Pad(_)
            | Job::VLine(_)
            | Job::QrCode(_)
            | Job::SvgPath(_) => {
                let command = PrintCommand {
                    index,
                    job,
                    style: current.for_job(job, index),
                    // not the alignment that `for_job` derives from the text (FR-EXT-18)
                    place: current.settings.align.unwrap_or(Align::Center),
                    vmargin_given,
                    frame_given: std::mem::take(&mut frame_given),
                };
                // V46, V59: there is something before it
                match joint.take().zip(elements.last_mut()) {
                    Some((joint, element)) => element.joined.push((joint, command)),
                    None => elements.push(Element {
                        base: command,
                        joined: Vec::new(),
                    }),
                }
            }
        }
    }
    elements
}

impl Element<'_> {
    /// Whether it is white on black (FR-OUT-07). Not QR codes, which many scanners do not read
    /// white on black, nor cut marks (Q-153), unless they are joined with others (Q-197 (4)).
    pub(super) fn is_inverted(&self) -> bool {
        let black_on_white =
            self.joined.is_empty() && matches!(self.base.job, Job::QrCode(_) | Job::Cutmark);
        self.base.style.settings.invert && !black_on_white
    }

    /// Whether a frame that is open after it ends there: an option stands behind its base.
    pub(super) fn changes_frame(&self) -> bool {
        self.joined.iter().any(|(_, command)| command.frame_given)
    }

    /// Whether a QR code next to it keeps its distance (Q-88): not from padding, whose space the
    /// user chose, unless it is black (FR-OUT-07).
    fn is_neighbour(&self) -> bool {
        !matches!(self.base.job, Job::Pad(_)) || self.is_inverted() || !self.joined.is_empty()
    }
}

/// The neighbours of a QR code in the element `at` (Q-88): the element on each side, or before it
/// the line of the frame around the code, with `sides` (FR-OUT-09). Within an overlay or a stack these are the
/// neighbours of the whole element, on both sides if there is one, so that the code stays centered
/// (FR-OUT-10, FR-OUT-11).
pub(super) fn neighbours(elements: &[Element<'_>], at: usize, sides: bool) -> Neighbours {
    let before = at.checked_sub(1).and_then(|before| elements.get(before));
    let (element, after) = (elements.get(at), elements.get(at + 1));
    // the line of the frame starts at the option or the end of the label
    let line_between =
        |next: Option<&Element<'_>>| sides && next.is_none_or(|next| next.base.frame_given);
    let before = before.map_or(sides, |before| {
        line_between(element) || before.is_neighbour()
    });
    // an option inside of the element ends the frame behind the whole element
    let frame_ends = sides && element.is_some_and(Element::changes_frame);
    let after = frame_ends || line_between(after) || after.is_some_and(Element::is_neighbour);
    let joined = element.is_some_and(|element| !element.joined.is_empty());
    Neighbours {
        before: before || (joined && after),
        after: after || (joined && before),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Length;

    #[test]
    fn fr_out_10_elements_of_an_overlay() {
        let line = || Job::VLine(Length::Px(1));
        let over = || Job::Overlay(Overlay::Black);
        let jobs = [
            line(),
            line(),
            over(),
            Job::Setting(Setting::Align(Align::Right)),
            line(),
            Job::Setting(Setting::Align(Align::Left)),
            over(),
            line(),
            line(),
        ];
        let of = |jobs: &[Job]| -> Vec<Vec<usize>> {
            let elements = elements(jobs, &LabelStyle::default_for_tests());
            let indices = |element: &Element<'_>| {
                let above = element.joined.iter().map(|(_, command)| command.index);
                std::iter::once(element.base.index).chain(above).collect()
            };
            elements.iter().map(indices).collect()
        };
        assert_eq!(of(&jobs), [vec![0], vec![1, 4, 7], vec![8]]);
        // --overlay without an element before or after it
        assert_eq!(of(&[over(), line(), over()]), [vec![1]]);
    }

    /// Whether the code at the job `index` has a neighbour before and after it.
    fn around(jobs: &[Job], index: usize, sides: bool) -> (bool, bool) {
        let elements = elements(jobs, &LabelStyle::default_for_tests());
        let at = elements.iter().position(|element| {
            let mut above = element.joined.iter();
            element.base.index == index || above.any(|(_, command)| command.index == index)
        });
        let found = neighbours(&elements, at.unwrap(), sides);
        (found.before, found.after)
    }

    fn code() -> Job {
        Job::QrCode("x".into())
    }

    fn pad() -> Job {
        Job::Pad(Length::Px(5))
    }

    #[test]
    fn q_88_neighbours() {
        let jobs = [code(), pad(), code(), Job::Cutmark];
        assert_eq!(around(&jobs, 0, false), (false, false));
        assert_eq!(around(&jobs, 2, false), (false, true));
        assert_eq!(around(&[Job::Cutmark, code()], 1, false), (true, false));
        let align = |align| Job::Setting(Setting::Align(align));
        let text = Job::Text(vec!["y".into()].into());
        let aligned = [code(), align(Align::Center), text, align(Align::Right)];
        assert_eq!(around(&aligned, 0, false), (false, true));
        assert_eq!(
            around(&[align(Align::Right), code()], 1, false),
            (false, false)
        );
    }

    /// Black padding is a neighbour, white padding is not (Q-88).
    #[test]
    fn fr_out_07_black_padding_is_a_neighbour() {
        let invert = |on| Job::Setting(Setting::Invert(on));
        assert_eq!(
            around(&[invert(true), pad(), code(), pad()], 2, false),
            (true, true)
        );
        let before = [invert(true), pad(), invert(false), code(), pad()];
        assert_eq!(around(&before, 3, false), (true, false));
        // `invert` of the configuration file
        let style = LabelStyle::default_for_tests().with([Setting::Invert(true)]);
        let jobs = [pad(), code()];
        assert!(neighbours(&elements(&jobs, &style), 1, false).before);
    }

    /// The line of a frame is a neighbour where the frame starts and ends.
    #[test]
    fn fr_out_09_the_line_of_a_frame_is_a_neighbour() {
        let frame = || Job::Setting(Setting::Frame(None));
        assert_eq!(around(&[code()], 0, true), (true, true));
        assert_eq!(around(&[pad(), code(), pad()], 1, true), (false, false));
        assert_eq!(
            around(&[pad(), frame(), code(), frame(), pad()], 2, true),
            (true, true)
        );
        // without lines at the sides
        assert_eq!(
            around(&[pad(), frame(), code(), frame(), pad()], 2, false),
            (false, false)
        );
        // an option inside of an overlay ends the frame behind it, as one after the overlay
        let over = || Job::Overlay(Overlay::Black);
        let inside = [frame(), pad(), code(), over(), frame(), pad(), pad()];
        let behind = [frame(), pad(), code(), over(), pad(), frame(), pad()];
        for jobs in [inside, behind] {
            assert_eq!(around(&jobs, 2, true), (true, true));
            assert_eq!(around(&jobs, 2, false), (false, false));
        }
    }
}
