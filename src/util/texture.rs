use crownui::ext::ImageId;
use crownui::prelude::{Cx, Rect, Signal, Size};

use super::frame::Frame;

/// An image on the GPU, drawn by id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Texture {
    pub image: ImageId,
    pub width: u32,
    pub height: u32,
}

impl Texture {
    pub fn upload(cx: &mut Cx, frame: Frame) -> Self {
        Self {
            image: cx.register_image(frame.width, frame.height, frame.rgba),
            width: frame.width,
            height: frame.height,
        }
    }

    pub fn size(self) -> Size {
        Size::new(self.width as f32, self.height as f32)
    }

    /// The rect that fills `bounds` while keeping this image's aspect,
    /// cropping whatever overflows (CSS `object-fit: cover`).
    pub fn cover(self, bounds: Rect) -> Rect {
        let scale = (bounds.size.width / self.width.max(1) as f32)
            .max(bounds.size.height / self.height.max(1) as f32);
        let (width, height) = (self.width as f32 * scale, self.height as f32 * scale);
        let center = bounds.center();
        Rect::from_xywh(
            center.x - width / 2.0,
            center.y - height / 2.0,
            width,
            height,
        )
    }
}

/// Puts `next` in `slot` and frees whatever it held.
pub fn replace_texture(cx: &mut Cx, slot: Signal<Option<Texture>>, next: Option<Texture>) {
    let previous = slot.with_untracked(cx, |held| *held);
    if previous == next {
        return;
    }
    slot.set(cx, next);
    if let Some(previous) = previous {
        cx.release_image(previous.image);
    }
}

#[cfg(test)]
mod tests {
    use crownui::prelude::Point;

    use super::*;

    fn texture(width: u32, height: u32) -> Texture {
        Texture {
            image: ImageId(1),
            width,
            height,
        }
    }

    #[test]
    fn a_wide_image_covers_a_square_by_overflowing_sideways() {
        let bounds = Rect::new(Point::new(0.0, 0.0), Size::new(100.0, 100.0));
        let covered = texture(200, 100).cover(bounds);
        assert_eq!(covered.size, Size::new(200.0, 100.0));
        assert_eq!(covered.center(), bounds.center());
    }

    #[test]
    fn a_small_image_scales_up_to_cover() {
        let bounds = Rect::new(Point::new(0.0, 0.0), Size::new(300.0, 150.0));
        let covered = texture(10, 10).cover(bounds);
        assert_eq!(covered.size, Size::new(300.0, 300.0));
    }
}
