//! Solar time-of-day phases and synodic lunar phases for the greeting icon (issue #15).
//! Pure calculation with zero external API calls.
use crate::date::{minutes, Date};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolarPhase {
    Sunrise,
    Morning,
    Noon,
    Afternoon,
    Sunset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoonPhase {
    New,
    WaxingCrescent,
    FirstQuarter,
    WaxingGibbous,
    Full,
    WaningGibbous,
    LastQuarter,
    WaningCrescent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyIcon {
    Sun(SolarPhase),
    Moon(MoonPhase),
}

/// Mean synodic month in days (new moon to new moon).
const SYNODIC_DAYS: f64 = 29.530_588_853;
/// Known new moon epoch: 2000-01-06 18:14 UTC, expressed as days since 1970-01-01.
const NEW_MOON_EPOCH_DAYS: f64 = 10_962.759_722;

/// Fractional lunar phase in `[0.0, 1.0)` where `0.0` is new moon and `0.5` is full moon.
pub fn lunar_fraction(secs: i64) -> f64 {
    let days = secs as f64 / 86_400.0;
    (days - NEW_MOON_EPOCH_DAYS).rem_euclid(SYNODIC_DAYS) / SYNODIC_DAYS
}

/// Maps fractional lunar phase `[0.0, 1.0)` to one of 8 named moon phases.
pub fn moon_phase(secs: i64) -> MoonPhase {
    match (lunar_fraction(secs) * 8.0 + 0.5).floor() as usize % 8 {
        0 => MoonPhase::New,
        1 => MoonPhase::WaxingCrescent,
        2 => MoonPhase::FirstQuarter,
        3 => MoonPhase::WaxingGibbous,
        4 => MoonPhase::Full,
        5 => MoonPhase::WaningGibbous,
        6 => MoonPhase::LastQuarter,
        _ => MoonPhase::WaningCrescent,
    }
}

/// Returns the greeting sun or moon variant for local timestamp `secs`.
pub fn icon_for(secs: i64) -> SkyIcon {
    let mins = minutes(secs);
    match mins {
        300..=449 => SkyIcon::Sun(SolarPhase::Sunrise),    // 05:00 - 07:29
        450..=629 => SkyIcon::Sun(SolarPhase::Morning),    // 07:30 - 10:29
        630..=929 => SkyIcon::Sun(SolarPhase::Noon),       // 10:30 - 15:29
        930..=1049 => SkyIcon::Sun(SolarPhase::Afternoon), // 15:30 - 17:29
        1050..=1169 => SkyIcon::Sun(SolarPhase::Sunset),   // 17:30 - 19:29
        _ => SkyIcon::Moon(moon_phase(secs)),              // 19:30 - 04:59
    }
}

/// Helper for tests and UI labels.
pub fn day_secs(date: Date, hour: i64, minute: i64) -> i64 {
    date.at(hour * 60 + minute)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solar_phases_cover_the_day() {
        let d = Date::new(2026, 6, 21);
        assert_eq!(icon_for(day_secs(d, 4, 59)), SkyIcon::Moon(moon_phase(day_secs(d, 4, 59))));
        assert_eq!(icon_for(day_secs(d, 5, 0)), SkyIcon::Sun(SolarPhase::Sunrise));
        assert_eq!(icon_for(day_secs(d, 8, 0)), SkyIcon::Sun(SolarPhase::Morning));
        assert_eq!(icon_for(day_secs(d, 12, 0)), SkyIcon::Sun(SolarPhase::Noon));
        assert_eq!(icon_for(day_secs(d, 16, 0)), SkyIcon::Sun(SolarPhase::Afternoon));
        assert_eq!(icon_for(day_secs(d, 18, 30)), SkyIcon::Sun(SolarPhase::Sunset));
        assert_eq!(icon_for(day_secs(d, 19, 30)), SkyIcon::Moon(moon_phase(day_secs(d, 19, 30))));
    }

    #[test]
    fn moon_phases_cycle_through_all_eight_variants() {
        let base = (NEW_MOON_EPOCH_DAYS * 86_400.0) as i64;
        let expected = [
            MoonPhase::New,
            MoonPhase::WaxingCrescent,
            MoonPhase::FirstQuarter,
            MoonPhase::WaxingGibbous,
            MoonPhase::Full,
            MoonPhase::WaningGibbous,
            MoonPhase::LastQuarter,
            MoonPhase::WaningCrescent,
        ];
        for (i, want) in expected.into_iter().enumerate() {
            let t = base + ((i as f64 / 8.0) * SYNODIC_DAYS * 86_400.0) as i64;
            assert_eq!(moon_phase(t), want, "phase index {i}");
        }
    }
}
