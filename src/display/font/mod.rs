//! Large text is antialiased: glyphs hold 4-bit coverage and are blended onto
//! black. Small text uses hand-tuned one-bit fonts, since antialiasing blurs
//! strokes that are only a pixel wide.
use embedded_graphics::prelude::*;
use u8g2_fonts::{
    fonts,
    types::{FontColor, VerticalPosition},
    Font, FontRenderer,
};

use super::{scale_color, DisplayColor, FontToken};

mod tables;

static DATA: &[u8] = include_bytes!("glyphs.raw");

/// `left` and `top` place the bitmap relative to the pen on the baseline.
struct Glyph {
    ch: char,
    left: i8,
    top: i8,
    width: u8,
    height: u8,
    advance: u8,
    offset: u16,
}

enum Face {
    Bitmap(FontRenderer),
    Smooth(&'static [Glyph]),
}

// A network name may contain characters that the font lacks.
fn bitmap<F: Font>() -> FontRenderer {
    FontRenderer::new::<F>().with_ignore_unknown_chars(true)
}

fn face(font: FontToken) -> Face {
    match font {
        FontToken::Small => Face::Bitmap(bitmap::<fonts::u8g2_font_helvR08_te>()),
        FontToken::Large => Face::Bitmap(bitmap::<fonts::u8g2_font_helvR12_te>()),
        FontToken::Bold => Face::Smooth(tables::BOLD),
        FontToken::Value => Face::Smooth(tables::VALUE),
        FontToken::Huge => Face::Smooth(tables::HUGE),
    }
}

// Tables are sorted by character. Unknown characters are skipped.
fn glyph(table: &'static [Glyph], ch: char) -> Option<&'static Glyph> {
    let found = table.binary_search_by_key(&ch, |g| g.ch).ok();
    debug_assert!(found.is_some(), "missing glyph {ch:?}");
    found.map(|i| &table[i])
}

pub(super) fn text_width(font: FontToken, text: &str) -> i32 {
    match face(font) {
        Face::Bitmap(renderer) => renderer
            .get_rendered_dimensions(text, Point::zero(), VerticalPosition::Baseline)
            .map_or(0, |d| d.advance.x),
        Face::Smooth(table) => text
            .chars()
            .filter_map(|ch| glyph(table, ch))
            .map(|g| g.advance as i32)
            .sum(),
    }
}

/// Height of digits above the baseline.
pub(super) fn cap_height(font: FontToken) -> i32 {
    match face(font) {
        Face::Bitmap(renderer) => renderer
            .get_rendered_dimensions("0", Point::zero(), VerticalPosition::Baseline)
            .ok()
            .and_then(|d| d.bounding_box)
            .map_or(0, |b| -b.top_left.y),
        Face::Smooth(table) => glyph(table, '0').map_or(0, |g| -(g.top as i32)),
    }
}

pub(super) fn draw_text<D>(
    display: &mut D,
    baseline: Point,
    font: FontToken,
    color: DisplayColor,
    text: &str,
) where
    D: DrawTarget<Color = DisplayColor>,
{
    let table = match face(font) {
        Face::Bitmap(renderer) => {
            let color = FontColor::Transparent(color);
            let _ = renderer.render(text, baseline, VerticalPosition::Baseline, color, display);
            return;
        }
        Face::Smooth(table) => table,
    };
    let shades: [DisplayColor; 16] = core::array::from_fn(|i| scale_color(color, i as u8 * 17));
    let mut pen = baseline;
    for g in text.chars().filter_map(|ch| glyph(table, ch)) {
        let origin = pen + Point::new(g.left as i32, g.top as i32);
        let width = g.width as usize;
        let pixels = (0..width * g.height as usize).filter_map(|i| {
            let byte = DATA[g.offset as usize + i / 2];
            let level = if i % 2 == 0 { byte >> 4 } else { byte & 15 };
            let at = origin + Point::new((i % width) as i32, (i / width) as i32);
            (level > 0).then(|| Pixel(at, shades[level as usize]))
        });
        let _ = display.draw_iter(pixels);
        pen.x += g.advance as i32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables_are_sorted_and_stay_inside_the_data() {
        for table in [tables::BOLD, tables::VALUE, tables::HUGE] {
            assert!(table.windows(2).all(|w| w[0].ch < w[1].ch));
            for g in table {
                let bytes = (g.width as usize * g.height as usize).div_ceil(2);
                assert!(g.offset as usize + bytes <= DATA.len());
            }
        }
    }
}
