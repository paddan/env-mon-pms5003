//! Startup screen: one row per step, so a failing step can be seen on site.
use core::{fmt::Write as _, net::Ipv4Addr};
use heapless::String;

use super::{
    font::{cap_height, draw_text},
    layout::{self, BOOT_ROW_COUNT},
    update_field, Checked, DisplayColor, Drawn, FontToken, BG_COLOR, LABEL_COLOR, NEON_GREEN, RED,
    TEXT_WHITE,
};
use crate::net_status::{MqttState, NetStatus, WifiState};
use embedded_graphics::{prelude::*, primitives::Rectangle};

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum SensorState {
    Waiting,
    Ready,
    Missing,
}

#[derive(Copy, Clone)]
pub struct BootStatus<'a> {
    pub pms: SensorState,
    pub bme: SensorState,
    /// `None` in builds without Wi-Fi, which hides the network rows.
    pub network: Option<NetStatus>,
    pub ssid: &'a str,
}

impl BootStatus<'_> {
    /// Every step has succeeded.
    pub fn ready(&self) -> bool {
        self.pms == SensorState::Ready
            && self.bme == SensorState::Ready
            && self.network.is_none_or(|n| n.mqtt == MqttState::Connected)
    }
}

#[derive(Default)]
pub struct BootCache {
    static_layout_drawn: bool,
    rows: [Drawn; BOOT_ROW_COUNT],
}

const NAMES: [&str; BOOT_ROW_COUNT] = [
    "Partikelsensor",
    "Klimatsensor",
    "Wi-Fi",
    "IP-adress",
    "MQTT",
];
const SENSOR_ROWS: usize = 2;

/// Draws changed rows only. Returns false if the display failed, so that the
/// next call starts over.
pub fn render_boot<D>(display: &mut D, cache: &mut BootCache, status: &BootStatus) -> bool
where
    D: DrawTarget<Color = DisplayColor>,
{
    let display = &mut Checked(display, false);
    let rows = if status.network.is_some() {
        BOOT_ROW_COUNT
    } else {
        SENSOR_ROWS
    };
    if !cache.static_layout_drawn {
        let screen = Rectangle::new(Point::zero(), display.bounding_box().size);
        let _ = display.fill_solid(&screen, BG_COLOR);
        let title = Point::new(layout::BOOT_X, layout::BOOT_TITLE_Y);
        draw_line(display, title, FontToken::Bold, "STARTAR");
        for (i, name) in NAMES[..rows].iter().enumerate() {
            let at = Point::new(layout::BOOT_X, layout::boot_row_y(i));
            draw_line(display, at, FontToken::Large, name);
        }
        cache.static_layout_drawn = true;
    }

    let sensor = |state, missing| match state {
        SensorState::Waiting => ("väntar på svar", LABEL_COLOR),
        SensorState::Ready => ("klar", NEON_GREEN),
        SensorState::Missing => (missing, RED),
    };
    let (pms, pms_color) = sensor(status.pms, "svarar inte");
    let (bme, bme_color) = sensor(status.bme, "hittas inte");
    update_field(
        display,
        &mut cache.rows[0],
        layout::boot_field(0),
        pms,
        pms_color,
    );
    update_field(
        display,
        &mut cache.rows[1],
        layout::boot_field(1),
        bme,
        bme_color,
    );
    if let Some(network) = status.network {
        let wifi_color = match network.wifi {
            WifiState::Connecting => LABEL_COLOR,
            WifiState::Connected => NEON_GREEN,
            _ => RED,
        };
        let mqtt_color = match network.mqtt {
            MqttState::Connected => NEON_GREEN,
            state if state.failed() => RED,
            _ => LABEL_COLOR,
        };
        let (address, address_color) = address_text(network.address);
        for (row, text, color) in [
            (
                2,
                network.wifi.text_sv(status.ssid, network.rssi).as_str(),
                wifi_color,
            ),
            (3, address.as_str(), address_color),
            (4, network.mqtt.text_sv().as_str(), mqtt_color),
        ] {
            update_field(
                display,
                &mut cache.rows[row],
                layout::boot_field(row),
                text,
                color,
            );
        }
    }
    if display.1 {
        *cache = BootCache::default();
        return false;
    }
    true
}

fn address_text(address: Option<Ipv4Addr>) -> (String<20>, DisplayColor) {
    let mut out = String::new();
    match address {
        Some(address) => {
            let _ = write!(out, "{address}");
            (out, NEON_GREEN)
        }
        None => {
            let _ = out.push_str("väntar på nätet");
            (out, LABEL_COLOR)
        }
    }
}

fn draw_line<D: DrawTarget<Color = DisplayColor>>(
    display: &mut D,
    top_left: Point,
    font: FontToken,
    text: &str,
) {
    let baseline = top_left + Point::new(0, cap_height(font));
    draw_text(display, baseline, font, TEXT_WHITE, text);
}
