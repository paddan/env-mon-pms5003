pub const PMS_WAKE_CMD: [u8; 7] = [0x42, 0x4D, 0xE4, 0x00, 0x01, 0x01, 0x74];
pub const PMS_ACTIVE_MODE_CMD: [u8; 7] = [0x42, 0x4D, 0xE1, 0x00, 0x01, 0x01, 0x71];

/// At most one command per main-loop iteration, including retries.
#[derive(Default)]
pub struct Startup {
    index: usize,
    attempts: u8,
    due_ms: u64,
}

const COMMANDS: [[u8; 7]; 2] = [PMS_WAKE_CMD, PMS_ACTIVE_MODE_CMD];

impl Startup {
    pub fn finished(&self) -> bool {
        self.index == COMMANDS.len()
    }

    pub fn due(&self, now_ms: u64) -> Option<&'static [u8; 7]> {
        COMMANDS.get(self.index).filter(|_| now_ms >= self.due_ms)
    }

    /// Schedule from the end of the UART transfer. Even if wake fails,
    /// try active mode in case the sensor was already awake.
    pub fn record(&mut self, now_ms: u64, success: bool) {
        if self.finished() {
            return;
        }
        self.attempts += 1;
        if success || self.attempts == 3 {
            self.index += 1;
            self.attempts = 0;
            self.due_ms = now_ms + 1500;
        } else {
            self.due_ms = now_ms + 100;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wake_wait_allows_polling_until_active_mode_is_due() {
        let mut startup = Startup::default();
        assert_eq!(startup.due(10), Some(&PMS_WAKE_CMD));
        startup.record(20, true);
        for now in 20..1520 {
            assert_eq!(startup.due(now), None);
        }
        assert_eq!(startup.due(1520), Some(&PMS_ACTIVE_MODE_CMD));
        startup.record(1530, true);
        assert!(startup.finished());
        assert_eq!(startup.due(90000), None);
    }
    #[test]
    fn retries_are_spaced_and_bounded_for_both_commands() {
        let mut startup = Startup::default();
        for (start, command) in [(0, PMS_WAKE_CMD), (1700, PMS_ACTIVE_MODE_CMD)] {
            for now in [start, start + 100, start + 200] {
                assert_eq!(startup.due(now), Some(&command));
                startup.record(now, false);
                assert_eq!(startup.due(now + 99), None);
            }
        }
        assert!(startup.finished());
    }
}
