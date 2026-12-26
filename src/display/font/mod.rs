//! Antialiased text. Glyphs hold 4-bit coverage and are blended onto black.
use embedded_graphics::prelude::*;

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

fn glyphs(font: FontToken) -> &'static [Glyph] {
    match font {
        FontToken::Small => tables::SMALL,
        FontToken::Large => tables::LARGE,
        FontToken::Bold => tables::BOLD,
        FontToken::Value => tables::VALUE,
        FontToken::Huge => tables::HUGE,
    }
}

// Tables are sorted by character. Unknown characters are skipped.
fn glyph(font: FontToken, ch: char) -> Option<&'static Glyph> {
    let table = glyphs(font);
    let found = table.binary_search_by_key(&ch, |g| g.ch).ok();
    debug_assert!(found.is_some(), "missing glyph {ch:?}");
    found.map(|i| &table[i])
}

pub(super) fn text_width(font: FontToken, text: &str) -> i32 {
    text.chars()
        .filter_map(|ch| glyph(font, ch))
        .map(|g| g.advance as i32)
        .sum()
}

/// Height of digits above the baseline.
pub(super) fn cap_height(font: FontToken) -> i32 {
    glyph(font, '0').map_or(0, |g| -(g.top as i32))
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
    let shades: [DisplayColor; 16] = core::array::from_fn(|i| scale_color(color, i as u8 * 17));
    let mut pen = baseline;
    for g in text.chars().filter_map(|ch| glyph(font, ch)) {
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
        for font in [
            FontToken::Small,
            FontToken::Large,
            FontToken::Bold,
            FontToken::Value,
            FontToken::Huge,
        ] {
            let table = glyphs(font);
            assert!(table.windows(2).all(|w| w[0].ch < w[1].ch));
            for g in table {
                let bytes = (g.width as usize * g.height as usize).div_ceil(2);
                assert!(g.offset as usize + bytes <= DATA.len());
            }
        }
    }
}
