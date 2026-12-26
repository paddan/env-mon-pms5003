use embedded_graphics::{prelude::*, primitives::Rectangle};
use micromath::F32Ext;

use crate::air_quality::{EuAqiBand, SCALE_STEPS_PER_BAND};

use super::{
    buffer::Buffer,
    layout::{
        GAUGE_BAND_W, GAUGE_CENTER, GAUGE_RADIUS, GAUGE_START_DEG, GAUGE_SWEEP_DEG, MARKER_BASE_R,
        MARKER_HALF_W, MARKER_TIP_R,
    },
    DisplayCache, DisplayColor, BG_COLOR, TEXT_WHITE,
};

const BANDS: usize = 6;
const BAND_COLORS: [DisplayColor; BANDS] = [
    DisplayColor::new(0, 54, 8),
    DisplayColor::new(12, 63, 0),
    DisplayColor::new(31, 58, 0),
    DisplayColor::new(31, 34, 0),
    DisplayColor::new(31, 4, 4),
    DisplayColor::new(23, 0, 0),
];
const DIM_ALPHA: u8 = 115;

pub(super) fn band_color(band: EuAqiBand) -> DisplayColor {
    BAND_COLORS[band as usize]
}

/// Band colour lifted for text, since deep red is hard to read on black.
pub(super) fn band_text_color(band: EuAqiBand) -> DisplayColor {
    let c = band_color(band);
    DisplayColor::new(
        (c.r() + 6).min(31),
        (c.g() + 12).min(63),
        (c.b() + 6).min(31),
    )
}

/// Draws six equally wide segments with the active one at full brightness.
pub(super) fn draw_gauge_scale<D>(display: &mut D, active: Option<EuAqiBand>)
where
    D: DrawTarget<Color = DisplayColor>,
{
    // Distances use 1/16 pixel and the segment edges are unit vectors x 1024.
    const UNIT: i32 = 16;
    let edges: [(i32, i32); BANDS + 1] = core::array::from_fn(|i| {
        let (sin, cos) = sin_cos(GAUGE_START_DEG + i as f32 * GAUGE_SWEEP_DEG / BANDS as f32);
        (round_to_i32(cos * 1024.0), round_to_i32(sin * 1024.0))
    });
    let colors: [DisplayColor; BANDS] = core::array::from_fn(|i| {
        if active.is_some_and(|band| band as usize == i) {
            BAND_COLORS[i]
        } else {
            scale_color(BAND_COLORS[i], DIM_ALPHA)
        }
    });
    let half = GAUGE_BAND_W / 2;
    let outer = GAUGE_RADIUS + half + 1;
    let inner = GAUGE_RADIUS - half - 1;
    let mut row = [BG_COLOR; 240];
    for y in -outer..0 {
        let mut start = None;
        for x in -outer..=outer {
            let r2 = x * x + y * y;
            let mut color = None;
            if r2 >= inner * inner && r2 <= outer * outer {
                // Signed distance to each segment edge, positive once passed.
                let distance = |(cos, sin): (i32, i32)| (y * cos - x * sin) * UNIT / 1024;
                let passed = edges.iter().filter(|e| distance(**e) > 0).count();
                if (1..=BANDS).contains(&passed) {
                    let gap = distance(edges[passed - 1]).min(-distance(edges[passed]));
                    let r = ((r2 * UNIT * UNIT) as u32).isqrt() as i32;
                    let radial = half * UNIT + UNIT / 2 - (r - GAUGE_RADIUS * UNIT).abs();
                    let cover = radial.min(gap - UNIT / 2).clamp(0, UNIT);
                    color = Some(scale_color(colors[passed - 1], (cover * 255 / UNIT) as u8));
                }
            }
            if let Some(color) = color {
                let left = *start.get_or_insert(x);
                row[(x - left) as usize] = color;
            }
            if color.is_none() || x == outer {
                if let Some(left) = start.take() {
                    let n = (x - left) as usize + color.is_some() as usize;
                    let area =
                        Rectangle::new(GAUGE_CENTER + Point::new(left, y), Size::new(n as u32, 1));
                    let _ = display.fill_contiguous(&area, row[..n].iter().copied());
                }
            }
        }
    }
}

/// Moves the marker one eased step towards the cached target.
pub(super) fn update_marker<D>(display: &mut D, cache: &mut DisplayCache)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let next = match (cache.marker, cache.marker_target) {
        (Some(old), Some(new)) if cache.animate => {
            // Ease out over a handful of frames. Always advance at least one step.
            let step = old.abs_diff(new).div_ceil(3);
            Some(if new >= old { old + step } else { old - step })
        }
        (_, target) => target,
    };
    if cache.marker != next {
        if let Some(old) = cache.marker {
            draw_marker(display, old, BG_COLOR);
        }
        if let Some(new) = next {
            draw_marker(display, new, TEXT_WHITE);
        }
        cache.marker = next;
    }
}

// Only the triangle's own pixels are sent, never the box around it, because
// the box reaches into the arc.
fn draw_marker<D: DrawTarget<Color = DisplayColor>>(
    display: &mut D,
    position: u16,
    color: DisplayColor,
) {
    let full = (BANDS as u16 * SCALE_STEPS_PER_BAND) as f32;
    let angle = GAUGE_START_DEG + position as f32 / full * GAUGE_SWEEP_DEG;
    let (sin, cos) = sin_cos(angle);
    let at = |r: i32, side: i32| {
        let (r, side) = (r as f32, side as f32);
        GAUGE_CENTER
            + Point::new(
                round_to_i32(r * cos - side * sin),
                round_to_i32(r * sin + side * cos),
            )
    };
    let tip = at(MARKER_TIP_R, 0);
    let left = at(MARKER_BASE_R, -MARKER_HALF_W);
    let right = at(MARKER_BASE_R, MARKER_HALF_W);
    let min = tip.component_min(left).component_min(right);
    let max = tip.component_max(left).component_max(right);
    let mut buffer = Buffer::<400, 20>::new(Rectangle::with_corners(min, max));
    fill_triangle_aa(&mut buffer, tip, left, right, color);
    buffer.flush(display);
}

fn sin_cos(deg: f32) -> (f32, f32) {
    let rad = deg * (core::f32::consts::PI / 180.0);
    (F32Ext::sin(rad), F32Ext::cos(rad))
}

fn fill_triangle_aa<D>(display: &mut D, a: Point, b: Point, c: Point, color: DisplayColor)
where
    D: DrawTarget<Color = DisplayColor>,
{
    let min = a.component_min(b).component_min(c);
    let max = a.component_max(b).component_max(c);
    let sample_offsets = [1, 3];

    for y in min.y..=max.y {
        for x in min.x..=max.x {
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
            let _ = Pixel(Point::new(x, y), scale_color(color, alpha)).draw(display);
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

fn scale_color(color: DisplayColor, alpha: u8) -> DisplayColor {
    let a = alpha as u16;
    DisplayColor::new(
        ((color.r() as u16 * a) / 255) as u8,
        ((color.g() as u16 * a) / 255) as u8,
        ((color.b() as u16 * a) / 255) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::layout::{FIELD_AVERAGE, FIELD_AVERAGE_LABEL, FIELD_STATUS};

    type Screen = Buffer<48000, 200>;
    fn screen() -> Screen {
        Buffer::new(Rectangle::new(Point::zero(), Size::new(240, 200)))
    }

    #[test]
    fn marker_sweep_and_disconnect_restore_every_pixel() {
        let mut screen = screen();
        draw_gauge_scale(&mut screen, None);
        for field in [FIELD_AVERAGE, FIELD_AVERAGE_LABEL, FIELD_STATUS] {
            let _ = screen.fill_solid(&field.area, TEXT_WHITE);
        }
        let initial = screen.pixels;
        let mut cache = DisplayCache::new();
        for position in (0..=600).map(Some).chain([None]) {
            cache.marker_target = position;
            update_marker(&mut screen, &mut cache);
        }
        assert!(screen.pixels == initial);
    }
    #[test]
    fn active_segment_changes_without_leaving_traces() {
        let mut changed = screen();
        draw_gauge_scale(&mut changed, Some(EuAqiBand::ExtremelyPoor));
        draw_gauge_scale(&mut changed, Some(EuAqiBand::Good));
        let mut fresh = screen();
        draw_gauge_scale(&mut fresh, Some(EuAqiBand::Good));
        assert!(changed.pixels == fresh.pixels);
        let lit = |c| fresh.pixels.contains(&c);
        assert!(lit(BAND_COLORS[0]) && !lit(BAND_COLORS[5]));
    }
    #[test]
    fn animation_converges_and_stale_data_removes_marker_immediately() {
        let mut screen = screen();
        let mut cache = DisplayCache::animated();
        for target in [1, 599, 1, 250] {
            cache.marker_target = Some(target);
            for _ in 0..20 {
                update_marker(&mut screen, &mut cache);
            }
            assert_eq!(cache.marker, Some(target));
        }
        cache.marker_target = None;
        update_marker(&mut screen, &mut cache);
        assert_eq!(cache.marker, None);
        assert!(screen.pixels.iter().all(|p| *p == BG_COLOR));
    }
}
