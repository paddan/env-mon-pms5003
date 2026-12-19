use core::fmt::Write as _;

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};
use heapless::String;

mod buffer;
mod gauge;
mod layout;
mod text;
use gauge::{draw_gauge_scale, update_status_if_changed};
use layout::{
    climate_value_field, FieldCfg, LabelCfg, CLIMATE_HUM_VALUE_CLEAR_W,
    CLIMATE_PRESSURE_VALUE_CLEAR_W, CLIMATE_TEMP_VALUE_CLEAR_W, FIELD_PM03, FIELD_PM05, FIELD_PM1,
    FIELD_PM10, FIELD_PM25, LABEL_PM03, LABEL_PM05, LABEL_PM1, LABEL_PM10, LABEL_PM25,
    LABEL_PRESSURE, LABEL_RH, LABEL_TEMP,
};
use text::{centered_status_text_pos, draw_text_aa, font_height, status_text_clear_rect};

use crate::{air_quality::level_text_sv, bme280::BmeReading};

use crate::pms_parser::Pms5003Reading;

pub type DisplayColor = Rgb565;

// ===== Appearance Config (edit here) =====
// Colors
const BG_COLOR: DisplayColor = DisplayColor::new(0, 0, 0);
const GRID_COLOR: DisplayColor = DisplayColor::new(24, 40, 24);
const TEXT_WHITE: DisplayColor = DisplayColor::new(24, 40, 24);
const NEON_GREEN: DisplayColor = DisplayColor::new(0, 63, 12);
const BLUE: DisplayColor = DisplayColor::new(10, 34, 31);
const YELLOW: DisplayColor = DisplayColor::new(31, 58, 0);
const RED: DisplayColor = DisplayColor::new(31, 12, 0);

// Fonts
#[allow(dead_code)]
#[derive(Copy, Clone)]
enum FontToken {
    Small,
    Medium,
    Large,
    Larger,
}

#[derive(Copy, Clone)]
struct TextStyleCfg {
    font: FontToken,
    color: DisplayColor,
}

// Typography by function
const STYLE_CLIMATE_LABEL: TextStyleCfg = TextStyleCfg {
    font: FontToken::Medium,
    color: TEXT_WHITE,
};
const STYLE_CLIMATE_TEMP_VALUE: TextStyleCfg = TextStyleCfg {
    font: FontToken::Large,
    color: NEON_GREEN,
};
const STYLE_CLIMATE_HUM_VALUE: TextStyleCfg = TextStyleCfg {
    font: FontToken::Large,
    color: BLUE,
};
const STYLE_CLIMATE_PRESSURE_VALUE: TextStyleCfg = TextStyleCfg {
    font: FontToken::Large,
    color: YELLOW,
};
const STYLE_PARTICLE_LABEL: TextStyleCfg = TextStyleCfg {
    font: FontToken::Medium,
    color: TEXT_WHITE,
};
const STYLE_PARTICLE_VALUE: TextStyleCfg = TextStyleCfg {
    font: FontToken::Larger,
    color: NEON_GREEN,
};
// ===== End appearance config =====

pub struct DisplayCache {
    static_layout_drawn: bool,
    coverage: String<16>,
    temp: String<16>,
    hum: String<16>,
    pressure: String<16>,
    temp_color: DisplayColor,
    hum_color: DisplayColor,
    pressure_color: DisplayColor,
    status_text: String<28>,
    pm25: String<8>,
    pm1: String<8>,
    pm10: String<8>,
    pm03: String<8>,
    pm05: String<8>,
    status_pm25: Option<u16>,
    needle: Option<u16>,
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
            coverage: String::new(),
            temp: String::new(),
            hum: String::new(),
            pressure: String::new(),
            temp_color: BG_COLOR,
            hum_color: BG_COLOR,
            pressure_color: BG_COLOR,
            status_text: String::new(),
            pm25: String::new(),
            pm1: String::new(),
            pm10: String::new(),
            pm03: String::new(),
            pm05: String::new(),
            status_pm25: None,
            needle: None,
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
        self.needle != self.status_pm25
    }

    /// Clears dynamic field caches without resetting the static layout flag.
    /// Forces all text fields to be redrawn on the next render without a full
    /// screen clear, recovering from silent draw failures without visual glitches.
    /// The gauge needle is left untouched (status_pm25 preserved).
    pub fn reset_dynamic(&mut self) {
        self.coverage.clear();
        self.temp.clear();
        self.hum.clear();
        self.pressure.clear();
        self.temp_color = BG_COLOR;
        self.hum_color = BG_COLOR;
        self.pressure_color = BG_COLOR;
        self.status_text.clear();
        self.pm25.clear();
        self.pm1.clear();
        self.pm10.clear();
        self.pm03.clear();
        self.pm05.clear();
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

pub fn render_tft<D>(
    display: &mut D,
    cache: &mut DisplayCache,
    pms: Option<Pms5003Reading>,
    aqi_pm: Option<u16>,
    bme: Option<BmeReading>,
    minutes: u16,
) -> bool
where
    D: DrawTarget<Color = DisplayColor>,
{
    let display = &mut Checked(display, false);
    if !cache.static_layout_drawn {
        draw_static_layout(display);
        cache.static_layout_drawn = true;
    }

    draw_dynamic(display, cache, pms, aqi_pm, bme);
    let mut label = String::<16>::new();
    if minutes == 0 {
        let _ = label.push_str("--");
    } else {
        let _ = write!(label, "{}h{:02}m", minutes / 60, minutes % 60);
    }
    update_field_if_changed(display, &mut cache.coverage, &label, layout::COVERAGE);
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
    clear_rect(
        display,
        Rectangle::new(Point::new(0, 0), display.bounding_box().size),
    );

    let line = PrimitiveStyle::with_stroke(GRID_COLOR, 1);
    let _ = Line::new(Point::new(8, 192), Point::new(232, 192))
        .into_styled(line)
        .draw(display);
    let _ = Line::new(Point::new(8, 256), Point::new(232, 256))
        .into_styled(line)
        .draw(display);
    let _ = Line::new(Point::new(80, 192), Point::new(80, 256))
        .into_styled(line)
        .draw(display);
    let _ = Line::new(Point::new(160, 192), Point::new(160, 256))
        .into_styled(line)
        .draw(display);
    let _ = Line::new(Point::new(120, 256), Point::new(120, 318))
        .into_styled(line)
        .draw(display);

    draw_gauge_scale(display);

    draw_label(display, LABEL_TEMP);
    draw_label(display, LABEL_RH);
    draw_label(display, LABEL_PRESSURE);
    draw_label(display, LABEL_PM1);
    draw_label(display, LABEL_PM25);
    draw_label(display, LABEL_PM10);
    draw_label(display, LABEL_PM03);
    draw_label(display, LABEL_PM05);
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

fn climate_color_pressure(pressure_pa: u32) -> DisplayColor {
    let hpa = pressure_pa / 100;
    if hpa < 1000 {
        BLUE
    } else if hpa <= 1025 {
        NEON_GREEN
    } else {
        RED
    }
}

fn draw_dynamic<D>(
    display: &mut D,
    cache: &mut DisplayCache,
    pms: Option<Pms5003Reading>,
    aqi_pm: Option<u16>,
    bme: Option<BmeReading>,
) where
    D: DrawTarget<Color = DisplayColor>,
{
    let mut temp_text: String<16> = String::new();
    let mut hum_text: String<16> = String::new();
    let mut pressure_text: String<16> = String::new();

    let (t_color, h_color, p_color) = if let Some(reading) = bme {
        let sign = if reading.temperature_c_x10 < 0 {
            "-"
        } else {
            ""
        };
        let temp_abs = reading.temperature_c_x10.unsigned_abs();
        let humidity_pct = (reading.humidity_pct_x10 + 5) / 10;

        let _ = write!(
            temp_text,
            "{}{}.{:01} C",
            sign,
            temp_abs / 10,
            temp_abs % 10
        );
        let _ = write!(hum_text, "{} %", humidity_pct);
        let _ = write!(pressure_text, "{} hPa", reading.pressure_pa / 100);
        (
            climate_color_temp(reading.temperature_c_x10),
            climate_color_hum(reading.humidity_pct_x10),
            climate_color_pressure(reading.pressure_pa),
        )
    } else {
        let _ = temp_text.push_str("--.- C");
        let _ = hum_text.push_str("-- %");
        let _ = pressure_text.push_str("---- hPa");
        (TEXT_WHITE, TEXT_WHITE, TEXT_WHITE)
    };

    if t_color != cache.temp_color {
        cache.temp.clear();
        cache.temp_color = t_color;
    }
    if h_color != cache.hum_color {
        cache.hum.clear();
        cache.hum_color = h_color;
    }
    if p_color != cache.pressure_color {
        cache.pressure.clear();
        cache.pressure_color = p_color;
    }

    let mut pm25_text: String<8> = String::new();
    let mut pm1_text: String<8> = String::new();
    let mut pm10_text: String<8> = String::new();
    let mut pm03_text: String<8> = String::new();
    let mut pm05_text: String<8> = String::new();
    if let Some(reading) = pms {
        let _ = write!(pm25_text, "{}", reading.pm2_5_atm);
        let _ = write!(pm1_text, "{}", reading.pm1_0_atm);
        let _ = write!(pm10_text, "{}", reading.pm10_atm);
        let _ = write!(pm03_text, "{}", reading.particles_0_3um);
        let _ = write!(pm05_text, "{}", reading.particles_0_5um);
    } else {
        let _ = pm25_text.push_str("---");
        let _ = pm1_text.push_str("---");
        let _ = pm10_text.push_str("---");
        let _ = pm03_text.push_str("---");
        let _ = pm05_text.push_str("---");
    }

    let field_temp = climate_value_field(
        LABEL_TEMP.x,
        CLIMATE_TEMP_VALUE_CLEAR_W,
        TextStyleCfg {
            font: STYLE_CLIMATE_TEMP_VALUE.font,
            color: t_color,
        },
    );
    let field_pressure = climate_value_field(
        LABEL_PRESSURE.x,
        CLIMATE_PRESSURE_VALUE_CLEAR_W,
        TextStyleCfg {
            font: STYLE_CLIMATE_PRESSURE_VALUE.font,
            color: p_color,
        },
    );
    let field_hum = climate_value_field(
        LABEL_RH.x,
        CLIMATE_HUM_VALUE_CLEAR_W,
        TextStyleCfg {
            font: STYLE_CLIMATE_HUM_VALUE.font,
            color: h_color,
        },
    );

    update_field_if_changed(display, &mut cache.temp, temp_text.as_str(), field_temp);
    update_field_if_changed(display, &mut cache.hum, hum_text.as_str(), field_hum);
    update_field_if_changed(
        display,
        &mut cache.pressure,
        pressure_text.as_str(),
        field_pressure,
    );
    let status_text = level_text_sv(aqi_pm);
    update_status_if_changed(display, cache, status_text, aqi_pm);

    update_field_if_changed(display, &mut cache.pm1, pm1_text.as_str(), FIELD_PM1);
    update_field_if_changed(display, &mut cache.pm25, pm25_text.as_str(), FIELD_PM25);
    update_field_if_changed(display, &mut cache.pm10, pm10_text.as_str(), FIELD_PM10);
    update_field_if_changed(display, &mut cache.pm03, pm03_text.as_str(), FIELD_PM03);
    update_field_if_changed(display, &mut cache.pm05, pm05_text.as_str(), FIELD_PM05);
}

fn draw_label<D>(display: &mut D, label: LabelCfg)
where
    D: DrawTarget<Color = DisplayColor>,
{
    draw_text_aa(
        display,
        Point::new(label.x, label.y),
        label.style.font,
        label.style.color,
        label.text,
    );
}

fn update_field_if_changed<D, const N: usize>(
    display: &mut D,
    previous: &mut String<N>,
    current: &str,
    field: FieldCfg,
) where
    D: DrawTarget<Color = DisplayColor>,
{
    if previous.as_str() == current {
        return;
    }

    buffered_text(
        display,
        Rectangle::new(
            Point::new(field.clear_x, field.clear_y),
            Size::new(field.clear_w, field.clear_h),
        ),
        Point::new(field.x, field.y),
        field.style,
        current,
    );

    previous.clear();
    let _ = previous.push_str(current);
}

fn clear_rect<D>(display: &mut D, area: Rectangle)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let _ = area
        .into_styled(PrimitiveStyle::with_fill(BG_COLOR))
        .draw(display);
}

fn buffered_text<D: DrawTarget<Color = DisplayColor>>(
    display: &mut D,
    area: Rectangle,
    pos: Point,
    style: TextStyleCfg,
    text: &str,
) {
    let area = area.intersection(&display.bounding_box());
    if area.size.height > 24 || area.size.width * area.size.height > 4800 {
        clear_rect(display, area);
        draw_text_aa(display, pos, style.font, style.color, text);
        return;
    }
    let mut buffer = buffer::Buffer::<4800, 24>::new(area);
    draw_text_aa(&mut buffer, pos, style.font, style.color, text);
    buffer.send_all(display);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Screen {
        writes: usize,
        fail: bool,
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
            self.writes += pixels.into_iter().count();
            if self.fail {
                Err(())
            } else {
                Ok(())
            }
        }
    }
    #[test]
    fn failed_render_invalidates_cache_and_stale_values_clear() {
        let mut screen = Screen {
            fail: true,
            ..Default::default()
        };
        let mut cache = DisplayCache::new();
        let bme = Some(BmeReading {
            temperature_c_x10: 221,
            humidity_pct_x10: 500,
            pressure_pa: 101325,
        });
        assert!(!render_tft(
            &mut screen,
            &mut cache,
            None,
            Some(12),
            bme,
            1440
        ));
        assert!(!cache.static_layout_drawn);
        screen.fail = false;
        assert!(render_tft(
            &mut screen,
            &mut cache,
            None,
            Some(12),
            bme,
            1440
        ));
        assert_eq!(cache.coverage.as_str(), "24h00m");
        screen.writes = 0;
        assert!(render_tft(
            &mut screen,
            &mut cache,
            None,
            Some(12),
            bme,
            1440
        ));
        assert_eq!(screen.writes, 0);
        cache.reset_dynamic();
        assert!(render_tft(&mut screen, &mut cache, None, None, None, 0));
        assert_eq!(cache.status_text.as_str(), "INGEN DATA");
        assert_eq!(cache.temp.as_str(), "--.- C");
        assert_eq!(cache.coverage.as_str(), "--");
        assert_eq!(cache.status_pm25, None);
    }
}

#[cfg(test)]
mod text_tests {
    use super::*;
    #[test]
    fn buffered_fields_preserve_glyphs() {
        for (field, label) in [
            (FIELD_PM1, "12345"),
            (FIELD_PM25, "---"),
            (FIELD_PM10, "1234"),
            (FIELD_PM03, "65535"),
            (layout::COVERAGE, "24h00m"),
            (
                climate_value_field(
                    LABEL_RH.x,
                    CLIMATE_HUM_VALUE_CLEAR_W,
                    STYLE_CLIMATE_HUM_VALUE,
                ),
                "100 %",
            ),
            (
                climate_value_field(
                    LABEL_TEMP.x,
                    CLIMATE_TEMP_VALUE_CLEAR_W,
                    STYLE_CLIMATE_TEMP_VALUE,
                ),
                "-12.3 C",
            ),
            (
                climate_value_field(
                    LABEL_PRESSURE.x,
                    CLIMATE_PRESSURE_VALUE_CLEAR_W,
                    STYLE_CLIMATE_PRESSURE_VALUE,
                ),
                "1013 hPa",
            ),
        ] {
            let area = Rectangle::new(Point::new(0, field.y - 5), Size::new(240, 36));
            let mut reference = buffer::Buffer::<8640, 36>::new(area);
            let mut actual = buffer::Buffer::<8640, 36>::new(area);
            draw_text_aa(
                &mut reference,
                Point::new(field.x, field.y),
                field.style.font,
                field.style.color,
                label,
            );
            update_field_if_changed(&mut actual, &mut String::<16>::new(), label, field);
            assert!(reference.pixels == actual.pixels, "clipped {label}");
        }
    }
}
