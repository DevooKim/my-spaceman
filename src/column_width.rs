//! My Spaceman: the widths of a Scroll workspace's columns (`layout = "scroll"` with
//! `scroll_visible_columns` unset), in [`STRIP_UNIT`]s of the display's canvas width, and the
//! commands that change them (`column-width next|prev|full`, `resize grow|shrink|width`).

use crate::ResizeDirection;

/// A whole canvas width. Divisible by 1 through 6, so 1/3, 2/3 and every equal share of
/// `scroll_visible_columns` is exact.
pub const STRIP_UNIT: u32 = 3600;
/// The narrowest column: 5% of the canvas.
pub const MIN_COLUMN_WIDTH: u32 = STRIP_UNIT / 20;
/// What `resize grow` and `resize shrink` add or take: 5 points of percentage.
pub const COLUMN_WIDTH_STEP: u32 = STRIP_UNIT / 20;
/// What `column-width next` and `prev` cycle through: 1/3, 1/2 and 2/3.
pub const COLUMN_WIDTH_PRESETS: [u32; 3] = [STRIP_UNIT / 3, STRIP_UNIT / 2, STRIP_UNIT * 2 / 3];

/// A change to the focused column's width.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColumnWidthChange {
    /// `column-width next`: the next wider preset, from the widest back to the narrowest.
    Next,
    /// `column-width prev`: the next narrower preset, from the narrowest back to the widest.
    Prev,
    /// `column-width full`: the whole display, or back to the width it had before.
    Full,
    /// `resize grow` and `resize shrink`: [`COLUMN_WIDTH_STEP`] wider or narrower.
    Step(ResizeDirection),
    /// `resize width POINTS`: a cell this many units wide.
    To(u32),
}

impl ColumnWidthChange {
    /// Parses `column-width`'s argument.
    pub fn parse(argument: &str) -> Result<Self, String> {
        match argument {
            "next" => Ok(Self::Next),
            "prev" => Ok(Self::Prev),
            "full" => Ok(Self::Full),
            other => Err(format!(
                "expected column-width next|prev|full, got {other:?}"
            )),
        }
    }

    /// `column-width`'s argument; `None` for the changes other commands make.
    #[must_use]
    pub const fn as_str(self) -> Option<&'static str> {
        match self {
            Self::Next => Some("next"),
            Self::Prev => Some("prev"),
            Self::Full => Some("full"),
            Self::Step(_) | Self::To(_) => None,
        }
    }

    /// A column `width` wide after the change, and the width [`Self::Full`] goes back to.
    /// `before_full` is that width from an earlier `Full`, `default` a new column's width.
    #[must_use]
    pub fn apply(self, width: u32, before_full: Option<u32>, default: u32) -> (u32, Option<u32>) {
        let width = width.clamp(MIN_COLUMN_WIDTH, STRIP_UNIT);
        let changed = match self {
            Self::Next => COLUMN_WIDTH_PRESETS
                .into_iter()
                .find(|&preset| preset > width)
                .unwrap_or(COLUMN_WIDTH_PRESETS[0]),
            Self::Prev => COLUMN_WIDTH_PRESETS
                .into_iter()
                .rev()
                .find(|&preset| preset < width)
                .unwrap_or(COLUMN_WIDTH_PRESETS[COLUMN_WIDTH_PRESETS.len() - 1]),
            Self::Full if width < STRIP_UNIT => return (STRIP_UNIT, Some(width)),
            Self::Full => {
                let back = before_full.unwrap_or(default);
                return (
                    if back < STRIP_UNIT {
                        back
                    } else {
                        STRIP_UNIT / 2
                    },
                    None,
                );
            }
            Self::Step(ResizeDirection::Grow) => width + COLUMN_WIDTH_STEP,
            Self::Step(ResizeDirection::Shrink) => width.saturating_sub(COLUMN_WIDTH_STEP),
            Self::To(units) => units,
        };
        (changed.clamp(MIN_COLUMN_WIDTH, STRIP_UNIT), None)
    }
}

/// `fraction` (0.05 through 1.0) of a canvas width in units.
#[must_use]
pub fn units_of_fraction(fraction: f64) -> u32 {
    let units = (fraction * f64::from(STRIP_UNIT)).round();
    // The cast is in range: the value is clamped to the unit's own range first.
    units.clamp(f64::from(MIN_COLUMN_WIDTH), f64::from(STRIP_UNIT)) as u32
}

/// `units` as a fraction of the canvas width, to four decimal places as config writes it: enough
/// that 1/3 and 2/3 read back as the same units.
#[must_use]
pub fn fraction_of_units(units: u32) -> f64 {
    (f64::from(units) * 10_000.0 / f64::from(STRIP_UNIT)).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const THIRD: u32 = STRIP_UNIT / 3;
    const HALF: u32 = STRIP_UNIT / 2;
    const TWO_THIRDS: u32 = STRIP_UNIT * 2 / 3;

    #[test]
    fn presets_cycle_each_way_and_a_width_between_goes_to_the_next_in_that_direction() {
        let next = |width| ColumnWidthChange::Next.apply(width, None, HALF).0;
        let prev = |width| ColumnWidthChange::Prev.apply(width, None, HALF).0;
        assert_eq!(
            [next(THIRD), next(HALF), next(TWO_THIRDS)],
            [HALF, TWO_THIRDS, THIRD]
        );
        assert_eq!(
            [prev(THIRD), prev(HALF), prev(TWO_THIRDS)],
            [TWO_THIRDS, THIRD, HALF]
        );
        assert_eq!((next(1500), prev(1500)), (HALF, THIRD));
        assert_eq!((next(STRIP_UNIT), prev(STRIP_UNIT)), (THIRD, TWO_THIRDS));
        assert_eq!(
            (next(MIN_COLUMN_WIDTH), prev(MIN_COLUMN_WIDTH)),
            (THIRD, TWO_THIRDS)
        );
    }

    #[test]
    fn full_toggles_back_to_the_width_before() {
        let full = ColumnWidthChange::Full;
        assert_eq!(full.apply(THIRD, None, HALF), (STRIP_UNIT, Some(THIRD)));
        assert_eq!(full.apply(STRIP_UNIT, Some(THIRD), HALF), (THIRD, None));
        // Full with nothing to go back to: the default, or half when the default is full.
        assert_eq!(full.apply(STRIP_UNIT, None, TWO_THIRDS), (TWO_THIRDS, None));
        assert_eq!(full.apply(STRIP_UNIT, None, STRIP_UNIT), (HALF, None));
    }

    #[test]
    fn steps_move_five_points_and_stop_at_the_ends() {
        let grow = ColumnWidthChange::Step(ResizeDirection::Grow);
        let shrink = ColumnWidthChange::Step(ResizeDirection::Shrink);
        assert_eq!(grow.apply(HALF, None, HALF).0, 1980);
        assert_eq!(shrink.apply(HALF, None, HALF).0, 1620);
        assert_eq!(grow.apply(3500, None, HALF).0, STRIP_UNIT);
        assert_eq!(
            shrink.apply(MIN_COLUMN_WIDTH, None, HALF).0,
            MIN_COLUMN_WIDTH
        );
        assert_eq!(
            ColumnWidthChange::To(9).apply(HALF, None, HALF).0,
            MIN_COLUMN_WIDTH
        );
    }

    #[test]
    fn fractions_convert_both_ways() {
        assert_eq!(units_of_fraction(0.5), HALF);
        assert_eq!(units_of_fraction(0.05), MIN_COLUMN_WIDTH);
        assert_eq!(units_of_fraction(1.0), STRIP_UNIT);
        assert!((fraction_of_units(TWO_THIRDS) - 0.6667).abs() < f64::EPSILON);
        for units in [THIRD, HALF, TWO_THIRDS, MIN_COLUMN_WIDTH, STRIP_UNIT] {
            assert_eq!(units_of_fraction(fraction_of_units(units)), units);
        }
    }
}
