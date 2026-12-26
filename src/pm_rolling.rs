const WINDOW: usize = 1440;
/// Chart resolution: 72 bars of 20 minutes cover 24 hours.
pub const CHART_BINS: usize = 72;
const CHART_BIN_MINUTES: u64 = (WINDOW / CHART_BINS) as u64;
pub type Chart = [Option<u16>; CHART_BINS];
type Sample = [u16; 3];

pub struct PmAtmAverages {
    pub pm1_0: u16,
    pub pm2_5: u16,
    pub pm10: u16,
    pub minutes: u16,
}

pub struct Pm24hRollingAverage {
    slots: [Sample; WINDOW],
    valid: [u32; WINDOW / 32],
    minute: u64,
    count: u16,
    total: [u32; 3],
    partial: [u64; 3],
    samples: u64,
}

impl Default for Pm24hRollingAverage {
    fn default() -> Self {
        Self {
            slots: [[0; 3]; WINDOW],
            valid: [0; WINDOW / 32],
            minute: 0,
            count: 0,
            total: [0; 3],
            partial: [0; 3],
            samples: 0,
        }
    }
}

impl Pm24hRollingAverage {
    // The current minute occupies one slot. Missing minutes have no weight.
    fn remove(&mut self, i: usize) {
        let bit = 1 << (i % 32);
        if self.valid[i / 32] & bit != 0 {
            self.valid[i / 32] &= !bit;
            self.count -= 1;
            for (sum, value) in self.total.iter_mut().zip(self.slots[i]) {
                *sum -= value as u32;
            }
        }
    }

    pub fn update(&mut self, pm1: u16, pm25: u16, pm10: u16, minute: u64) -> PmAtmAverages {
        if minute != self.minute {
            if minute.wrapping_sub(self.minute) >= WINDOW as u64 {
                self.valid.fill(0);
                self.total = [0; 3];
                self.count = 0;
            } else {
                for m in self.minute + 1..=minute {
                    self.remove((m % WINDOW as u64) as usize);
                }
            }
            self.partial = [0; 3];
            self.samples = 0;
            self.minute = minute;
        }
        let i = (minute % WINDOW as u64) as usize;
        self.remove(i);
        self.samples += 1;
        for (j, value) in [pm1, pm25, pm10].into_iter().enumerate() {
            self.partial[j] += value as u64;
            let mean = ((self.partial[j] + self.samples / 2) / self.samples) as u16;
            self.slots[i][j] = mean;
            self.total[j] += mean as u32;
        }
        self.valid[i / 32] |= 1 << (i % 32);
        self.count += 1;
        let n = self.count as u32;
        let [pm1_0, pm2_5, pm10] = self.total.map(|v| ((v + n / 2) / n) as u16);
        PmAtmAverages {
            pm1_0,
            pm2_5,
            pm10,
            minutes: self.count,
        }
    }

    /// PM2.5 means ending at minute `now`, oldest first. Bins are aligned to
    /// fixed 20-minute periods, so completed bars keep their value as they move.
    pub fn pm25_chart(&self, now: u64) -> Chart {
        let mut bins = [(0u32, 0u32); CHART_BINS];
        let newest = now / CHART_BIN_MINUTES;
        let head = (self.minute % WINDOW as u64) as usize;
        for (i, slot) in self.slots.iter().enumerate() {
            if self.valid[i / 32] & (1 << (i % 32)) == 0 {
                continue;
            }
            let age = (head + WINDOW - i) % WINDOW;
            let minute = self.minute.saturating_sub(age as u64);
            let back = newest.saturating_sub(minute / CHART_BIN_MINUTES) as usize;
            if back < CHART_BINS {
                let bin = &mut bins[CHART_BINS - 1 - back];
                bin.0 += slot[1] as u32;
                bin.1 += 1;
            }
        }
        bins.map(|(sum, n)| (n > 0).then(|| ((sum + n / 2) / n) as u16))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_gap_preserves_history_and_skips_empty_minutes() {
        let mut r = Pm24hRollingAverage::default();
        for m in 0..60 {
            r.update(1, 10, 20, m);
        }
        let a = r.update(1, 71, 20, 90);
        assert_eq!((a.minutes, a.pm2_5), (61, 11));
        let a = r.update(1, 10, 20, 1500);
        assert_eq!(a.minutes, 2);
    }
    #[test]
    fn exact_day_and_longer_gaps_expire_all_old_samples() {
        for gap in [1440, 1441, 999999] {
            let mut r = Pm24hRollingAverage::default();
            r.update(1, 2, 3, 7);
            let a = r.update(4, 5, 6, 7 + gap);
            assert_eq!((a.minutes, a.pm1_0, a.pm2_5, a.pm10), (1, 4, 5, 6));
        }
    }
    #[test]
    fn wrapped_window_includes_current_minute_once() {
        let mut r = Pm24hRollingAverage::default();
        r.update(0, 65535, 0, 0);
        for m in 1..1440 {
            r.update(0, 0, 0, m);
        }
        let a = r.update(0, 0, 0, 1440);
        assert_eq!((a.minutes, a.pm2_5), (1440, 0));
    }
    #[test]
    fn minute_means_have_equal_weight() {
        let mut r = Pm24hRollingAverage::default();
        r.update(0, 0, 0, 0);
        r.update(0, 20, 0, 0);
        assert_eq!(r.update(0, 30, 0, 1).pm2_5, 20);
    }
    #[test]
    fn chart_bins_follow_time_and_expire_without_new_samples() {
        let mut r = Pm24hRollingAverage::default();
        assert!(r.pm25_chart(5).iter().all(Option::is_none));
        for m in 2000..2020 {
            r.update(0, 10, 0, m);
        }
        r.update(0, 40, 0, 2045);
        let c = r.pm25_chart(2045);
        assert_eq!(&c[CHART_BINS - 3..], &[Some(10), None, Some(40)]);
        assert_eq!(c.iter().flatten().count(), 2);
        let c = r.pm25_chart(2045 + 60);
        assert_eq!(c[CHART_BINS - 4], Some(40));
        assert!(r.pm25_chart(2045 + 1440).iter().all(Option::is_none));
    }
}
