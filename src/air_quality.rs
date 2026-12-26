#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum EuAqiBand {
    Good,
    Fair,
    Moderate,
    Poor,
    VeryPoor,
    ExtremelyPoor,
}

// EU thresholds for PM2.5 (µg/m³, 24 h average)
pub const EU_PM25_GOOD_MAX: u16 = 5;
pub const EU_PM25_FAIR_MAX: u16 = 15;
pub const EU_PM25_MODERATE_MAX: u16 = 50;
pub const EU_PM25_POOR_MAX: u16 = 90;
pub const EU_PM25_VERY_POOR_MAX: u16 = 140;
pub const PM25_SCALE_MAX_UGM3: u16 = 180;

// EU thresholds for PM10 (µg/m³, 24 h average) — ~2× the PM2.5 thresholds
pub const EU_PM10_GOOD_MAX: u16 = 10;
pub const EU_PM10_FAIR_MAX: u16 = 25;
pub const EU_PM10_MODERATE_MAX: u16 = 90;
pub const EU_PM10_POOR_MAX: u16 = 180;
pub const EU_PM10_VERY_POOR_MAX: u16 = 280;
pub const PM10_SCALE_MAX_UGM3: u16 = 360;

pub fn band_from_pm25(pm25: u16) -> EuAqiBand {
    if pm25 <= EU_PM25_GOOD_MAX {
        EuAqiBand::Good
    } else if pm25 <= EU_PM25_FAIR_MAX {
        EuAqiBand::Fair
    } else if pm25 <= EU_PM25_MODERATE_MAX {
        EuAqiBand::Moderate
    } else if pm25 <= EU_PM25_POOR_MAX {
        EuAqiBand::Poor
    } else if pm25 <= EU_PM25_VERY_POOR_MAX {
        EuAqiBand::VeryPoor
    } else {
        EuAqiBand::ExtremelyPoor
    }
}

pub fn band_from_pm10(pm10: u16) -> EuAqiBand {
    if pm10 <= EU_PM10_GOOD_MAX {
        EuAqiBand::Good
    } else if pm10 <= EU_PM10_FAIR_MAX {
        EuAqiBand::Fair
    } else if pm10 <= EU_PM10_MODERATE_MAX {
        EuAqiBand::Moderate
    } else if pm10 <= EU_PM10_POOR_MAX {
        EuAqiBand::Poor
    } else if pm10 <= EU_PM10_VERY_POOR_MAX {
        EuAqiBand::VeryPoor
    } else {
        EuAqiBand::ExtremelyPoor
    }
}

/// Midpoint of each band on the PM2.5 scale, standing in for PM10 when PM10 is
/// the driving metric.
fn band_pm25_midpoint(band: EuAqiBand) -> u16 {
    match band {
        EuAqiBand::Good => 2,
        EuAqiBand::Fair => 10,
        EuAqiBand::Moderate => 32,
        EuAqiBand::Poor => 70,
        EuAqiBand::VeryPoor => 115,
        EuAqiBand::ExtremelyPoor => 160,
    }
}

/// Returns a PM2.5-equivalent value for the MQTT label, reflecting the worse of
/// PM2.5 and PM10 each assessed against their own EU thresholds.
/// When PM2.5 drives the band the raw PM2.5 value is returned. When
/// PM10 drives the band a representative PM2.5 midpoint for that band is
/// returned instead.
pub fn aqi_pm25_equiv(pm2_5: u16, pm10: u16) -> u16 {
    let band_25 = band_from_pm25(pm2_5);
    let band_10 = band_from_pm10(pm10);
    if band_10 > band_25 {
        band_pm25_midpoint(band_10)
    } else {
        pm2_5
    }
}

pub fn level_text_sv(pm25: Option<u16>) -> &'static str {
    match pm25.map(band_from_pm25) {
        Some(EuAqiBand::Good) => "GOD LUFTKVALITET",
        Some(EuAqiBand::Fair) => "GANSKA GOD LUFTKVALITET",
        Some(EuAqiBand::Moderate) => "MÅTTLIGT GOD LUFTKVALITET",
        Some(EuAqiBand::Poor) => "DÅLIG LUFTKVALITET",
        Some(EuAqiBand::VeryPoor) => "MYCKET DÅLIG LUFTKVALITET",
        Some(EuAqiBand::ExtremelyPoor) => "EXTREMT DÅLIG LUFTKVALITET",
        None => "INGEN DATA",
    }
}

/// Short label for the display, where the context is already clear.
pub fn band_text_sv(band: EuAqiBand) -> &'static str {
    match band {
        EuAqiBand::Good => "GOD",
        EuAqiBand::Fair => "GANSKA GOD",
        EuAqiBand::Moderate => "MÅTTLIGT GOD",
        EuAqiBand::Poor => "DÅLIG",
        EuAqiBand::VeryPoor => "MYCKET DÅLIG",
        EuAqiBand::ExtremelyPoor => "EXTREMT DÅLIG",
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Pollutant {
    Pm25,
    Pm10,
}

/// The 24 h average that determines the overall band. PM2.5 wins ties.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct AqiReading {
    pub pollutant: Pollutant,
    pub value: u16,
    pub band: EuAqiBand,
}

/// Marker steps per band on the gauge, where all six bands are equally wide.
pub const SCALE_STEPS_PER_BAND: u16 = 100;

impl AqiReading {
    pub fn from_averages(pm2_5: u16, pm10: u16) -> Self {
        let band_25 = band_from_pm25(pm2_5);
        let band_10 = band_from_pm10(pm10);
        if band_10 > band_25 {
            Self {
                pollutant: Pollutant::Pm10,
                value: pm10,
                band: band_10,
            }
        } else {
            Self {
                pollutant: Pollutant::Pm25,
                value: pm2_5,
                band: band_25,
            }
        }
    }

    /// Position on the gauge, linear within the band. Always strictly inside it.
    pub fn scale_position(&self) -> u16 {
        // The outer end is where the marker stops, not an EU threshold.
        let limits = match self.pollutant {
            Pollutant::Pm25 => [
                0,
                EU_PM25_GOOD_MAX,
                EU_PM25_FAIR_MAX,
                EU_PM25_MODERATE_MAX,
                EU_PM25_POOR_MAX,
                EU_PM25_VERY_POOR_MAX,
                PM25_SCALE_MAX_UGM3,
            ],
            Pollutant::Pm10 => [
                0,
                EU_PM10_GOOD_MAX,
                EU_PM10_FAIR_MAX,
                EU_PM10_MODERATE_MAX,
                EU_PM10_POOR_MAX,
                EU_PM10_VERY_POOR_MAX,
                PM10_SCALE_MAX_UGM3,
            ],
        };
        let i = self.band as usize;
        let (low, high) = (limits[i] as u32, limits[i + 1] as u32);
        let steps = SCALE_STEPS_PER_BAND as u32;
        // Whole values sit half a unit below their upper edge.
        let within = (2 * (self.value as u32).min(high)).saturating_sub(2 * low + 1) * steps
            / (2 * (high - low));
        (i as u32 * steps + within.clamp(1, steps - 1)) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worst_band_wins_at_every_boundary() {
        for (a, b) in [(5, 10), (15, 25), (50, 90), (90, 180), (140, 280)] {
            assert!(band_from_pm25(a) == band_from_pm10(b));
            assert!(band_from_pm25(a + 1) > band_from_pm25(a));
            assert!(band_from_pm10(b + 1) > band_from_pm10(b));
            assert!(band_from_pm25(aqi_pm25_equiv(a, b + 1)) == band_from_pm10(b + 1));
            assert_eq!(aqi_pm25_equiv(a + 1, b), a + 1);
        }
    }
    #[test]
    fn scale_position_is_monotonic_and_stays_inside_the_band() {
        for pm10_drives in [false, true] {
            let mut previous = 0;
            for v in 0..500 {
                let r = if pm10_drives {
                    AqiReading::from_averages(0, v)
                } else {
                    AqiReading::from_averages(v, 0)
                };
                let p = r.scale_position();
                assert!(p >= previous);
                assert_eq!(p / SCALE_STEPS_PER_BAND, r.band as u16);
                previous = p;
            }
        }
    }
    #[test]
    fn reading_reports_the_pollutant_that_sets_the_band() {
        let r = AqiReading::from_averages(12, 60);
        assert_eq!((r.pollutant, r.value), (Pollutant::Pm10, 60));
        assert_eq!(r.band, EuAqiBand::Moderate);
        assert_eq!(AqiReading::from_averages(12, 20).pollutant, Pollutant::Pm25);
    }
}
