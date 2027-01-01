//! Tones of meaning: what success, a warning and a failure are drawn in.
//!
//! Whatever tells one of the three asks here for its colours, and gives the
//! ground it stands on: a notice, a destructive action's words, a message that
//! could not be set. So there are not two reds.
//!
//! **No tone is invented.** Each meaning has a short list of tones that the
//! theme has already ([`InTheme`]): the theme's own for that meaning, and
//! after it those the theme's palette has in its place. [`Meaning::tones`]
//! takes the first that reads on the ground ([`READS`]). COSMIC's own tones
//! do on every ground of the household's, so another is taken only under a
//! theme whose own colour is lost on the ground: a dark red that a person chose,
//! on a dark page.
//!
//! **The contrast chooses and refuses nothing.** Where no tone of the list reads,
//! the one that reads best is drawn.
//!
//! A meaning is never told by its colour alone. What shows it has a sign and
//! words beside, which are the widgets' part.

use crate::apca::apca;
use crate::color::Srgb;
use crate::tones::over;

/// What something says of how it went, or may go
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Meaning {
    /// It is done, and well
    Success,
    /// It may go wrong, or needs a look
    Warning,
    /// It went wrong; and the words of an action that cannot be undone
    Failure,
}

impl Meaning {
    pub const ALL: [Self; 3] = [Self::Success, Self::Warning, Self::Failure];

    /// Its tones on `ground`, which is opaque: what shows behind it
    pub fn tones(self, ground: Srgb, theme: &ThemeColours) -> Tones {
        let InTheme { own, others } = match self {
            Self::Success => theme.success,
            Self::Warning => theme.warning,
            Self::Failure => theme.failure,
        };
        let filled = |tone: Srgb| over(tone.with_alpha(FILL), ground.into()).rgb();
        // The words stand on the ground itself or on the fill
        let contrast = |tone: Srgb| {
            let on = |ground| apca(tone, ground).abs();
            on(ground).min(on(filled(tone)))
        };
        let best = others.into_iter().fold(own, |best, tone| {
            let is_better = contrast(best) < READS && contrast(tone) > contrast(best);
            if is_better { tone } else { best }
        });
        Tones {
            text: best,
            icon: best,
            contour: best,
            fill: filled(best),
        }
    }
}

/// The colours of one meaning on one ground, all opaque
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tones {
    pub text: Srgb,
    pub icon: Srgb,
    /// The line round what has the meaning
    pub contour: Srgb,
    /// What fills it: the ground with a little of the meaning's colour. The
    /// text and the icon read on it as they do on the ground
    pub fill: Srgb,
}

/// The tones that a theme has for each meaning
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeColours {
    pub success: InTheme,
    pub warning: InTheme,
    pub failure: InTheme,
}

/// The tones a theme has for one meaning
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InTheme {
    /// The theme's own colour for it
    pub own: Srgb,
    /// What the theme's palette has in its place, in the order they are tried
    pub others: [Srgb; 2],
}

/// The contrast (APCA's Lc) from which a tone of meaning reads: what APCA asks
/// at the least of short words and of an icon with some detail. More would
/// turn COSMIC's own tones away on some of the household's grounds and not on
/// others, and one meaning would have two colours in one window
pub const READS: f64 = 45.0;

/// How much of the meaning's colour is in its fill, as the design's notices
/// are drawn
const FILL: f32 = 0.10;

/// The tone of a [`Share`] of a whole: accent below 75 %, warning from 75 %,
/// failure from 95 %.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShareTone {
    /// Below [`Self::WARNING_FROM`] %: drawn in the theme's accent tone.
    Accent,
    /// From [`Self::WARNING_FROM`] % up to [`Self::FAILURE_FROM`] %: warning.
    Warning,
    /// From [`Self::FAILURE_FROM`] % up: failure.
    Failure,
}

impl ShareTone {
    /// Whole-percent threshold from which a share carries [`Meaning::Warning`].
    pub const WARNING_FROM: u8 = 75;
    /// Whole-percent threshold from which a share carries [`Meaning::Failure`].
    pub const FAILURE_FROM: u8 = 95;

    /// The [`Meaning`] for this tone, or `None` when the theme's accent holds.
    pub const fn meaning(self) -> Option<Meaning> {
        match self {
            Self::Accent => None,
            Self::Warning => Some(Meaning::Warning),
            Self::Failure => Some(Meaning::Failure),
        }
    }
}

/// A share of a whole in `0.0..=1.0`, for gauges and limits.
///
/// [`Share::of`] refuses a zero or negative total, a negative amount or any
/// non-finite number, and stops at the whole (`1.0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share(f64);

impl Share {
    /// The share `used` of `total`, clamped to `1.0`. Returns `None` when
    /// `total <= 0.0`, `used < 0.0`, or either number is not finite.
    pub fn of(used: f64, total: f64) -> Option<Self> {
        if !used.is_finite() || !total.is_finite() || total <= 0.0 || used < 0.0 {
            return None;
        }
        if used == 0.0 {
            return Some(Self(0.0));
        }
        // Even when division underflows, a positive amount needs a visible mark.
        Some(Self((used / total).clamp(0.0_f64.next_up(), 1.0)))
    }

    /// The fraction of the whole, in `0.0..=1.0`.
    pub const fn fraction(self) -> f64 {
        self.0
    }

    /// The whole percentage, in `0..=100`: `0` only when nothing is used and
    /// `100` only when all is used (`0.4 %` says `1`, `99.6 %` says `99`).
    pub fn percent(self) -> u8 {
        if self.0 <= 0.0 {
            0
        } else if self.0 >= 1.0 {
            100
        } else {
            (self.0 * 100.0).round().clamp(1.0, 99.0) as u8
        }
    }

    /// Formatted as a number with a space before the sign: `"62 %"`.
    pub fn label(self) -> String {
        format!("{} %", self.percent())
    }

    /// The tone for this share: accent below 75 %, warning from 75 %, failure
    /// from 95 %.
    pub fn tone(self) -> ShareTone {
        let percent = self.percent();
        if percent >= ShareTone::FAILURE_FROM {
            ShareTone::Failure
        } else if percent >= ShareTone::WARNING_FROM {
            ShareTone::Warning
        } else {
            ShareTone::Accent
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roles::{FixedRole, Mode};

    /// COSMIC's palettes: the theme's own tone, then the others
    fn cosmic(mode: Mode) -> ThemeColours {
        let tones = |own, other| InTheme {
            own: Srgb::hex(own),
            others: [Srgb::hex(own), Srgb::hex(other)],
        };
        match mode {
            Mode::Light => ThemeColours {
                success: tones(0x00572c, 0x185529),
                warning: tones(0x792c00, 0x624000),
                failure: tones(0x890418, 0x78292e),
            },
            Mode::Dark => ThemeColours {
                success: tones(0x5edb8c, 0x92cf9c),
                warning: tones(0xffa37d, 0xffad00),
                failure: tones(0xffa09a, 0xfda1a0),
            },
        }
    }

    /// Every ground there is: the surfaces, and what is chosen on them
    fn grounds(mode: Mode) -> [Srgb; 4] {
        [
            FixedRole::Light,
            FixedRole::Lightish,
            FixedRole::Lightest,
            FixedRole::Mid,
        ]
        .map(|role| role.tone(mode))
    }

    #[test]
    fn every_meaning_reads_on_every_ground_whatever_the_theme_says() {
        for mode in [Mode::Light, Mode::Dark] {
            let cosmic = cosmic(mode);
            // A person's own colours, which are lost on some ground
            let lost = |tones: InTheme| InTheme {
                own: FixedRole::Mid.tone(mode),
                ..tones
            };
            let chosen = ThemeColours {
                success: lost(cosmic.success),
                warning: lost(cosmic.warning),
                failure: lost(cosmic.failure),
            };
            for (theme, is_cosmics) in [(cosmic, true), (chosen, false)] {
                for (meaning, own) in Meaning::ALL.into_iter().zip([
                    theme.success.own,
                    theme.warning.own,
                    theme.failure.own,
                ]) {
                    for ground in grounds(mode) {
                        let tones = meaning.tones(ground, &theme);
                        let what = format!("{mode:?} {meaning:?} on {}", ground.to_hex());
                        for on in [ground, tones.fill] {
                            assert!(apca(tones.text, on).abs() >= READS, "{what}");
                            assert!(apca(tones.icon, on).abs() >= READS, "{what}");
                        }
                        assert!(apca(tones.contour, ground).abs() >= READS, "{what}");
                        // COSMIC's own tone stays wherever it is
                        assert_eq!(tones.text == own, is_cosmics, "{what}");
                    }
                }
            }
        }
    }

    #[test]
    fn share_of_nothing_or_non_finite_gives_none_and_stops_at_whole() {
        assert_eq!(Share::of(10.0, 0.0), None);
        assert_eq!(Share::of(0.0, 0.0), None);
        assert_eq!(Share::of(10.0, -5.0), None);
        assert_eq!(Share::of(-1.0, 10.0), None);
        assert_eq!(Share::of(f64::NAN, 100.0), None);
        assert_eq!(Share::of(10.0, f64::NAN), None);
        assert_eq!(Share::of(f64::INFINITY, 100.0), None);
        assert_eq!(Share::of(10.0, f64::INFINITY), None);
        assert_eq!(Share::of(10.0, f64::NEG_INFINITY), None);

        let zero = Share::of(0.0, 100.0).expect("zero of positive");
        assert_eq!(zero.percent(), 0);
        assert_eq!(zero.label(), "0 %");
        assert_eq!(zero.tone(), ShareTone::Accent);

        let mid = Share::of(62.0, 100.0).expect("62 percent");
        assert_eq!(mid.percent(), 62);
        assert_eq!(mid.label(), "62 %");
        assert_eq!(mid.tone(), ShareTone::Accent);

        let over = Share::of(140.0, 100.0).expect("clamps to whole");
        assert_eq!(over.fraction(), 1.0);
        assert_eq!(over.percent(), 100);
        assert_eq!(over.label(), "100 %");
        assert_eq!(over.tone(), ShareTone::Failure);

        // 0 % only when nothing is used; 100 % only when all is used.
        let tiny = Share::of(0.4, 100.0).expect("tiny share");
        assert_eq!(tiny.percent(), 1);
        assert_eq!(tiny.label(), "1 %");
        let smallest = Share::of(0.0_f64.next_up(), 2.0).expect("positive share");
        assert_eq!(smallest.percent(), 1);

        let almost_full = Share::of(99.6, 100.0).expect("almost full");
        assert_eq!(almost_full.percent(), 99);
        assert_eq!(almost_full.label(), "99 %");
        assert_eq!(almost_full.tone(), ShareTone::Failure);
    }

    #[test]
    fn share_tone_changes_at_75_and_95_percent() {
        let tone_at = |p: f64| Share::of(p, 100.0).expect("valid share").tone();
        assert_eq!(tone_at(74.0), ShareTone::Accent);
        assert_eq!(tone_at(75.0), ShareTone::Warning);
        assert_eq!(tone_at(94.0), ShareTone::Warning);
        assert_eq!(tone_at(95.0), ShareTone::Failure);
        assert_eq!(ShareTone::Accent.meaning(), None);
        assert_eq!(ShareTone::Warning.meaning(), Some(Meaning::Warning));
        assert_eq!(ShareTone::Failure.meaning(), Some(Meaning::Failure));
    }
}
