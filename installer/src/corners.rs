//! Top-down 32-bit Windows DIB, one pixel per u32 (0xAARRGGBB).
//! Evaluate coverage only in the four corners. The rest is a solid span.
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

pub fn mask_window(pixels: &mut [u32], stride: usize, radius: usize) {
    // GDI can zero the alpha byte even when painting opaque text.
    for pixel in &mut *pixels {
        *pixel |= 0xff00_0000;
    }
    let h = pixels.len() / stride;
    let r = radius.min(h / 2).min(stride / 2);
    for y in 0..r {
        for x in 0..r {
            let alpha = coverage(x, y, r as f32);
            for row in [y, h - 1 - y] {
                for col in [x, stride - 1 - x] {
                    let pixel = &mut pixels[row * stride + col];
                    // UpdateLayeredWindow expects premultiplied colors.
                    *pixel = alpha << 24 | blend(*pixel, 0, alpha);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_have_symmetric_premultiplied_transparency_at_each_scale() {
        for r in [18, 23, 27, 36] {
            let w = 2 * r + 5;
            let mut pixels = vec![0x00ff8040; w * w];
            mask_window(&mut pixels, w, r);
            assert_eq!(pixels[0], 0);
            assert_eq!(pixels[w * r + r], 0xffff8040);
            assert!(pixels.iter().any(|p| (1..255).contains(&(p >> 24))));
            for (i, &pixel) in pixels.iter().enumerate() {
                assert_eq!(pixel, pixels[pixels.len() - 1 - i]);
                assert_eq!(pixel >> 24, (pixel >> 16) & 255);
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
