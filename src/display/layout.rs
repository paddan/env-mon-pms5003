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
    /// Small caption following the value on its baseline.
    pub suffix: &'static str,
}

const fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

const fn label(x: i32, y: i32, text: &'static str) -> LabelCfg {
    LabelCfg { x, y, text }
}

pub(super) const LABEL_FONT: FontToken = FontToken::Small;

// Static labels
pub(super) const LABELS: [LabelCfg; 8] = [
    label(8, 3, "Temp"),
    label(96, 3, "Fukt"),
    label(162, 3, "Tryck"),
    label(8, 150, "Just nu, µg/m³"),
    label(8, 194, "Partiklar per 0,1 liter"),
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
        suffix: "",
    }
}
pub(super) const FIELD_TEMP: FieldCfg = climate(8, 80);
pub(super) const FIELD_HUM: FieldCfg = climate(96, 60);
pub(super) const FIELD_PRESSURE: FieldCfg = climate(162, 76);

// Gauge. The arc is a shallow slice of a large circle whose centre is lower down.
pub(super) const GAUGE_CENTER: Point = Point::new(120, 188);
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
        suffix: "",
    }
}
pub(super) const FIELD_AVERAGE: FieldCfg = centered(rect(90, 75, 60, 25), 75, FontToken::Huge);
pub(super) const FIELD_AVERAGE_LABEL: FieldCfg = centered(rect(60, 100, 120, 14), 101, LABEL_FONT);
pub(super) const FIELD_STATUS: FieldCfg = centered(rect(27, 114, 186, 28), 122, FontToken::Bold);

// Particles
const fn particle(x: i32, y: i32, w: u32, suffix: &'static str) -> FieldCfg {
    FieldCfg {
        area: rect(x, y, w, 21),
        text_y: y + 2,
        align: Align::Left,
        font: FontToken::Value,
        suffix,
    }
}
pub(super) const FIELD_PM1: FieldCfg = particle(8, 165, 78, "PM1");
pub(super) const FIELD_PM25: FieldCfg = particle(86, 165, 78, "PM2.5");
pub(super) const FIELD_PM10: FieldCfg = particle(164, 165, 76, "PM10");
pub(super) const FIELD_PM03: FieldCfg = particle(8, 209, 112, "PM0.3");
pub(super) const FIELD_PM05: FieldCfg = particle(128, 209, 112, "PM0.5");
pub(super) const SUFFIX_GAP: i32 = 4;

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
        suffix: "",
    }
}
pub(super) const FIELD_COVERAGE: FieldCfg = caption(rect(126, 236, 107, 14), 238, Align::Right);
pub(super) const FIELD_PEAK: FieldCfg = caption(rect(50, 307, 140, 13), 308, Align::Center);
