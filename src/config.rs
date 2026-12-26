//! Network settings stored on the board, outside the firmware image.
//!
//! `scripts/configure-wifi.py` writes one record to the `nvs` partition, which
//! `espflash flash` leaves alone, so the settings survive firmware updates.
//! The layout is the magic, a little-endian payload length and CRC-32, then the
//! payload: length-prefixed UTF-8 fields in the order of [`NetworkConfig`].
use core::net::Ipv4Addr;

/// Start of the `nvs` partition in the default espflash partition table.
pub const FLASH_OFFSET: u32 = 0x9000;
pub const RECORD_SIZE: usize = 1024;
const MAGIC: &[u8] = b"EMC1";
const HEADER: usize = 10;

#[derive(Copy, Clone)]
pub struct NetworkConfig<'a> {
    pub ssid: &'a str,
    pub wifi_password: &'a str,
    pub broker: Ipv4Addr,
    pub port: u16,
    /// MQTT user and password. `None` connects anonymously.
    pub login: Option<(&'a str, &'a str)>,
    pub monitor_name: &'a str,
}

impl<'a> NetworkConfig<'a> {
    /// Returns `None` for erased flash, a damaged record or invalid settings.
    pub fn parse(record: &'a [u8]) -> Option<Self> {
        let header = record.get(..HEADER)?;
        if &header[..4] != MAGIC {
            return None;
        }
        let len = u16::from_le_bytes([header[4], header[5]]) as usize;
        let crc = u32::from_le_bytes([header[6], header[7], header[8], header[9]]);
        let mut rest = record.get(HEADER..HEADER + len)?;
        if crc32(rest) != crc {
            return None;
        }
        let mut field = || {
            let (&n, tail) = rest.split_first()?;
            let (text, tail) = tail.split_at_checked(n as usize)?;
            rest = tail;
            core::str::from_utf8(text).ok()
        };
        let ssid = field().filter(|s| (1..=32).contains(&s.len()))?;
        let wifi_password = field().filter(|s| (8..=63).contains(&s.len()))?;
        let broker = field()?.parse().ok()?;
        let port = field()?.parse().ok().filter(|p| *p != 0)?;
        let user = field()?;
        let password = field()?;
        let monitor_name = field().filter(|name| valid_name(name))?;
        Some(Self {
            ssid,
            wifi_password,
            broker,
            port,
            login: (!user.is_empty()).then_some((user, password)),
            monitor_name,
        })
    }
}

// The name goes into JSON without escaping.
fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.len() <= 64
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '\\'))
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, byte| {
        (0..8).fold(crc ^ *byte as u32, |crc, _| {
            (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    fn record(fields: [&str; 7]) -> Vec<u8> {
        let mut payload = Vec::new();
        for f in fields {
            payload.push(f.len() as u8);
            payload.extend(f.as_bytes());
        }
        let mut out = MAGIC.to_vec();
        out.extend((payload.len() as u16).to_le_bytes());
        out.extend(crc32(&payload).to_le_bytes());
        out.extend(payload);
        out.resize(RECORD_SIZE, 0xff);
        out
    }
    const FIELDS: [&str; 7] = [
        "Nät 2,4",
        "hemligt$\"x",
        "192.0.2.7",
        "1883",
        "envmon",
        "pw",
        "Förrådet",
    ];

    #[test]
    fn crc_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
    #[test]
    fn stored_settings_are_read_back() {
        let r = record(FIELDS);
        let c = NetworkConfig::parse(&r).unwrap();
        assert_eq!((c.ssid, c.wifi_password), ("Nät 2,4", "hemligt$\"x"));
        assert_eq!((c.broker, c.port), (Ipv4Addr::new(192, 0, 2, 7), 1883));
        assert_eq!(c.login, Some(("envmon", "pw")));
        assert_eq!(c.monitor_name, "Förrådet");
        let mut anonymous = FIELDS;
        anonymous[4] = "";
        anonymous[5] = "";
        assert_eq!(
            NetworkConfig::parse(&record(anonymous)).unwrap().login,
            None
        );
    }
    #[test]
    fn missing_damaged_or_invalid_settings_are_rejected() {
        assert!(NetworkConfig::parse(&[0xff; RECORD_SIZE]).is_none());
        assert!(NetworkConfig::parse(&[]).is_none());
        let mut damaged = record(FIELDS);
        damaged[HEADER + 3] ^= 1;
        assert!(NetworkConfig::parse(&damaged).is_none());
        for (i, bad) in [
            (0, ""),
            (1, "kort"),
            (2, "mqtt.local"),
            (3, "0"),
            (6, "a\"b"),
        ] {
            let mut fields = FIELDS;
            fields[i] = bad;
            assert!(NetworkConfig::parse(&record(fields)).is_none(), "{bad}");
        }
    }
}
