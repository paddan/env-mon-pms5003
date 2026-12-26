use embedded_graphics::prelude::*;
use u8g2_fonts::{
    fonts,
    types::{FontColor, VerticalPosition},
    FontRenderer,
};

use super::{DisplayColor, FontToken};

// Single source of truth for FontToken -> concrete u8g2 font mapping.
macro_rules! with_font {
    ($font:expr, $renderer:ident, $body:block) => {{
        match $font {
            FontToken::Small => {
                let $renderer = FontRenderer::new::<fonts::u8g2_font_helvR08_te>()
                    .with_ignore_unknown_chars(true);
                $body
            }
            FontToken::Large => {
                let $renderer = FontRenderer::new::<fonts::u8g2_font_helvR12_te>()
                    .with_ignore_unknown_chars(true);
                $body
            }
            FontToken::Bold => {
                let $renderer = FontRenderer::new::<fonts::u8g2_font_helvB18_te>()
                    .with_ignore_unknown_chars(true);
                $body
            }
            FontToken::Huge => {
                let $renderer = FontRenderer::new::<fonts::u8g2_font_helvB24_tn>()
                    .with_ignore_unknown_chars(true);
                $body
            }
        }
    }};
}

pub(super) fn text_width(font: FontToken, text: &str) -> i32 {
    let dims = with_font!(font, renderer, {
        renderer.get_rendered_dimensions(text, Point::zero(), VerticalPosition::Baseline)
    });
    dims.map(|d| d.advance.x.max(0)).unwrap_or(0)
}

/// Height of capitals and digits above the baseline.
pub(super) fn cap_height(font: FontToken) -> i32 {
    with_font!(font, renderer, {
        renderer.get_rendered_dimensions("0", Point::zero(), VerticalPosition::Baseline)
    })
    .ok()
    .and_then(|d| d.bounding_box)
    .map_or(0, |b| -b.top_left.y)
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
    with_font!(font, renderer, {
        let _ = renderer.render(
            text,
            baseline,
            VerticalPosition::Baseline,
            FontColor::Transparent(color),
            display,
        );
    });
}
