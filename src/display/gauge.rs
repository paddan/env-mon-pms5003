use embedded_graphics::{
    prelude::*,
    primitives::{Circle, PrimitiveStyle, Rectangle},
};
use micromath::F32Ext;

use crate::air_quality::ratio_from_pm25;

use super::{
    buffer::Buffer, buffered_text, centered_status_text_pos, status_text_clear_rect, DisplayCache,
    DisplayColor, TextStyleCfg, BG_COLOR, TEXT_WHITE,
};

// ===== Gauge appearance config =====
const LIME: DisplayColor = DisplayColor::new(12, 63, 0);
const GREEN: DisplayColor = DisplayColor::new(0, 54, 8);
const ORANGE: DisplayColor = DisplayColor::new(31, 34, 0);
const RED: DisplayColor = DisplayColor::new(31, 4, 4);
const DEEP_RED: DisplayColor = DisplayColor::new(23, 0, 0);

const GAUGE_CENTER: Point = Point::new(120, 154);
const GAUGE_DIAMETER: u32 = 190;
const GAUGE_START_DEG: f32 = 180.0;
const GAUGE_TOTAL_SWEEP_DEG: f32 = 180.0;

const GAUGE_BAND_OUTER_W: u32 = 18;
const GAUGE_BAND_EDGE_W: u32 = 14;
const GAUGE_BAND_FILL_W: u32 = 10;
const GAUGE_BAND_HIGHLIGHT_W: u32 = 6;
const GAUGE_COLOR_BLEND_SPAN_DEG: f32 = 30.0;

const GAUGE_REF_DIAMETER: i32 = 190;
const GAUGE_POINTER_LENGTH_FACTOR: f32 = 1.15;
const GAUGE_NEEDLE_INNER_R_BASE: i32 = 2;
const GAUGE_NEEDLE_OUTER_R_BASE: i32 = 70;
const GAUGE_NEEDLE_W_BASE: i32 = 4;
const GAUGE_NEEDLE_COLOR: DisplayColor = DisplayColor::new(24, 56, 24);
const GAUGE_HUB_D_BASE: u32 = 10;
const GAUGE_HUB_COLOR: DisplayColor = TEXT_WHITE;
const GAUGE_ARROW_LEN_BASE: i32 = 11;
const GAUGE_ARROW_HALF_W_BASE: i32 = 6;
const GAUGE_ARROW_TIP_OFFSET_BASE: i32 = 3;

const STYLE_STATUS_TEXT: TextStyleCfg = TextStyleCfg {
    font: super::FontToken::Medium,
    color: TEXT_WHITE,
};

#[derive(Copy, Clone)]
struct GaugeSegmentCfg {
    sweep_deg: f32,
    color: DisplayColor,
}

const GAUGE_SEGMENTS: [GaugeSegmentCfg; 6] = [
    GaugeSegmentCfg {
        sweep_deg: 5.0,
        color: GREEN,
    },
    GaugeSegmentCfg {
        sweep_deg: 10.0,
        color: LIME,
    },
    GaugeSegmentCfg {
        sweep_deg: 35.0,
        color: super::YELLOW,
    },
    GaugeSegmentCfg {
        sweep_deg: 40.0,
        color: ORANGE,
    },
    GaugeSegmentCfg {
        sweep_deg: 50.0,
        color: RED,
    },
    GaugeSegmentCfg {
        sweep_deg: 40.0,
        color: DEEP_RED,
    },
];
// ===== End gauge appearance config =====

pub(super) fn draw_gauge_scale<D>(display: &mut D)
where
    D: DrawTarget<Color = DisplayColor>,
{
    // A single annulus pass replaces four full arc scans per gradient step.
    let colors: [DisplayColor; 181] =
        core::array::from_fn(|i| gauge_gradient_color(i as f32 / 180.0));
    let radius = GAUGE_DIAMETER as i32 / 2;
    let outer = radius + GAUGE_BAND_OUTER_W as i32 / 2;
    let mut row = [BG_COLOR; 240];
    for y in 0..=outer {
        let mut start = None;
        for x in -outer..=outer {
            let r2 = x * x + y * y;
            let inside = |width: u32| {
                let half = width as i32 / 2;
                r2 >= (radius - half).pow(2) && r2 < (radius + half).pow(2)
            };
            if inside(GAUGE_BAND_OUTER_W) {
                let angle = F32Ext::atan2(y as f32, (-x) as f32).to_degrees();
                let color = colors[round_to_i32(angle).clamp(0, 180) as usize];
                let left = *start.get_or_insert(x);
                row[(x - left) as usize] = if inside(GAUGE_BAND_HIGHLIGHT_W) {
                    brighten(color, 4)
                } else if inside(GAUGE_BAND_FILL_W) {
                    color
                } else if inside(GAUGE_BAND_EDGE_W) {
                    darken(color, 5)
                } else {
                    darken(color, 8)
                };
            } else if let Some(left) = start.take() {
                let n = (x - left) as usize;
                let area =
                    Rectangle::new(GAUGE_CENTER + Point::new(left, -y), Size::new(n as u32, 1));
                let _ = display.fill_contiguous(&area, row[..n].iter().copied());
            }
        }
    }
}

pub(super) fn update_status_if_changed<D>(
    display: &mut D,
    cache: &mut DisplayCache,
    text: &str,
    pm25: Option<u16>,
) where
    D: DrawTarget<Color = DisplayColor>,
{
    let target = pm25.map(|v| v.min(crate::air_quality::PM25_SCALE_MAX_UGM3));
    if cache.status_text.as_str() != text || cache.status_pm25 != target {
        cache.status_pm25 = target;
        let value_style = TextStyleCfg {
            font: STYLE_STATUS_TEXT.font,
            color: pm25
                .map(|value| brighten(gauge_gradient_color(ratio_from_pm25(value)), 6))
                .unwrap_or(TEXT_WHITE),
        };
        let font = value_style.font;

        let text_pos = centered_status_text_pos(font, text, GAUGE_CENTER);
        buffered_text(
            display,
            status_text_clear_rect(font, GAUGE_CENTER),
            text_pos,
            value_style,
            text,
        );
        cache.status_text.clear();
        let _ = cache.status_text.push_str(text); // String<28> fits all level_text_sv strings (max 27 bytes)
    }

    let next = match (cache.needle, target) {
        (Some(old), Some(new)) if cache.animate => {
            // Ease out over a handful of frames. Always advance at least one degree.
            let step = old.abs_diff(new).div_ceil(3);
            Some(if new >= old { old + step } else { old - step })
        }
        _ => target,
    };
    if cache.needle != next {
        let angle = |v| gauge_angle(ratio_from_pm25(v));
        redraw_needle(display, cache.needle.map(angle), next.map(angle));
        cache.needle = next;
    }
}

// The needle stays within the black centre. Erase its exact old footprint
// in RAM, then composite the new needle before sending any changed rows.
fn redraw_needle<D: DrawTarget<Color = DisplayColor>>(
    display: &mut D,
    prev: Option<f32>,
    next: Option<f32>,
) {
    let area = Rectangle::new(GAUGE_CENTER - Point::new(86, 86), Size::new(173, 96));
    let mut buf = Buffer::<{ 173 * 96 }, 96>::new(area);
    if let Some(angle) = prev {
        draw_status_needle(&mut buf, angle, true);
    }
    if let Some(angle) = next {
        draw_status_needle(&mut buf, angle, false);
    }
    buf.flush(display);
}

fn draw_status_needle<D>(display: &mut D, angle_deg: f32, erase: bool)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let color = if erase { BG_COLOR } else { GAUGE_NEEDLE_COLOR };
    let inner_r = gauge_scale_i32(GAUGE_NEEDLE_INNER_R_BASE);
    let outer_r = pointer_outer_radius(inner_r);
    let arrow_len = gauge_scale_i32(GAUGE_ARROW_LEN_BASE);
    let arrow_half_w = gauge_scale_i32(GAUGE_ARROW_HALF_W_BASE);
    let arrow_tip_offset = gauge_scale_i32(GAUGE_ARROW_TIP_OFFSET_BASE);

    let (start, shaft_end, tip, left, right) = needle_geometry(
        angle_deg,
        inner_r,
        outer_r,
        arrow_len,
        arrow_half_w,
        arrow_tip_offset,
    );

    draw_capsule_aa(
        display,
        start,
        shaft_end,
        gauge_scale_i32_nonzero(GAUGE_NEEDLE_W_BASE),
        color,
    );
    fill_triangle_aa(display, tip, left, right, color);

    let _ = Circle::with_center(GAUGE_CENTER, gauge_scale_u32_nonzero(GAUGE_HUB_D_BASE))
        .into_styled(PrimitiveStyle::with_fill(if erase {
            BG_COLOR
        } else {
            GAUGE_HUB_COLOR
        }))
        .draw(display);
}

fn gauge_angle(ratio: f32) -> f32 {
    GAUGE_START_DEG + ratio.clamp(0.0, 1.0) * GAUGE_TOTAL_SWEEP_DEG
}

fn gauge_scale_i32(base: i32) -> i32 {
    ((base * GAUGE_DIAMETER as i32) + (GAUGE_REF_DIAMETER / 2)) / GAUGE_REF_DIAMETER
}

fn gauge_scale_i32_nonzero(base: i32) -> i32 {
    gauge_scale_i32(base).max(1)
}

fn gauge_scale_u32_nonzero(base: u32) -> u32 {
    let scaled =
        ((base as i32 * GAUGE_DIAMETER as i32) + (GAUGE_REF_DIAMETER / 2)) / GAUGE_REF_DIAMETER;
    scaled.max(1) as u32
}

fn pointer_outer_radius(inner_r: i32) -> i32 {
    let gauge_r = (GAUGE_DIAMETER as i32) / 2;
    let min_outer = inner_r + 1;
    let base_outer = gauge_scale_i32(GAUGE_NEEDLE_OUTER_R_BASE);
    let desired_outer = round_to_i32(base_outer as f32 * GAUGE_POINTER_LENGTH_FACTOR.max(0.1));
    let max_outer = gauge_r - GAUGE_BAND_OUTER_W as i32 / 2 - GAUGE_ARROW_TIP_OFFSET_BASE - 2;

    desired_outer.clamp(min_outer, max_outer.max(min_outer))
}

fn polar_point(center: Point, radius: i32, angle_deg: f32) -> Point {
    let rad = angle_deg * (core::f32::consts::PI / 180.0);
    let x = center.x + round_to_i32((radius as f32) * F32Ext::cos(rad));
    let y = center.y + round_to_i32((radius as f32) * F32Ext::sin(rad));
    Point::new(x, y)
}

fn needle_geometry(
    angle_deg: f32,
    inner_r: i32,
    outer_r: i32,
    arrow_len: i32,
    arrow_half_w: i32,
    arrow_tip_offset: i32,
) -> (Point, Point, Point, Point, Point) {
    let start = polar_point(GAUGE_CENTER, inner_r, angle_deg);
    let base = polar_point(GAUGE_CENTER, outer_r - arrow_len, angle_deg);
    let tip = polar_point(GAUGE_CENTER, outer_r + arrow_tip_offset, angle_deg);
    let left = polar_point(base, arrow_half_w, angle_deg + 90.0);
    let right = polar_point(base, arrow_half_w, angle_deg - 90.0);
    (start, base, tip, left, right)
}

fn draw_capsule_aa<D>(display: &mut D, start: Point, end: Point, width: i32, color: DisplayColor)
where
    D: DrawTarget<Color = DisplayColor>,
{
    // Twice-pixel coordinates keep half-pixel sample centres exact. Compare
    // squared distances first so only the one-pixel fringe needs a square root.
    let pad = width / 2 + 1;
    let v = end - start;
    let len2 = v.x * v.x + v.y * v.y;
    let outer2 = (width + 1).pow(2);
    let inner2 = (width - 1).pow(2);
    for y in start.y.min(end.y) - pad..=start.y.max(end.y) + pad {
        for x in start.x.min(end.x) - pad..=start.x.max(end.x) + pad {
            let dx = 2 * (x - start.x) + 1;
            let dy = 2 * (y - start.y) + 1;
            let dot = dx * v.x + dy * v.y;
            let (num, den) = if dot <= 0 {
                (dx * dx + dy * dy, 1)
            } else if dot >= 2 * len2 {
                ((dx - 2 * v.x).pow(2) + (dy - 2 * v.y).pow(2), 1)
            } else {
                ((dx * v.y - dy * v.x).pow(2), len2)
            };
            if num >= outer2 * den {
                continue;
            }
            let alpha = if num <= inner2 * den {
                255
            } else {
                let dist = ((num as u32 * 4096) / den as u32).isqrt();
                (((width + 1) as u32 * 64 - dist) * 255 / 128).min(255) as u8
            };
            draw_pixel_safe(display, Point::new(x, y), scale_color(color, alpha));
        }
    }
}

fn fill_triangle_aa<D>(display: &mut D, a: Point, b: Point, c: Point, color: DisplayColor)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let min_x = a.x.min(b.x).min(c.x);
    let max_x = a.x.max(b.x).max(c.x);
    let min_y = a.y.min(b.y).min(c.y);
    let max_y = a.y.max(b.y).max(c.y);
    let sample_offsets = [1, 3];

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let mut covered = 0u8;
            for sy in sample_offsets {
                for sx in sample_offsets {
                    if point_in_triangle(4 * x + sx, 4 * y + sy, a, b, c) {
                        covered += 1;
                    }
                }
            }

            if covered == 0 {
                continue;
            }

            let alpha = (covered as u16 * 255 / 4) as u8;
            draw_pixel_safe(display, Point::new(x, y), scale_color(color, alpha));
        }
    }
}

fn point_in_triangle(px: i32, py: i32, a: Point, b: Point, c: Point) -> bool {
    let w0 = edge_fn(b, c, px, py);
    let w1 = edge_fn(c, a, px, py);
    let w2 = edge_fn(a, b, px, py);
    let has_neg = w0 < 0 || w1 < 0 || w2 < 0;
    let has_pos = w0 > 0 || w1 > 0 || w2 > 0;
    !(has_neg && has_pos)
}

// Four subpixel samples per pixel on a quarter-pixel grid.
fn edge_fn(a: Point, b: Point, px: i32, py: i32) -> i32 {
    (px - 4 * a.x) * (b.y - a.y) - (py - 4 * a.y) * (b.x - a.x)
}

fn round_to_i32(v: f32) -> i32 {
    if v >= 0.0 {
        (v + 0.5) as i32
    } else {
        (v - 0.5) as i32
    }
}

fn gauge_gradient_color(ratio: f32) -> DisplayColor {
    let mut accum = 0.0f32;
    let total = gauge_total_span_deg();
    let target = ratio.clamp(0.0, 1.0) * total;
    let blend_half = (GAUGE_COLOR_BLEND_SPAN_DEG * 0.5).max(0.1);

    for (idx, seg) in GAUGE_SEGMENTS.iter().enumerate() {
        let seg_span = seg.sweep_deg.abs();
        let seg_end = accum + seg_span;

        if idx + 1 < GAUGE_SEGMENTS.len() {
            let blend_start = (seg_end - blend_half).max(accum);
            let blend_end = (seg_end + blend_half).min(total);

            if target >= blend_start && target <= blend_end {
                let next = GAUGE_SEGMENTS[idx + 1].color;
                let denom = (blend_end - blend_start).max(0.001);
                let t = ((target - blend_start) / denom).clamp(0.0, 1.0);
                return lerp_color(seg.color, next, t);
            }
        }

        if target <= seg_end {
            return seg.color;
        }

        accum = seg_end;
    }

    RED
}

fn gauge_total_span_deg() -> f32 {
    GAUGE_SEGMENTS
        .iter()
        .fold(0.0f32, |sum, seg| sum + seg.sweep_deg.abs())
        .max(1.0)
}

fn lerp_color(a: DisplayColor, b: DisplayColor, t: f32) -> DisplayColor {
    let clamped_t = t.clamp(0.0, 1.0);
    DisplayColor::new(
        lerp_u5(a.r(), b.r(), clamped_t),
        lerp_u6(a.g(), b.g(), clamped_t),
        lerp_u5(a.b(), b.b(), clamped_t),
    )
}

fn lerp_u5(a: u8, b: u8, t: f32) -> u8 {
    round_to_i32(a as f32 + (b as f32 - a as f32) * t).clamp(0, 31) as u8
}

fn lerp_u6(a: u8, b: u8, t: f32) -> u8 {
    round_to_i32(a as f32 + (b as f32 - a as f32) * t).clamp(0, 63) as u8
}

fn draw_pixel_safe<D>(display: &mut D, p: Point, color: DisplayColor)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let bounds = display.bounding_box();
    let right = bounds.top_left.x + bounds.size.width as i32;
    let bottom = bounds.top_left.y + bounds.size.height as i32;

    if p.x < bounds.top_left.x || p.y < bounds.top_left.y || p.x >= right || p.y >= bottom {
        return;
    }

    let _ = Pixel(p, color).draw(display);
}

fn scale_color(color: DisplayColor, alpha: u8) -> DisplayColor {
    let a = alpha as u16;
    DisplayColor::new(
        ((color.r() as u16 * a) / 255) as u8,
        ((color.g() as u16 * a) / 255) as u8,
        ((color.b() as u16 * a) / 255) as u8,
    )
}

fn darken(color: DisplayColor, amount: u8) -> DisplayColor {
    let g_amount = amount.saturating_mul(2);
    DisplayColor::new(
        color.r().saturating_sub(amount),
        color.g().saturating_sub(g_amount),
        color.b().saturating_sub(amount),
    )
}

fn brighten(color: DisplayColor, amount: u8) -> DisplayColor {
    let g_amount = amount.saturating_mul(2);
    DisplayColor::new(
        color.r().saturating_add(amount).min(31),
        color.g().saturating_add(g_amount).min(63),
        color.b().saturating_add(amount).min(31),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sweep_and_disconnect_restore_every_scale_pixel() {
        let area = Rectangle::new(Point::new(0, 40), Size::new(240, 130));
        let mut screen = Buffer::<31200, 130>::new(area);
        draw_gauge_scale(&mut screen);
        let initial = screen.pixels;
        let mut prev = None;
        for deg in 180..=360 {
            let next = Some(deg as f32);
            redraw_needle(&mut screen, prev, next);
            prev = next;
        }
        redraw_needle(&mut screen, prev, None);
        assert!(screen.pixels == initial);
    }
    #[test]
    fn animation_converges_and_stale_data_removes_needle_immediately() {
        let mut screen =
            Buffer::<48000, 200>::new(Rectangle::new(Point::zero(), Size::new(240, 200)));
        let mut cache = DisplayCache::animated();
        for target in [0, u16::MAX, 0, 45] {
            for _ in 0..16 {
                update_status_if_changed(&mut screen, &mut cache, "TEST", Some(target));
                if !cache.is_animating() {
                    break;
                }
            }
            assert_eq!(cache.needle, Some(target.min(180)));
        }
        update_status_if_changed(&mut screen, &mut cache, "TEST", Some(160));
        assert!(cache.is_animating());
        update_status_if_changed(&mut screen, &mut cache, "INGEN DATA", None);
        assert_eq!(cache.needle, None);
    }
}
