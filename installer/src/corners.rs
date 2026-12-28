//! Top-down 32-bit Windows DIB, one pixel per u32 (0xAARRGGBB).
//! The artwork and its shadow share a single rounded outline.

pub fn px(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

#[derive(Clone, Copy)]
pub struct Frame {
    pub width: i32,
    pub height: i32,
    pub inset: i32,
    radius: i32,
    shadow_y: i32,
    blur: i32,
}

impl Frame {
    pub fn new(dpi: u32) -> Self {
        let inset = px(24, dpi);
        Self {
            width: px(494, dpi) + 2 * inset,
            height: px(414, dpi) + 2 * inset,
            inset,
            radius: px(18, dpi),
            shadow_y: px(5, dpi),
            blur: px(18, dpi),
        }
    }

    // Signed distance from the pixel center to the rounded card. The offset
    // moves the shadow down without shifting the actual artwork or controls.
    fn distance(self, x: i32, y: i32) -> f32 {
        let center = self.inset + self.radius;
        let dx = (center - x.min(self.width - 1 - x)) as f32 - 0.5;
        let dy = (center - y.min(self.height - 1 - y)) as f32 - 0.5;
        let d = if dx > 0. && dy > 0. {
            (dx * dx + dy * dy).sqrt()
        } else {
            dx.max(dy)
        };
        d - self.radius as f32
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        self.distance(x, y) <= 0.
    }

    pub fn composite(self, pixels: &mut [u32]) {
        let band = self.inset + self.radius;
        for (y, row) in pixels.chunks_exact_mut(self.width as usize).enumerate() {
            let y = y as i32;
            let middle = (band..self.height - band).contains(&y);
            for (x, pixel) in row.iter_mut().enumerate() {
                let x = x as i32;
                // GDI can zero the alpha channel even on opaque text.
                if middle && (self.inset..self.width - self.inset).contains(&x) {
                    *pixel |= 0xff00_0000;
                    continue;
                }
                let edge = self.distance(x, y);
                if edge <= -0.5 {
                    *pixel |= 0xff00_0000;
                    continue;
                }
                let fade = self.distance(x, y - self.shadow_y) / self.blur as f32;
                let t = (0.5 - 0.5 * fade).clamp(0., 1.);
                let shadow = 68. * t * t * (3. - 2. * t);
                if edge >= 0.5 {
                    *pixel = (shadow.round() as u32) << 24;
                    continue;
                }
                let coverage = 0.5 - edge;
                let alpha = (255. * coverage + shadow * (1. - coverage)).round() as u32;
                // UpdateLayeredWindow expects premultiplied BGRA. Only the
                // artwork contributes color over a translucent black shadow.
                *pixel = alpha << 24 | blend(*pixel, 0, (255. * coverage).round() as u32);
            }
        }
    }
}

fn coverage(x: usize, y: usize, radius: f32) -> u32 {
    let dx = radius - x as f32 - 0.5;
    let dy = radius - y as f32 - 0.5;
    let amount = (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0., 1.);
    (255. * amount).round() as u32
}

fn blend(fg: u32, bg: u32, alpha: u32) -> u32 {
    let channel = |shift: u32| {
        let a = (fg >> shift) & 255;
        let b = (bg >> shift) & 255;
        ((a * alpha + b * (255 - alpha) + 127) / 255) << shift
    };
    channel(16) | channel(8) | channel(0)
}

pub fn fill(pixels: &mut [u32], stride: usize, rect: [usize; 4], radius: usize, rgb: u32) {
    let [left, top, right, bottom] = rect;
    let (w, h) = (right - left, bottom - top);
    let r = (radius as f32).min(w.min(h) as f32 / 2.);
    for y in 0..h {
        let start = (top + y) * stride + left;
        let row = &mut pixels[start..start + w];
        let dy = y.min(h - 1 - y);
        let inset = if dy < r as usize { r as usize } else { 0 };
        row[inset..w - inset].fill(rgb);
        for x in 0..inset {
            let alpha = coverage(x, dy, r);
            for i in [x, w - 1 - x] {
                row[i] = blend(rgb, row[i], alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_follows_the_card_and_fades_before_the_bitmap_edge() {
        for dpi in [96, 120, 144, 168, 192] {
            let frame = Frame::new(dpi);
            let (w, h, p) = (frame.width, frame.height, frame.inset);
            let mut pixels = vec![0x00ff8040; (w * h) as usize];
            frame.composite(&mut pixels);
            let at = |x, y| pixels[(y * w + x) as usize];
            let bottom = h - p;
            assert!(frame.contains(w / 2, bottom - 1));
            assert!(!frame.contains(w / 2, bottom));
            assert!(!frame.contains(p, bottom - 1));
            assert_eq!(at(w / 2, bottom - 1), 0xffff8040);
            assert!(at(p, bottom) < at(w / 2, bottom));
            assert!(at(w / 2, bottom) > at(w / 2, p - 1));
            assert!(at(w / 2, bottom) < 0x4000_0000);
            for y in bottom..h - 1 {
                assert!(at(w / 2, y) >= at(w / 2, y + 1));
            }
            assert!((0..w).all(|x| at(x, 0) == 0 && at(x, h - 1) == 0));
            assert!((0..h).all(|y| at(0, y) == 0 && at(w - 1, y) == 0));
            assert!(pixels.iter().any(|p| (1..255).contains(&((p >> 16) & 255))));
            for row in pixels.chunks_exact(w as usize) {
                assert!(row.iter().eq(row.iter().rev()));
                assert!(row.iter().all(|p| p >> 24 >= (p >> 16) & 255));
            }
        }
    }

    #[test]
    fn controls_blend_into_the_artwork_and_stay_inside_their_bounds() {
        let mut pixels = vec![0x102030; 36 * 32];
        fill(&mut pixels, 36, [2, 4, 34, 30], 11, 0xffffff);
        assert_eq!(pixels[4 * 36 + 2], 0x102030);
        assert_eq!(pixels[10 * 36 + 18], 0xffffff);
        assert!(
            pixels[4 * 36..5 * 36]
                .iter()
                .any(|p| *p > 0x102030 && *p < 0xffffff)
        );
        assert!(
            pixels
                .chunks(36)
                .all(|row| row[1] == 0x102030 && row[34] == 0x102030)
        );
        fill(&mut pixels, 36, [0, 0, 2, 5], 3, 0xffffff);
        assert_eq!(pixels[36], 0xffffff);
    }
}
