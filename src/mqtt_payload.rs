//! Home Assistant MQTT discovery and state payloads, independent of the transport.
use core::fmt::{self, Write};
use heapless::String;

use crate::{
    air_quality::{aqi_pm25_equiv, level_text_sv},
    bme280::BmeReading,
    pm_rolling::PmAtmAverages,
    pms_parser::Pms5003Reading,
};

pub const MONITOR_NAME: &str = match option_env!("MONITOR_NAME") {
    Some(name) => name,
    None => "Miljömonitor",
};

pub const PUBLISH_INTERVAL_SECS: u64 = 10;
pub const EXPIRE_AFTER_SECS: u64 = 30;

#[derive(Default)]
pub struct Snapshot<'a> {
    pub pms: Option<&'a Pms5003Reading>,
    pub averages: Option<&'a PmAtmAverages>,
    pub climate: Option<&'a BmeReading>,
}

#[derive(Clone, Copy)]
pub struct Sensor {
    pub key: &'static str,
    name: &'static str,
    unit: Option<&'static str>,
    device_class: Option<&'static str>,
    value: for<'a> fn(&Snapshot<'a>) -> Value,
}

enum Value {
    Missing,
    Integer(u32),
    Decimal(i32), // signed tenths
    Text(&'static str),
}

impl Value {
    fn write(self, out: &mut impl Write) -> fmt::Result {
        match self {
            Self::Missing => out.write_str("null"),
            Self::Integer(n) => write!(out, "{n}"),
            Self::Decimal(n) => {
                let sign = if n < 0 { "-" } else { "" };
                let magnitude = n.unsigned_abs();
                write!(out, "{sign}{}.{}", magnitude / 10, magnitude % 10)
            }
            // Text values are drawn only from the fixed Swedish AQI labels.
            Self::Text(s) => write!(out, "\"{s}\""),
        }
    }
}

fn integer(value: Option<u16>) -> Value {
    value.map_or(Value::Missing, |n| Value::Integer(n.into()))
}

impl Snapshot<'_> {
    fn current_averages(&self) -> Option<&PmAtmAverages> {
        self.pms.and(self.averages)
    }

    pub fn payload(&self) -> Result<String<768>, fmt::Error> {
        let mut out = String::new();
        out.push('{').map_err(|_| fmt::Error)?;
        for (index, sensor) in SENSORS.iter().enumerate() {
            if index != 0 {
                out.push(',').map_err(|_| fmt::Error)?;
            }
            write!(out, "\"{}\":", sensor.key)?;
            (sensor.value)(self).write(&mut out)?;
        }
        out.push('}').map_err(|_| fmt::Error)?;
        Ok(out)
    }
}

macro_rules! sensor {
    ($key:literal, $name:literal, $unit:expr, $class:expr, $value:expr) => {
        Sensor {
            key: $key,
            name: $name,
            unit: $unit,
            device_class: $class,
            value: $value,
        }
    };
}

pub const SENSORS: &[Sensor] = &[
    sensor!("pm1", "PM1.0", Some("µg/m³"), Some("pm1"), |s| integer(
        s.pms.map(|p| p.pm1_0_atm)
    )),
    sensor!("pm25", "PM2.5", Some("µg/m³"), Some("pm25"), |s| integer(
        s.pms.map(|p| p.pm2_5_atm)
    )),
    sensor!("pm10", "PM10", Some("µg/m³"), Some("pm10"), |s| integer(
        s.pms.map(|p| p.pm10_atm)
    )),
    sensor!(
        "pm1_24h",
        "PM1.0 (24 h)",
        Some("µg/m³"),
        Some("pm1"),
        |s| integer(s.current_averages().map(|p| p.pm1_0))
    ),
    sensor!(
        "pm25_24h",
        "PM2.5 (24 h)",
        Some("µg/m³"),
        Some("pm25"),
        |s| integer(s.current_averages().map(|p| p.pm2_5))
    ),
    sensor!(
        "pm10_24h",
        "PM10 (24 h)",
        Some("µg/m³"),
        Some("pm10"),
        |s| integer(s.current_averages().map(|p| p.pm10))
    ),
    sensor!(
        "particles_03",
        "Partiklar ≥ 0,3 µm",
        Some("/0.1 L"),
        None,
        |s| integer(s.pms.map(|p| p.particles_0_3um))
    ),
    sensor!(
        "particles_05",
        "Partiklar ≥ 0,5 µm",
        Some("/0.1 L"),
        None,
        |s| integer(s.pms.map(|p| p.particles_0_5um))
    ),
    sensor!(
        "temperature",
        "Temperatur",
        Some("°C"),
        Some("temperature"),
        |s| s.climate.map_or(Value::Missing, |c| Value::Decimal(
            c.temperature_c_x10.into()
        ))
    ),
    sensor!(
        "humidity",
        "Luftfuktighet",
        Some("%"),
        Some("humidity"),
        |s| s.climate.map_or(Value::Missing, |c| Value::Decimal(
            c.humidity_pct_x10.into()
        ))
    ),
    sensor!(
        "pressure",
        "Lufttryck",
        Some("hPa"),
        Some("atmospheric_pressure"),
        |s| s.climate.map_or(Value::Missing, |c| Value::Decimal(
            ((u64::from(c.pressure_pa) + 5) / 10) as i32
        ))
    ),
    sensor!(
        "coverage",
        "Mättid (24 h)",
        Some("min"),
        Some("duration"),
        |s| integer(s.current_averages().map(|p| p.minutes))
    ),
    sensor!("air_quality", "Luftkvalitet", None, None, |s| s
        .current_averages()
        .map_or(Value::Missing, |a| Value::Text(level_text_sv(Some(
            aqi_pm25_equiv(a.pm2_5, a.pm10)
        ))))),
];

/// The node identifier should be stable per physical monitor (e.g. its MAC).
/// Restrict it to safe MQTT topic and JSON characters.
pub struct Discovery<'a> {
    node: &'a str,
}

impl<'a> Discovery<'a> {
    pub fn new(node: &'a str) -> Option<Self> {
        (!node.is_empty()
            && node.len() <= 48
            && node
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
        .then_some(Self { node })
    }

    pub fn state_topic(&self) -> Result<String<96>, fmt::Error> {
        let mut topic = String::new();
        write!(topic, "env-mon/{}/state", self.node)?;
        Ok(topic)
    }

    pub fn availability_topic(&self) -> Result<String<96>, fmt::Error> {
        let mut topic = String::new();
        write!(topic, "env-mon/{}/availability", self.node)?;
        Ok(topic)
    }

    pub fn config_topic(&self, sensor: &Sensor) -> Result<String<128>, fmt::Error> {
        let mut topic = String::new();
        write!(
            topic,
            "homeassistant/sensor/{}/{}/config",
            self.node, sensor.key
        )?;
        Ok(topic)
    }

    pub fn config_payload(&self, sensor: &Sensor) -> Result<String<768>, fmt::Error> {
        self.config_with_name(sensor, MONITOR_NAME)
    }

    fn config_with_name(&self, sensor: &Sensor, name: &str) -> Result<String<768>, fmt::Error> {
        let mut out = String::new();
        write!(out, "{{\"name\":\"{}\",\"unique_id\":\"{}_{}\",\"state_topic\":\"{}\",\"availability_topic\":\"{}\",\"expire_after\":{},\"value_template\":\"{{{{ value_json.{} }}}}\",\"device\":{{\"identifiers\":[\"{}\"],\"name\":\"{name}\",\"model\":\"PMS5003 + BME280\"}}", sensor.name, self.node, sensor.key, self.state_topic()?, self.availability_topic()?, EXPIRE_AFTER_SECS, sensor.key, self.node)?;
        if let Some(unit) = sensor.unit {
            write!(
                out,
                ",\"unit_of_measurement\":\"{unit}\",\"state_class\":\"measurement\""
            )?;
        }
        if let Some(class) = sensor.device_class {
            write!(out, ",\"device_class\":\"{class}\"")?;
        }
        out.push('}').map_err(|_| fmt::Error)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_sensors_have_null_values() {
        let payload = Snapshot::default().payload().unwrap();
        for sensor in SENSORS {
            let mut field = String::<64>::new();
            write!(field, "\"{}\":null", sensor.key).unwrap();
            assert!(payload.contains(field.as_str()));
        }
    }

    #[test]
    fn stale_pms_hides_old_averages_but_keeps_climate() {
        let averages = PmAtmAverages {
            pm1_0: 1,
            pm2_5: 2,
            pm10: 3,
            minutes: 4,
        };
        let climate = BmeReading {
            temperature_c_x10: -5,
            humidity_pct_x10: 452,
            pressure_pa: 101325,
        };
        let payload = Snapshot {
            pms: None,
            averages: Some(&averages),
            climate: Some(&climate),
        }
        .payload()
        .unwrap();
        assert!(payload.contains("\"pm25_24h\":null"));
        assert!(payload.contains("\"air_quality\":null"));
        assert!(payload.contains("\"coverage\":null"));
        assert!(payload.contains("\"temperature\":-0.5"));
        assert!(payload.contains("\"humidity\":45.2"));
        assert!(payload.contains("\"pressure\":1013.3"));
    }

    #[test]
    fn current_pms_uses_atmospheric_values_and_worst_average_band() {
        let pms = Pms5003Reading {
            pm1_0_cf1: 99,
            pm2_5_cf1: 99,
            pm10_cf1: 99,
            pm1_0_atm: 1,
            pm2_5_atm: 2,
            pm10_atm: 3,
            particles_0_3um: 123,
            particles_0_5um: 45,
            particles_1_0um: 0,
            particles_2_5um: 0,
            particles_5_0um: 0,
            particles_10um: 0,
        };
        let averages = PmAtmAverages {
            pm1_0: 1,
            pm2_5: 4,
            pm10: 100,
            minutes: 1440,
        };
        let payload = Snapshot {
            pms: Some(&pms),
            averages: Some(&averages),
            climate: None,
        }
        .payload()
        .unwrap();
        assert_eq!(payload.as_str(), concat!(
            "{\"pm1\":1,\"pm25\":2,\"pm10\":3,\"pm1_24h\":1,\"pm25_24h\":4,\"pm10_24h\":100,",
            "\"particles_03\":123,\"particles_05\":45,\"temperature\":null,\"humidity\":null,\"pressure\":null,",
            "\"coverage\":1440,\"air_quality\":\"DÅLIG LUFTKVALITET\"}"
        ));
    }

    #[test]
    fn changing_monitor_name_preserves_entity_identity() {
        let d = Discovery::new("envmon-123456789abc").unwrap();
        for sensor in SENSORS {
            let a = d.config_with_name(sensor, "Förrådet").unwrap();
            let b = d.config_with_name(sensor, "Kontoret").unwrap();
            assert!(a.contains(r#""name":"Förrådet""#));
            assert_eq!(a.as_str().replace("Förrådet", "Kontoret"), b.as_str());
        }
    }

    #[test]
    fn discovery_config_fits_and_uses_matching_keys() {
        let discovery = Discovery::new("env-mon-0123456789abcdef0123456789abcdef01234567").unwrap();
        assert_eq!(
            discovery.state_topic().unwrap(),
            "env-mon/env-mon-0123456789abcdef0123456789abcdef01234567/state"
        );
        for sensor in SENSORS {
            assert!(discovery.config_topic(sensor).unwrap().ends_with("/config"));
            let config = discovery.config_payload(sensor).unwrap();
            let mut template = String::<64>::new();
            write!(template, "{{{{ value_json.{} }}}}", sensor.key).unwrap();
            assert!(config.contains(template.as_str()));
            assert!(config.contains("\"expire_after\":30"));
        }
        assert!(Discovery::new("bad/id").is_none());
        assert!(Discovery::new("bad\"id").is_none());
    }
}
