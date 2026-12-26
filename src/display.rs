use core::fmt::Write as _;

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};
use heapless::String;

mod boot;
mod buffer;
mod font;
mod gauge;
mod layout;
pub use boot::{render_boot, BootCache, BootStatus, SensorState};
use font::{cap_height, draw_text, text_width};
use gauge::{band_color, band_text_color, draw_gauge_scale, update_marker};
use layout::{Align, FieldCfg};

use crate::{
    air_quality::{
        band_from_pm25, band_text_sv, AqiReading, EuAqiBand, Pollutant, EU_PM25_FAIR_MAX,
    },
    bme280::BmeReading,
    net_status::{MqttState, NetStatus, StatusText},
    pm_rolling::{Chart, CHART_BINS},
    pms_parser::Pms5003Reading,
};

pub type DisplayColor = Rgb565;

// ===== Appearance Config (edit here) =====
// Colors. Green has 6 bits, so neutral greys use twice the red and blue value.
const BG_COLOR: DisplayColor = DisplayColor::new(0, 0, 0);
const GRID_COLOR: DisplayColor = DisplayColor::new(7, 14, 7);
const LABEL_COLOR: DisplayColor = DisplayColor::new(20, 40, 20);
const TEXT_WHITE: DisplayColor = DisplayColor::new(30, 60, 30);
const NEON_GREEN: DisplayColor = DisplayColor::new(0, 63, 12);
const BLUE: DisplayColor = DisplayColor::new(10, 34, 31);
const RED: DisplayColor = DisplayColor::new(31, 12, 0);

// Fonts
#[derive(Copy, Clone)]
enum FontToken {
    Small,
    Large,
    Bold,
    /// Digits only.
    Value,
    /// Digits only.
    Huge,
}

// ===== End appearance config =====

/// Everything the dashboard shows. `None` renders as a placeholder.
#[derive(Copy, Clone)]
pub struct Dashboard<'a> {
    pub pms: Option<Pms5003Reading>,
    pub aqi: Option<AqiReading>,
    pub bme: Option<BmeReading>,
    /// Minutes of data behind the 24 h average.
    pub minutes: u16,
    pub chart: &'a Chart,
    /// `None` hides the signal symbol in builds without Wi-Fi.
    pub network: Option<NetStatus>,
}

/// Text and colour last drawn in a field. `None` forces a redraw.
type Drawn = Option<(StatusText, DisplayColor)>;

#[derive(Default)]
struct Fields {
    temp: Drawn,
    hum: Drawn,
    pressure: Drawn,
    average: Drawn,
    average_label: Drawn,
    status: Drawn,
    pm1: Drawn,
    pm25: Drawn,
    pm10: Drawn,
    pm03: Drawn,
    pm05: Drawn,
    coverage: Drawn,
    peak: Drawn,
}

type Bar = Option<(i32, DisplayColor)>;

pub struct DisplayCache {
    static_layout_drawn: bool,
    fields: Fields,
    bars: [Bar; CHART_BINS],
    signal: Option<(u8, DisplayColor)>,
    active_band: Option<EuAqiBand>,
    marker_target: Option<u16>,
    marker: Option<u16>,
    animate: bool,
}

impl Default for DisplayCache {
    fn default() -> Self {
        Self::new()
    }
}
impl DisplayCache {
    pub fn new() -> Self {
        Self {
            static_layout_drawn: false,
            fields: Fields::default(),
            bars: [None; CHART_BINS],
            signal: None,
            active_band: None,
            marker_target: None,
            marker: None,
            animate: false,
        }
    }

    pub fn animated() -> Self {
        Self {
            animate: true,
            ..Self::new()
        }
    }
    pub fn is_animating(&self) -> bool {
        self.marker != self.marker_target
    }

    /// Clears dynamic field caches without resetting the static layout flag.
    /// Forces all text fields and chart bars to be redrawn on the next render
    /// without a full screen clear, recovering from silent draw failures without
    /// visual glitches. The gauge is left untouched.
    pub fn reset_dynamic(&mut self) {
        self.fields = Fields::default();
        self.bars = [None; CHART_BINS];
        self.signal = None;
    }
}

// Track failed primitives even when the renderer discards their Result.
struct Checked<'a, D>(&'a mut D, bool);
impl<D: DrawTarget<Color = DisplayColor>> Dimensions for Checked<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.0.bounding_box()
    }
}
impl<D: DrawTarget<Color = DisplayColor>> DrawTarget for Checked<'_, D> {
    type Color = DisplayColor;
    type Error = D::Error;
    fn draw_iter<I: IntoIterator<Item = Pixel<DisplayColor>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        let result = self.0.draw_iter(pixels);
        self.1 |= result.is_err();
        result
    }
    fn fill_solid(&mut self, area: &Rectangle, color: DisplayColor) -> Result<(), Self::Error> {
        let result = self.0.fill_solid(area, color);
        self.1 |= result.is_err();
        result
    }
    fn fill_contiguous<I: IntoIterator<Item = DisplayColor>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error> {
        let result = self.0.fill_contiguous(area, colors);
        self.1 |= result.is_err();
        result
    }
}

pub fn render_tft<D>(display: &mut D, cache: &mut DisplayCache, data: &Dashboard) -> bool
where
    D: DrawTarget<Color = DisplayColor>,
{
    let display = &mut Checked(display, false);
    let active_band = data.aqi.map(|a| a.band);
    if !cache.static_layout_drawn {
        draw_static_layout(display);
    }
    if !cache.static_layout_drawn || cache.active_band != active_band {
        draw_gauge_scale(display, active_band);
        cache.active_band = active_band;
        cache.static_layout_drawn = true;
    }

    draw_climate(display, &mut cache.fields, data.bme);
    draw_air_quality(display, &mut cache.fields, data.aqi);
    cache.marker_target = data.aqi.map(|a| a.scale_position());
    update_marker(display, cache);
    draw_particles(display, &mut cache.fields, data.pms);
    draw_history(display, cache, data.chart, data.minutes);

    if let Some(network) = data.network {
        draw_signal(display, &mut cache.signal, network);
    }

    if display.1 {
        *cache = DisplayCache {
            animate: cache.animate,
            ..DisplayCache::new()
        };
        return false;
    }
    true
}

fn draw_static_layout<D>(display: &mut D)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let _ = display.fill_solid(
        &Rectangle::new(Point::zero(), display.bounding_box().size),
        BG_COLOR,
    );
    let (left, right) = layout::LINE_X;
    for y in layout::LINE_YS {
        let _ = Line::new(Point::new(left, y), Point::new(right, y))
            .into_styled(PrimitiveStyle::with_stroke(GRID_COLOR, 1))
            .draw(display);
    }
    for label in layout::LABELS {
        draw_text(
            display,
            Point::new(label.x, label.y + cap_height(layout::LABEL_FONT)),
            layout::LABEL_FONT,
            LABEL_COLOR,
            label.text,
        );
    }
}

/// Blends a colour onto the black background.
fn scale_color(color: DisplayColor, alpha: u8) -> DisplayColor {
    let a = alpha as u16;
    DisplayColor::new(
        ((color.r() as u16 * a) / 255) as u8,
        ((color.g() as u16 * a) / 255) as u8,
        ((color.b() as u16 * a) / 255) as u8,
    )
}

// EN 16798-1:2019 Category II: 20-26 °C
fn climate_color_temp(temperature_c_x10: i16) -> DisplayColor {
    if temperature_c_x10 < 200 {
        BLUE
    } else if temperature_c_x10 <= 260 {
        NEON_GREEN
    } else {
        RED
    }
}

// EN 16798-1:2019 Category II: 25-60 % RH
fn climate_color_hum(humidity_pct_x10: u16) -> DisplayColor {
    if humidity_pct_x10 < 250 {
        BLUE
    } else if humidity_pct_x10 <= 600 {
        NEON_GREEN
    } else {
        RED
    }
}

fn draw_climate<D>(display: &mut D, fields: &mut Fields, bme: Option<BmeReading>)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let mut temp = String::<16>::new();
    let mut hum = String::<16>::new();
    let mut pressure = String::<16>::new();
    let (temp_color, hum_color, pressure_color) = if let Some(reading) = bme {
        let sign = if reading.temperature_c_x10 < 0 {
            "-"
        } else {
            ""
        };
        let temp_abs = reading.temperature_c_x10.unsigned_abs();
        let _ = write!(temp, "{}{},{} °C", sign, temp_abs / 10, temp_abs % 10);
        let _ = write!(hum, "{} %", (reading.humidity_pct_x10 + 5) / 10);
        let _ = write!(pressure, "{} hPa", reading.pressure_pa / 100);
        (
            climate_color_temp(reading.temperature_c_x10),
            climate_color_hum(reading.humidity_pct_x10),
            TEXT_WHITE,
        )
    } else {
        let _ = temp.push_str("--,- °C");
        let _ = hum.push_str("-- %");
        let _ = pressure.push_str("---- hPa");
        (LABEL_COLOR, LABEL_COLOR, LABEL_COLOR)
    };
    update_field(
        display,
        &mut fields.temp,
        layout::FIELD_TEMP,
        &temp,
        temp_color,
    );
    update_field(display, &mut fields.hum, layout::FIELD_HUM, &hum, hum_color);
    update_field(
        display,
        &mut fields.pressure,
        layout::FIELD_PRESSURE,
        &pressure,
        pressure_color,
    );
}

fn draw_air_quality<D>(display: &mut D, fields: &mut Fields, aqi: Option<AqiReading>)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let mut average = String::<16>::new();
    let (label, status, color) = match aqi {
        Some(aqi) => {
            let _ = write!(average, "{}", aqi.value.min(999));
            let label = match aqi.pollutant {
                Pollutant::Pm25 => "PM2.5 dygn, µg/m³",
                Pollutant::Pm10 => "PM10 dygn, µg/m³",
            };
            (label, band_text_sv(aqi.band), band_text_color(aqi.band))
        }
        None => {
            let _ = average.push_str("--");
            ("", "INGEN DATA", LABEL_COLOR)
        }
    };
    update_field(
        display,
        &mut fields.average,
        layout::FIELD_AVERAGE,
        &average,
        if aqi.is_some() {
            TEXT_WHITE
        } else {
            LABEL_COLOR
        },
    );
    update_field(
        display,
        &mut fields.average_label,
        layout::FIELD_AVERAGE_LABEL,
        label,
        LABEL_COLOR,
    );
    update_field(
        display,
        &mut fields.status,
        layout::FIELD_STATUS,
        status,
        color,
    );
}

fn draw_particles<D>(display: &mut D, fields: &mut Fields, pms: Option<Pms5003Reading>)
where
    D: DrawTarget<Color = DisplayColor>,
{
    for (drawn, field, value) in [
        (&mut fields.pm1, layout::FIELD_PM1, pms.map(|p| p.pm1_0_atm)),
        (
            &mut fields.pm25,
            layout::FIELD_PM25,
            pms.map(|p| p.pm2_5_atm),
        ),
        (
            &mut fields.pm10,
            layout::FIELD_PM10,
            pms.map(|p| p.pm10_atm),
        ),
        (
            &mut fields.pm03,
            layout::FIELD_PM03,
            pms.map(|p| p.particles_0_3um),
        ),
        (
            &mut fields.pm05,
            layout::FIELD_PM05,
            pms.map(|p| p.particles_0_5um),
        ),
    ] {
        let mut text = String::<16>::new();
        let color = if let Some(value) = value {
            let _ = write!(text, "{}", value);
            TEXT_WHITE
        } else {
            let _ = text.push_str("--");
            LABEL_COLOR
        };
        update_field(display, drawn, field, &text, color);
    }
}

fn draw_history<D>(display: &mut D, cache: &mut DisplayCache, chart: &Chart, minutes: u16)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let mut coverage = String::<16>::new();
    let _ = match minutes {
        0 => write!(coverage, "-- av 24 h"),
        1..=59 => write!(coverage, "{} min av 24 h", minutes),
        _ => write!(coverage, "{} av 24 h", minutes / 60),
    };
    let peak = chart.iter().flatten().copied().max();
    let mut peak_text = String::<16>::new();
    if let Some(peak) = peak {
        let _ = write!(peak_text, "högst {}", peak);
    }
    update_field(
        display,
        &mut cache.fields.coverage,
        layout::FIELD_COVERAGE,
        &coverage,
        LABEL_COLOR,
    );
    update_field(
        display,
        &mut cache.fields.peak,
        layout::FIELD_PEAK,
        &peak_text,
        LABEL_COLOR,
    );

    // Clean air must look low, so the scale never zooms in past the Fair band.
    let top = peak.unwrap_or(0).max(EU_PM25_FAIR_MAX) as i32;
    for (i, (value, drawn)) in chart.iter().zip(&mut cache.bars).enumerate() {
        let bar = value.map_or((0, BG_COLOR), |v| {
            let height = (v as i32 * layout::CHART_H + top / 2) / top;
            (height.max(1), band_color(band_from_pm25(v)))
        });
        if *drawn == Some(bar) {
            continue;
        }
        *drawn = Some(bar);
        let x = layout::CHART_X + i as i32 * layout::CHART_PITCH;
        let top_y = layout::CHART_BASE_Y - layout::CHART_H;
        for (y, height, color) in [
            (top_y, layout::CHART_H - bar.0, BG_COLOR),
            (layout::CHART_BASE_Y - bar.0, bar.0, bar.1),
        ] {
            if height > 0 {
                let size = Size::new(layout::CHART_BAR_W as u32, height as u32);
                let _ = display.fill_solid(&Rectangle::new(Point::new(x, y), size), color);
            }
        }
    }
}

/// White when MQTT is connected, yellow when only Wi-Fi is, red without Wi-Fi.
fn draw_signal<D>(display: &mut D, drawn: &mut Option<(u8, DisplayColor)>, network: NetStatus)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let filled = network.bars();
    let color = match (filled, network.mqtt) {
        (0, _) => RED,
        (_, MqttState::Connected) => TEXT_WHITE,
        _ => band_color(EuAqiBand::Moderate),
    };
    if *drawn == Some((filled, color)) {
        return;
    }
    *drawn = Some((filled, color));
    for bar in 0..layout::SIGNAL_BARS {
        let height = 3 + 2 * bar;
        let lit = filled == 0 || bar < filled as i32;
        let area = Rectangle::new(
            Point::new(
                layout::SIGNAL_X + bar * layout::SIGNAL_PITCH,
                layout::SIGNAL_BASE_Y - height,
            ),
            Size::new(layout::SIGNAL_BAR_W as u32, height as u32),
        );
        let _ = display.fill_solid(&area, if lit { color } else { GRID_COLOR });
    }
}

fn update_field<D>(
    display: &mut D,
    drawn: &mut Drawn,
    field: FieldCfg,
    text: &str,
    color: DisplayColor,
) where
    D: DrawTarget<Color = DisplayColor>,
{
    if drawn
        .as_ref()
        .is_some_and(|(old, old_color)| old.as_str() == text && *old_color == color)
    {
        return;
    }
    // Composed in RAM and sent once to avoid flicker. Fits the status field.
    let mut buffer = buffer::Buffer::<6272, 28>::new(field.area);
    draw_field(&mut buffer, field, text, color);
    buffer.send_all(display);
    *drawn = String::try_from(text).ok().map(|text| (text, color));
}

fn draw_field<D>(display: &mut D, field: FieldCfg, text: &str, color: DisplayColor)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let left = field.area.top_left.x;
    let free = field.area.size.width as i32 - text_width(field.font, text);
    let x = match field.align {
        Align::Left => left,
        Align::Center => left + free / 2,
        // One pixel for antialiased edges past the advance width.
        Align::Right => left + free - 1,
    };
    let baseline = field.text_y + cap_height(field.font);
    draw_text(display, Point::new(x, baseline), field.font, color, text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{air_quality::band_from_pm10, net_status::WifiState};

    struct Screen {
        pixels: std::vec::Vec<DisplayColor>,
        writes: usize,
        fail: bool,
    }
    impl Screen {
        fn new() -> Self {
            Self {
                pixels: std::vec![BG_COLOR; 240 * 320],
                writes: 0,
                fail: false,
            }
        }
    }
    impl OriginDimensions for Screen {
        fn size(&self) -> Size {
            Size::new(240, 320)
        }
    }
    impl DrawTarget for Screen {
        type Color = DisplayColor;
        type Error = ();
        fn draw_iter<I: IntoIterator<Item = Pixel<DisplayColor>>>(
            &mut self,
            pixels: I,
        ) -> Result<(), ()> {
            for Pixel(p, color) in pixels {
                self.writes += 1;
                assert!((0..240).contains(&p.x) && (0..320).contains(&p.y), "{p:?}");
                self.pixels[(p.y * 240 + p.x) as usize] = color;
            }
            if self.fail {
                Err(())
            } else {
                Ok(())
            }
        }
    }

    const EMPTY: Chart = [None; CHART_BINS];
    fn data(chart: &Chart) -> Dashboard<'_> {
        Dashboard {
            pms: None,
            aqi: Some(AqiReading::from_averages(12, 14)),
            bme: Some(BmeReading {
                temperature_c_x10: 221,
                humidity_pct_x10: 500,
                pressure_pa: 101325,
            }),
            minutes: 1440,
            chart,
            network: Some(online(-60)),
        }
    }
    fn online(rssi: i8) -> NetStatus {
        NetStatus {
            wifi: WifiState::Connected,
            rssi: Some(rssi),
            address: Some(core::net::Ipv4Addr::new(192, 168, 1, 50)),
            mqtt: MqttState::Connected,
        }
    }
    fn text(drawn: &Drawn) -> &str {
        drawn.as_ref().unwrap().0.as_str()
    }

    #[test]
    fn failed_render_invalidates_cache_and_stale_values_clear() {
        let mut screen = Screen::new();
        screen.fail = true;
        let mut cache = DisplayCache::new();
        assert!(!render_tft(&mut screen, &mut cache, &data(&EMPTY)));
        assert!(!cache.static_layout_drawn);
        screen.fail = false;
        assert!(render_tft(&mut screen, &mut cache, &data(&EMPTY)));
        assert_eq!(text(&cache.fields.coverage), "24 av 24 h");
        assert_eq!(text(&cache.fields.status), "GANSKA GOD");
        screen.writes = 0;
        assert!(render_tft(&mut screen, &mut cache, &data(&EMPTY)));
        assert_eq!(screen.writes, 0);
        cache.reset_dynamic();
        let stale = Dashboard {
            aqi: None,
            bme: None,
            minutes: 0,
            ..data(&EMPTY)
        };
        assert!(render_tft(&mut screen, &mut cache, &stale));
        assert_eq!(text(&cache.fields.status), "INGEN DATA");
        assert_eq!(text(&cache.fields.temp), "--,- °C");
        assert_eq!(text(&cache.fields.coverage), "-- av 24 h");
        assert_eq!(cache.marker, None);
    }

    #[test]
    fn partial_updates_match_a_fresh_render() {
        let busy: Chart = core::array::from_fn(|i| Some(i as u16 * 3));
        let calm: Chart = core::array::from_fn(|i| (i > 30).then_some(4));
        let mut screen = Screen::new();
        let mut cache = DisplayCache::new();
        let first = Dashboard {
            aqi: Some(AqiReading::from_averages(200, 0)),
            network: Some(NetStatus::new(WifiState::Failed(201))),
            ..data(&busy)
        };
        assert!(render_tft(&mut screen, &mut cache, &first));
        assert!(render_tft(&mut screen, &mut cache, &data(&calm)));
        let mut fresh = Screen::new();
        assert!(render_tft(
            &mut fresh,
            &mut DisplayCache::new(),
            &data(&calm)
        ));
        assert!(screen.pixels == fresh.pixels);
    }

    #[test]
    fn widest_texts_fit_their_fields() {
        let mut cases = std::vec![
            (layout::FIELD_TEMP, "-12,3 °C"),
            (layout::FIELD_HUM, "100 %"),
            (layout::FIELD_PRESSURE, "1100 hPa"),
            (layout::FIELD_AVERAGE, "999"),
            (layout::FIELD_AVERAGE_LABEL, "PM2.5 dygn, µg/m³"),
            (layout::FIELD_STATUS, "INGEN DATA"),
            (layout::FIELD_PM1, "888"),
            (layout::FIELD_PM25, "888"),
            (layout::FIELD_PM10, "888"),
            (layout::FIELD_PM25, "65535"),
            (layout::FIELD_PM03, "65535"),
            (layout::FIELD_PM05, "65535"),
            (layout::FIELD_COVERAGE, "59 min av 24 h"),
            (layout::FIELD_PEAK, "högst 65535"),
        ];
        for pm10 in [0, 11, 26, 91, 181, 281] {
            cases.push((layout::FIELD_STATUS, band_text_sv(band_from_pm10(pm10))));
        }
        for (field, label) in cases {
            let mut all = Screen::new();
            draw_field(&mut all, field, label, TEXT_WHITE);
            let mut clipped = Screen::new();
            update_field(&mut clipped, &mut None, field, label, TEXT_WHITE);
            assert!(all.pixels == clipped.pixels, "clipped {label}");
        }
    }

    #[test]
    fn boot_rows_update_in_place_and_match_a_fresh_render() {
        let waiting = BootStatus {
            pms: SensorState::Waiting,
            bme: SensorState::Missing,
            network: Some(NetStatus::new(WifiState::Connecting)),
            ssid: "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW",
        };
        let ready = BootStatus {
            pms: SensorState::Ready,
            bme: SensorState::Ready,
            network: Some(online(-71)),
            ..waiting
        };
        assert!(!waiting.ready() && ready.ready());
        let mut screen = Screen::new();
        let mut cache = BootCache::default();
        assert!(render_boot(&mut screen, &mut cache, &waiting));
        assert!(render_boot(&mut screen, &mut cache, &ready));
        let mut fresh = Screen::new();
        assert!(render_boot(&mut fresh, &mut BootCache::default(), &ready));
        assert!(screen.pixels == fresh.pixels);
        screen.writes = 0;
        assert!(render_boot(&mut screen, &mut cache, &ready));
        assert_eq!(screen.writes, 0);
    }

    #[test]
    fn boot_messages_fit_the_screen() {
        let mut texts = std::vec![WifiState::NoSettings.text_sv("", None)];
        for reason in [2, 15, 99, 201, 210] {
            texts.push(WifiState::Failed(reason).text_sv("Ett ganska långt nätnamn", None));
        }
        for state in [
            MqttState::Refused(5),
            MqttState::Refused(99),
            MqttState::Lost,
        ] {
            texts.push(state.text_sv());
        }
        for text in texts {
            let width = text_width(layout::LABEL_FONT, &text);
            assert!(
                width <= layout::boot_field(0).area.size.width as i32,
                "{text}"
            );
        }
    }
}
