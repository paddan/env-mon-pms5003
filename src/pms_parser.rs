const PMS_FRAME_SIZE: usize = 32;
const PMS_START_1: u8 = 0x42;
const PMS_START_2: u8 = 0x4D;
const PMS_EXPECTED_PAYLOAD_LEN: u16 = 28;

// Keep full PMS frame fields parsed even if UI currently shows only ATM PM values.
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub struct Pms5003Reading {
    pub pm1_0_cf1: u16,
    pub pm2_5_cf1: u16,
    pub pm10_cf1: u16,
    pub pm1_0_atm: u16,
    pub pm2_5_atm: u16,
    pub pm10_atm: u16,
    /// PM2.5 to show and average: humidity compensated once `compensate` has run.
    pub pm2_5: u16,
    pub particles_0_3um: u16,
    pub particles_0_5um: u16,
    pub particles_1_0um: u16,
    pub particles_2_5um: u16,
    pub particles_5_0um: u16,
    pub particles_10um: u16,
}

#[derive(Default)]
pub struct PmsParser {
    frame: [u8; PMS_FRAME_SIZE],
    frame_index: usize,
}

impl PmsParser {
    pub const fn new() -> Self {
        Self {
            frame: [0; PMS_FRAME_SIZE],
            frame_index: 0,
        }
    }

    pub fn process_chunk(&mut self, chunk: &[u8], mut emit: impl FnMut(Pms5003Reading)) -> u32 {
        let mut rejected = 0;
        for &byte in chunk {
            self.frame[self.frame_index] = byte;
            self.frame_index += 1;
            let n = self.frame_index;
            if self.frame[0] != PMS_START_1 || (n >= 2 && self.frame[1] != PMS_START_2) {
                self.frame_index = usize::from(byte == PMS_START_1);
                continue;
            }
            if n == 4 && read_u16_be(&self.frame, 2) != PMS_EXPECTED_PAYLOAD_LEN {
                self.resync();
                rejected += 1;
            } else if n == PMS_FRAME_SIZE {
                if let Some(reading) = Pms5003Reading::from_frame(&self.frame) {
                    self.frame_index = 0;
                    emit(reading);
                } else {
                    self.resync();
                    rejected += 1;
                }
            }
        }
        rejected
    }

    fn resync(&mut self) {
        let n = self.frame_index;
        let header = [PMS_START_1, PMS_START_2, 0, 28];
        let offset = (1..n)
            .find(|&i| {
                let len = (n - i).min(header.len());
                self.frame[i..i + len] == header[..len]
            })
            .unwrap_or(n);
        self.frame.copy_within(offset..n, 0);
        self.frame_index = n - offset;
    }
}

impl Pms5003Reading {
    /// US EPA correction for Plantower sensors (Barkjohn et al. 2021):
    /// `0.524 * CF1 - 0.0862 * RH + 5.75`, never below zero. It covers PM2.5
    /// only. The sensor's ATM value is kept without a humidity reading, and when
    /// CF1 is zero, since the constant would otherwise show about 3 in clean air.
    pub fn compensate(&mut self, humidity_pct_x10: Option<u16>) {
        let humidity = humidity_pct_x10.filter(|_| self.pm2_5_cf1 > 0);
        self.pm2_5 = humidity.map_or(self.pm2_5_atm, |rh| {
            // Scaled by 100 000 to keep every coefficient whole.
            let scaled = 52_400 * i64::from(self.pm2_5_cf1) - 862 * i64::from(rh) + 575_000;
            ((scaled.max(0) + 50_000) / 100_000) as u16
        });
    }

    fn from_frame(frame: &[u8; PMS_FRAME_SIZE]) -> Option<Self> {
        if frame[0] != PMS_START_1 || frame[1] != PMS_START_2 {
            return None;
        }

        if read_u16_be(frame, 2) != PMS_EXPECTED_PAYLOAD_LEN {
            return None;
        }

        let expected_checksum = read_u16_be(frame, 30);
        let calculated_checksum = frame[..30]
            .iter()
            .fold(0u16, |sum, byte| sum.wrapping_add(*byte as u16));

        if expected_checksum != calculated_checksum {
            return None;
        }

        Some(Self {
            pm1_0_cf1: read_u16_be(frame, 4),
            pm2_5_cf1: read_u16_be(frame, 6),
            pm10_cf1: read_u16_be(frame, 8),
            pm1_0_atm: read_u16_be(frame, 10),
            pm2_5_atm: read_u16_be(frame, 12),
            pm10_atm: read_u16_be(frame, 14),
            pm2_5: read_u16_be(frame, 12),
            particles_0_3um: read_u16_be(frame, 16),
            particles_0_5um: read_u16_be(frame, 18),
            particles_1_0um: read_u16_be(frame, 20),
            particles_2_5um: read_u16_be(frame, 22),
            particles_5_0um: read_u16_be(frame, 24),
            particles_10um: read_u16_be(frame, 26),
        })
    }
}

fn read_u16_be(buf: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([buf[offset], buf[offset + 1]])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(value: u8) -> [u8; 32] {
        let mut f = [0; 32];
        f[..4].copy_from_slice(&[0x42, 0x4d, 0, 28]);
        f[13] = value;
        let sum: u16 = f[..30].iter().map(|&x| x as u16).sum();
        f[30..].copy_from_slice(&sum.to_be_bytes());
        f
    }
    #[test]
    fn split_and_consecutive_frames_emit_in_order() {
        let mut parser = PmsParser::new();
        let mut data = [0; 64];
        data[..32].copy_from_slice(&frame(10));
        data[32..].copy_from_slice(&frame(30));
        for split in 0..=64 {
            let mut values = [0; 2];
            let mut i = 0;
            for part in [&data[..split], &data[split..]] {
                assert_eq!(
                    parser.process_chunk(part, |r| {
                        values[i] = r.pm2_5_atm;
                        i += 1;
                    }),
                    0
                );
            }
            assert_eq!(values, [10, 30]);
        }
    }
    #[test]
    fn invalid_length_checksum_and_truncation_resync() {
        let mut p = PmsParser::new();
        let mut bad = frame(2);
        bad[30] ^= 1;
        for part in [&[9, 0x42, 0x42, 0x4d, 0, 2][..], &bad, &bad[..18]] {
            p.process_chunk(part, |_| panic!());
        }
        let mut count = 0;
        p.process_chunk(&frame(3), |r| {
            assert_eq!(r.pm2_5_atm, 3);
            count += 1;
        });
        assert_eq!(count, 1);
    }

    fn reading(pm2_5_cf1: u16, pm2_5_atm: u16) -> Pms5003Reading {
        let mut frame = [0; PMS_FRAME_SIZE];
        frame[..4].copy_from_slice(&[PMS_START_1, PMS_START_2, 0, 28]);
        frame[6..8].copy_from_slice(&pm2_5_cf1.to_be_bytes());
        frame[12..14].copy_from_slice(&pm2_5_atm.to_be_bytes());
        let sum: u16 = frame[..30].iter().map(|&b| u16::from(b)).sum();
        frame[30..].copy_from_slice(&sum.to_be_bytes());
        Pms5003Reading::from_frame(&frame).unwrap()
    }

    #[test]
    fn humidity_compensation_follows_the_epa_formula_on_cf1() {
        // (CF1, RH in tenths of a percent, expected µg/m³)
        for (cf1, rh, expected) in [
            (1, 400, 3),
            (20, 500, 12),
            (20, 800, 9),
            (100, 500, 54),
            (1, 1000, 0),
            (u16::MAX, 0, 34346),
        ] {
            let mut r = reading(cf1, 7);
            r.compensate(Some(rh));
            assert_eq!(r.pm2_5, expected, "CF1={cf1} RH={rh}");
            assert_eq!((r.pm2_5_cf1, r.pm2_5_atm), (cf1, 7));
        }
    }

    #[test]
    fn zero_from_the_sensor_is_not_compensated() {
        for rh in [0, 276, 1000] {
            let mut r = reading(0, 0);
            r.compensate(Some(rh));
            assert_eq!(r.pm2_5, 0, "RH={rh}");
        }
    }

    #[test]
    fn missing_humidity_leaves_the_atmospheric_value() {
        let mut r = reading(30, 25);
        r.compensate(None);
        assert_eq!(r.pm2_5, 25);
    }
}
