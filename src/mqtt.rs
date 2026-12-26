//! MQTT 3.1.1 publisher. No subscriptions, QoS 0. Periodic state keeps the link alive.
use crate::mqtt_payload::{Discovery, Snapshot, PUBLISH_INTERVAL_SECS, SENSORS};
use core::fmt::{self, Write};
use heapless::{String, Vec};

pub const MAX_PACKET: usize = 1024;
type Bytes = Vec<u8, MAX_PACKET>;

struct Packet(Bytes);

impl Packet {
    fn new(header: u8) -> Self {
        // Reserve two bytes for Remaining Length (all packets are < 16384 bytes).
        let mut bytes = Bytes::new();
        bytes.extend_from_slice(&[header, 0, 0]).unwrap();
        Self(bytes)
    }

    fn append(&mut self, data: &[u8]) -> fmt::Result {
        self.0.extend_from_slice(data).map_err(|_| fmt::Error)
    }

    fn field(&mut self, text: &str) -> fmt::Result {
        self.append(&(text.len() as u16).to_be_bytes())?;
        self.append(text.as_bytes())
    }

    fn finish(mut self) -> Bytes {
        let n = self.0.len() - 3;
        if n < 128 {
            self.0.remove(2);
            self.0[1] = n as u8;
        } else {
            self.0[1] = 0x80 | (n as u8 & 0x7f);
            self.0[2] = (n >> 7) as u8;
        }
        self.0
    }

    fn publish(topic: &str, payload: &str, retain: bool) -> Result<Bytes, fmt::Error> {
        let mut packet = Self::new(0x30 | u8::from(retain));
        packet.field(topic)?;
        packet.append(payload.as_bytes())?;
        Ok(packet.finish())
    }
}

enum Phase {
    Connect,
    Ack(usize),
    Discovery(usize),
    Online,
    State(u64),
}

pub struct Publisher<'a> {
    node: String<20>,
    monitor_name: &'a str,
    login: Option<(&'a str, &'a str)>,
    phase: Phase,
    refused: Option<u8>,
}

impl<'a> Publisher<'a> {
    pub fn new(mac: [u8; 6], monitor_name: &'a str, login: Option<(&'a str, &'a str)>) -> Self {
        let mut node = String::new();
        node.push_str("envmon-").unwrap();
        for byte in mac {
            write!(node, "{byte:02x}").unwrap();
        }
        Self {
            node,
            monitor_name,
            login,
            phase: Phase::Connect,
            refused: None,
        }
    }

    pub fn reset(&mut self) {
        self.phase = Phase::Connect;
        self.refused = None;
    }

    /// The broker has accepted the connection.
    pub fn accepted(&self) -> bool {
        !matches!(self.phase, Phase::Connect | Phase::Ack(_))
    }

    /// Return code of a rejected connection.
    pub fn refused(&self) -> Option<u8> {
        self.refused
    }

    /// The only expected broker response is a successful clean-session CONNACK.
    pub fn receive(&mut self, bytes: &[u8]) -> bool {
        for &byte in bytes {
            let Phase::Ack(index) = self.phase else {
                return false;
            };
            if byte != [0x20, 2, 0, 0][index] {
                self.refused = (index == 3).then_some(byte);
                return false;
            }
            self.phase = if index == 3 {
                Phase::Discovery(0)
            } else {
                Phase::Ack(index + 1)
            };
        }
        true
    }

    /// Call only with room for a complete packet. Reset on any transport error.
    pub fn next(
        &mut self,
        now_ms: u64,
        snapshot: Snapshot<'_>,
    ) -> Result<Option<Bytes>, fmt::Error> {
        let discovery = Discovery::new(&self.node).ok_or(fmt::Error)?;
        let bytes = match self.phase {
            Phase::Connect => {
                // Clean session, retained offline Will and 30 s keepalive.
                let flags = if self.login.is_some() { 0xe6 } else { 0x26 };
                let mut packet = Packet::new(0x10);
                packet.field("MQTT")?;
                packet.append(&[4, flags, 0, 30])?;
                packet.field(&self.node)?;
                packet.field(&discovery.availability_topic()?)?;
                packet.field("offline")?;
                if let Some((user, password)) = self.login {
                    packet.field(user)?;
                    packet.field(password)?;
                }
                self.phase = Phase::Ack(0);
                packet.finish()
            }
            Phase::Ack(_) => return Ok(None),
            Phase::Discovery(i) => {
                let sensor = &SENSORS[i];
                let packet = Packet::publish(
                    &discovery.config_topic(sensor)?,
                    &discovery.config_payload(sensor, self.monitor_name)?,
                    true,
                )?;
                self.phase = if i + 1 == SENSORS.len() {
                    Phase::Online
                } else {
                    Phase::Discovery(i + 1)
                };
                packet
            }
            Phase::Online => {
                self.phase = Phase::State(now_ms);
                Packet::publish(&discovery.availability_topic()?, "online", true)?
            }
            Phase::State(due) if now_ms >= due => {
                self.phase = Phase::State(now_ms + PUBLISH_INTERVAL_SECS * 1000);
                Packet::publish(&discovery.state_topic()?, &snapshot.payload()?, false)?
            }
            Phase::State(_) => return Ok(None),
        };
        Ok(Some(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next(p: &mut Publisher, ms: u64) -> Option<Bytes> {
        p.next(ms, Snapshot::default()).unwrap()
    }

    fn check_publish(bytes: &[u8], header: u8, topic: &str, payload: &str) {
        assert_eq!(bytes[0], header);
        let offset = if bytes[1] < 128 { 2 } else { 3 };
        let remaining = (bytes[1] & 127) as usize
            + if offset == 3 {
                128 * bytes[2] as usize
            } else {
                0
            };
        assert_eq!(remaining, bytes.len() - offset);
        let body = &bytes[offset..];
        assert_eq!(&body[..2], &(topic.len() as u16).to_be_bytes());
        assert_eq!(&body[2..2 + topic.len()], topic.as_bytes());
        assert_eq!(&body[2 + topic.len()..], payload.as_bytes());
    }

    #[test]
    fn fragmented_ack_then_retained_discovery_and_periodic_live_state() {
        let mut p = Publisher::new([0xab; 6], "Förrådet", None);
        let connect = next(&mut p, 0).unwrap();
        assert_eq!(connect[0], 0x10);
        assert_eq!(&connect[2..12], b"\x00\x04MQTT\x04\x26\x00\x1e");
        assert!(connect.ends_with(b"env-mon/envmon-abababababab/availability\x00\x07offline"));
        assert!(p.receive(&[32, 2]));
        assert!(next(&mut p, 1).is_none());
        assert!(p.receive(&[0, 0]));
        let d = Discovery::new("envmon-abababababab").unwrap();
        for sensor in SENSORS {
            check_publish(
                &next(&mut p, 2).unwrap(),
                0x31,
                &d.config_topic(sensor).unwrap(),
                &d.config_payload(sensor, "Förrådet").unwrap(),
            );
        }
        check_publish(
            &next(&mut p, 3).unwrap(),
            0x31,
            &d.availability_topic().unwrap(),
            "online",
        );
        check_publish(
            &next(&mut p, 4).unwrap(),
            0x30,
            &d.state_topic().unwrap(),
            &Snapshot::default().payload().unwrap(),
        );
        assert!(next(&mut p, 10003).is_none());
        assert!(next(&mut p, 10004).is_some());
        p.reset();
        assert_eq!(next(&mut p, 10005).unwrap(), connect);
    }

    #[test]
    fn auth_flags_and_rejected_connack() {
        let mut p = Publisher::new([0; 6], "Test", Some(("u", "pw")));
        let bytes = p.next(0, Snapshot::default()).unwrap().unwrap();
        assert_eq!(bytes[9], 0xe6);
        assert!(bytes.ends_with(b"\x00\x01u\x00\x02pw"));
        assert!(!p.receive(&[32, 2, 0, 5]));
        assert_eq!((p.refused(), p.accepted()), (Some(5), false));
    }
}
