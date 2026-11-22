use resvg::tiny_skia::Pixmap;

/// Straight-alpha RGBA8 pixels, the layout the renderer uploads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Frame {
    /// Takes over a premultiplied tiny-skia pixmap's buffer and demultiplies it
    /// in place, so the conversion costs no second allocation.
    pub fn from_pixmap(pixmap: Pixmap) -> Self {
        let (width, height) = (pixmap.width(), pixmap.height());
        let mut rgba = pixmap.take();
        demultiply(&mut rgba);
        Self {
            width,
            height,
            rgba,
        }
    }
}

fn demultiply(rgba: &mut [u8]) {
    for pixel in rgba.chunks_exact_mut(4) {
        let alpha = u16::from(pixel[3]);
        if alpha == 0 || alpha == 255 {
            continue;
        }
        for channel in &mut pixel[..3] {
            *channel = ((u16::from(*channel) * 255 + alpha / 2) / alpha) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use resvg::tiny_skia::Color;

    use super::*;

    #[test]
    fn half_transparent_red_comes_back_full_strength() {
        let mut pixmap = Pixmap::new(1, 1).expect("one pixel");
        pixmap.fill(Color::from_rgba8(255, 0, 0, 128));
        assert_eq!(pixmap.data(), [128, 0, 0, 128]);
        let frame = Frame::from_pixmap(pixmap);
        assert_eq!(frame.rgba, [255, 0, 0, 128]);
        assert_eq!((frame.width, frame.height), (1, 1));
    }

    #[test]
    fn opaque_and_clear_pixels_are_untouched() {
        let mut pixels = [10, 20, 30, 255, 0, 0, 0, 0];
        demultiply(&mut pixels);
        assert_eq!(pixels, [10, 20, 30, 255, 0, 0, 0, 0]);
    }
}
