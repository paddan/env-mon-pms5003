use embedded_graphics::{prelude::*, primitives::Rectangle};

use super::FontToken;

#[derive(Copy, Clone)]
pub(super) enum Align {
    Left,
    Center,
    Right,
}

#[derive(Copy, Clone)]
pub(super) struct LabelCfg {
    pub x: i32,
    /// Top of digits and capitals.
    pub y: i32,
    pub text: &'static str,
}

/// Dynamic text. The whole area is repainted when the text or colour changes.
/// `text_y` is the top of digits and capitals. Accents extend above it.
#[derive(Copy, Clone)]
pub(super) struct FieldCfg {
    pub area: Rectangle,
    pub text_y: i32,
    pub align: Align,
    pub font: FontToken,
}

const fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

const fn label(x: i32, y: i32, text: &'static str) -> LabelCfg {
    LabelCfg { x, y, text }
}

pub(super) const LABEL_FONT: FontToken = FontToken::Small;

// Static labels
pub(super) const LABELS: [LabelCfg; 13] = [
    label(8, 3, "Temp"),
    label(96, 3, "Fukt"),
    label(162, 3, "Tryck"),
    label(8, 150, "PM1"),
    label(86, 150, "PM2.5"),
    label(164, 150, "PM10"),
    label(206, 150, "µg/m³"),
    label(8, 194, "PM0.3"),
    label(128, 194, "PM0.5"),
    label(199, 194, "antal/dl"),
    label(8, 238, "PM2.5 senaste dygnet"),
    label(8, 308, "-24 h"),
    label(219, 308, "nu"),
];

pub(super) const LINE_X: (i32, i32) = (8, 232);
pub(super) const LINE_YS: [i32; 4] = [146, 190, 234, CHART_BASE_Y];

// Climate
const fn climate(x: i32, w: u32) -> FieldCfg {
    FieldCfg {
        area: rect(x, 15, w, 18),
        text_y: 17,
        align: Align::Left,
        font: FontToken::Large,
    }
}
pub(super) const FIELD_TEMP: FieldCfg = climate(8, 80);
pub(super) const FIELD_HUM: FieldCfg = climate(96, 60);
pub(super) const FIELD_PRESSURE: FieldCfg = climate(162, 76);

// Gauge. The arc is a shallow slice of a large circle whose centre is lower down.
pub(super) const GAUGE_CENTER: Point = Point::new(120, 184);
pub(super) const GAUGE_RADIUS: i32 = 140;
pub(super) const GAUGE_BAND_W: i32 = 14;
pub(super) const GAUGE_START_DEG: f32 = 220.0;
pub(super) const GAUGE_SWEEP_DEG: f32 = 100.0;
pub(super) const MARKER_TIP_R: i32 = 131;
pub(super) const MARKER_BASE_R: i32 = 120;
pub(super) const MARKER_HALF_W: i32 = 6;

const fn centered(area: Rectangle, text_y: i32, font: FontToken) -> FieldCfg {
    FieldCfg {
        area,
        text_y,
        align: Align::Center,
        font,
    }
}
pub(super) const FIELD_AVERAGE: FieldCfg = centered(rect(90, 71, 60, 25), 71, FontToken::Huge);
pub(super) const FIELD_AVERAGE_LABEL: FieldCfg = centered(rect(60, 102, 120, 13), 103, LABEL_FONT);
pub(super) const FIELD_STATUS: FieldCfg = centered(rect(27, 115, 186, 28), 123, FontToken::Bold);

// Particles
const fn particle(x: i32, y: i32, w: u32) -> FieldCfg {
    FieldCfg {
        area: rect(x, y, w, 21),
        text_y: y + 2,
        align: Align::Left,
        font: FontToken::Value,
    }
}
pub(super) const FIELD_PM1: FieldCfg = particle(8, 165, 78);
pub(super) const FIELD_PM25: FieldCfg = particle(86, 165, 78);
pub(super) const FIELD_PM10: FieldCfg = particle(164, 165, 76);
pub(super) const FIELD_PM03: FieldCfg = particle(8, 209, 112);
pub(super) const FIELD_PM05: FieldCfg = particle(128, 209, 112);

// 24 h chart
pub(super) const CHART_X: i32 = 12;
pub(super) const CHART_PITCH: i32 = 3;
pub(super) const CHART_BAR_W: i32 = 2;
pub(super) const CHART_BASE_Y: i32 = 306;
pub(super) const CHART_H: i32 = 52;
const fn caption(area: Rectangle, text_y: i32, align: Align) -> FieldCfg {
    FieldCfg {
        area,
        text_y,
        align,
        font: LABEL_FONT,
    }
}
pub(super) const FIELD_COVERAGE: FieldCfg = caption(rect(126, 236, 107, 14), 238, Align::Right);
pub(super) const FIELD_PEAK: FieldCfg = caption(rect(50, 307, 140, 13), 308, Align::Center);

// Signal symbol beside the pressure label
pub(super) const SIGNAL_X: i32 = 217;
pub(super) const SIGNAL_BASE_Y: i32 = 12;
pub(super) const SIGNAL_BARS: i32 = 4;
pub(super) const SIGNAL_BAR_W: i32 = 3;
pub(super) const SIGNAL_PITCH: i32 = 4;

// Startup screen
pub(super) const BOOT_ROW_COUNT: usize = 5;
pub(super) const BOOT_X: i32 = 12;
pub(super) const BOOT_TITLE_Y: i32 = 24;
pub(super) const fn boot_row_y(row: usize) -> i32 {
    70 + row as i32 * 48
}
pub(super) const fn boot_field(row: usize) -> FieldCfg {
    let y = boot_row_y(row) + 18;
    FieldCfg {
        area: rect(BOOT_X, y - 2, 224, 14),
        text_y: y,
        align: Align::Left,
        font: LABEL_FONT,
    }
}
