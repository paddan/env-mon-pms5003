// Local coordinates are translated from screen space. Track one changed span
// per scanline so moving a needle doesn't resend the whole bounding box.
use super::{DisplayColor, BG_COLOR};
use core::convert::Infallible;
use embedded_graphics::{prelude::*, primitives::Rectangle};

pub(super) struct Buffer<const N: usize, const H: usize> {
    area: Rectangle,
    pub(super) pixels: [DisplayColor; N],
    spans: [(usize, usize); H],
}
impl<const N: usize, const H: usize> Buffer<N, H> {
    pub fn new(area: Rectangle) -> Self {
        assert!(
            area.size.height as usize <= H && (area.size.width * area.size.height) as usize <= N
        );
        Self {
            area,
            pixels: [BG_COLOR; N],
            spans: [(usize::MAX, 0); H],
        }
    }
    pub fn flush<D: DrawTarget<Color = DisplayColor>>(&mut self, display: &mut D) {
        let w = self.area.size.width as usize;
        for (y, span) in self.spans.iter_mut().enumerate() {
            let (left, right) = *span;
            if right > left {
                let area = Rectangle::new(
                    self.area.top_left + Point::new(left as i32, y as i32),
                    Size::new((right - left) as u32, 1),
                );
                let _ = display.fill_contiguous(
                    &area,
                    self.pixels[y * w + left..y * w + right].iter().copied(),
                );
                *span = (usize::MAX, 0);
            }
        }
    }
    pub fn send_all<D: DrawTarget<Color = DisplayColor>>(&self, display: &mut D) {
        let n = (self.area.size.width * self.area.size.height) as usize;
        let _ = display.fill_contiguous(&self.area, self.pixels[..n].iter().copied());
    }
}
impl<const N: usize, const H: usize> Dimensions for Buffer<N, H> {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}
impl<const N: usize, const H: usize> DrawTarget for Buffer<N, H> {
    type Color = DisplayColor;
    type Error = Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<DisplayColor>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, color) in pixels {
            let p = p - self.area.top_left;
            if (p.x as u32) < self.area.size.width && (p.y as u32) < self.area.size.height {
                let (x, y) = (p.x as usize, p.y as usize);
                self.pixels[y * self.area.size.width as usize + x] = color;
                let span = &mut self.spans[y];
                span.0 = span.0.min(x);
                span.1 = span.1.max(x + 1);
            }
        }
        Ok(())
    }
}
