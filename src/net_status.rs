//! Wi-Fi and MQTT state as shown on the display and in the log.
use core::{fmt::Write, net::Ipv4Addr};
use heapless::String;

/// Longest text is a 32-byte network name with a prefix.
pub type StatusText = String<48>;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum WifiState {
    NoSettings,
    RadioError,
    Connecting,
    /// Last attempt failed with this ESP-IDF reason code. Retries continue.
    Failed(u8),
    Connected,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum MqttState {
    Waiting,
    Connecting,
    Connected,
    NoReply,
    /// The broker's CONNACK return code.
    Refused(u8),
    Lost,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct NetStatus {
    pub wifi: WifiState,
    /// Signal strength in dBm while connected.
    pub rssi: Option<i8>,
    pub address: Option<Ipv4Addr>,
    pub mqtt: MqttState,
}

impl NetStatus {
    pub const fn new(wifi: WifiState) -> Self {
        Self {
            wifi,
            rssi: None,
            address: None,
            mqtt: MqttState::Waiting,
        }
    }

    /// Filled bars in the signal symbol, 0 without a connection.
    pub fn bars(&self) -> u8 {
        match (self.wifi, self.rssi) {
            (WifiState::Connected, Some(-55..)) => 4,
            (WifiState::Connected, Some(-67..=-56)) => 3,
            (WifiState::Connected, Some(-75..=-68)) => 2,
            (WifiState::Connected, _) => 1,
            _ => 0,
        }
    }
}

impl WifiState {
    pub fn text_sv(self, ssid: &str, rssi: Option<i8>) -> StatusText {
        let mut out = StatusText::new();
        let _ = match self {
            Self::NoSettings => out.write_str("inga uppgifter sparade"),
            Self::RadioError => out.write_str("radion startade inte"),
            Self::Connecting => write!(out, "söker {ssid}"),
            Self::Failed(reason) => match reason {
                // Reason codes from wifi_err_reason_t in ESP-IDF.
                201 | 212 => write!(out, "hittar inte {ssid}"),
                210 | 211 => out.write_str("nätets säkerhetstyp stöds inte"),
                15 | 202 | 204 => out.write_str("fel lösenord eller svag signal"),
                2 | 200 | 203 | 205 => out.write_str("svag signal, tappar kontakten"),
                code => write!(out, "misslyckades (kod {code})"),
            },
            Self::Connected => match rssi {
                Some(rssi) => write!(out, "ansluten, {rssi} dBm"),
                None => out.write_str("ansluten"),
            },
        };
        out
    }
}

impl MqttState {
    pub fn text_sv(self) -> StatusText {
        let mut out = StatusText::new();
        let _ = match self {
            Self::Waiting => out.write_str("väntar på nätet"),
            Self::Connecting => out.write_str("ansluter"),
            Self::Connected => out.write_str("ansluten"),
            Self::NoReply => out.write_str("servern svarar inte"),
            Self::Refused(4 | 5) => out.write_str("fel användare eller lösenord"),
            Self::Refused(code) => write!(out, "nekad av servern (kod {code})"),
            Self::Lost => out.write_str("anslutningen bröts"),
        };
        out
    }

    pub fn failed(self) -> bool {
        matches!(self, Self::NoReply | Self::Refused(_) | Self::Lost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bars_follow_signal_only_while_connected() {
        let mut s = NetStatus::new(WifiState::Connected);
        for (rssi, bars) in [(-40, 4), (-55, 4), (-56, 3), (-67, 3), (-68, 2), (-75, 2)] {
            s.rssi = Some(rssi);
            assert_eq!(s.bars(), bars);
        }
        s.rssi = Some(-90);
        assert_eq!(s.bars(), 1);
        s.rssi = None;
        assert_eq!(s.bars(), 1);
        s.wifi = WifiState::Failed(201);
        assert_eq!(s.bars(), 0);
    }
    #[test]
    fn longest_network_name_is_not_cut() {
        let ssid = "Å".repeat(16);
        for state in [WifiState::Connecting, WifiState::Failed(201)] {
            assert!(state.text_sv(&ssid, None).ends_with(ssid.as_str()));
        }
    }
}
