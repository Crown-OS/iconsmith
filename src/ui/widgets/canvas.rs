//! The centre stage: a backdrop with the rendered icon on top.
//!
//! The canvas knows how many device pixels the icon covers and hands that to
//! the render worker whenever it changes, so previews are rasterised at
//! exactly the resolution on screen.

use crownui::ext::DrawList;
use crownui::kit::GradientStops;
use crownui::prelude::{CornerRadii, Cx, Rect, Role, Runtime, Semantic, Styled, View, canvas, rgb};

use crate::app::Studio;
use crate::app::backdrop::Backdrop;

const LIGHT: GradientStops = GradientStops::new(rgb(0xF7F7F9), rgb(0xE4E4E9));
const DARK: GradientStops = GradientStops::new(rgb(0x26262A), rgb(0x161618));

/// Fills its parent.
pub fn stage_canvas(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    let scale = cx.scale_factor();
    let mut requested = 0;
    canvas(move |runtime, size, list| {
        let bounds = Rect::from_xywh(0.0, 0.0, size.width, size.height);
        list.save();
        list.clip(bounds, CornerRadii::ZERO);
        paint_backdrop(runtime, studio, bounds, list);

        let side = studio.zoom.get(runtime).side(size.width, size.height);
        let pixels = (side * scale.get(runtime)).round() as u32;
        if pixels != requested {
            requested = pixels;
            studio.previews.resize(runtime, pixels);
        }
        if let Some(icon) = studio.previews.icon.get(runtime) {
            let (left, top) = ((size.width - side) / 2.0, (size.height - side) / 2.0);
            list.image(icon.image, Rect::from_xywh(left, top, side, side));
        }
        list.restore();
    })
    .role(Role::Image)
    .label("Icon preview")
    .absolute()
    .inset(0.0)
}

fn paint_backdrop(runtime: &mut Runtime, studio: Studio, bounds: Rect, list: &mut DrawList) {
    let stops = match studio.backdrop.get(runtime) {
        Backdrop::Wallpaper => match studio.previews.wallpaper.get(runtime) {
            Some(wallpaper) => {
                list.image(wallpaper.image, wallpaper.cover(bounds));
                return;
            }
            None => LIGHT,
        },
        Backdrop::Dark => DARK,
        Backdrop::Light => LIGHT,
    };
    list.fill(
        bounds,
        CornerRadii::ZERO,
        stops.vertical(0.0, bounds.size.height),
    );
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, TestApp, role};
    use crownui::prelude::{Styled, zstack};

    use std::sync::Arc;

    use super::*;
    use crate::app::Zoom;
    use crate::app::render::RenderEvent;
    use crate::document::Appearance;
    use crate::ui::fixtures::mount;
    use crate::util::frame::Frame;

    fn stage(cx: &mut Cx, studio: Studio) -> impl View + use<> {
        zstack((stage_canvas(cx, studio),)).w(400.0).h(300.0)
    }

    fn icon_rect(app: &mut TestApp) -> Option<String> {
        app.frame_snapshot()
            .lines()
            .find(|line| line.trim_start().starts_with("image #"))
            .map(|line| line.trim().to_owned())
    }

    fn deliver_icon(app: &mut TestApp, studio: Studio) {
        let cx = app.ui().cx();
        let document = studio.editor.with(cx, |editor| editor.snapshot());
        studio.previews.request(cx, document, Appearance::Default);
        let frame = Frame {
            width: 2,
            height: 2,
            rgba: vec![255; 16],
        };
        studio.previews.apply(
            cx,
            RenderEvent::Preview {
                generation: 1,
                frame,
            },
        );
        app.settle();
    }

    #[test]
    fn the_icon_is_centred_at_the_zoomed_size() {
        let (mut app, studio) = mount(stage);
        assert!(app.exists(role(Role::Image).name("Icon preview")));
        assert_eq!(icon_rect(&mut app), None, "nothing until a preview arrives");
        deliver_icon(&mut app, studio);
        let fitted = icon_rect(&mut app).expect("the icon is drawn");
        assert!(fitted.ends_with(" 74,24 252x252"), "{fitted}");

        studio.zoom.set(app.ui().cx(), Zoom::Half);
        app.settle();
        let half = icon_rect(&mut app).expect("the icon is drawn");
        assert!(half.ends_with(" -56,-106 512x512"), "{half}");
    }

    #[test]
    fn a_preview_overtaken_by_newer_requests_still_shows() {
        let (mut app, studio) = mount(stage);
        let cx = app.ui().cx();
        let document = studio.editor.with(cx, |editor| editor.snapshot());
        for _ in 0..3 {
            studio
                .previews
                .request(cx, Arc::clone(&document), Appearance::Default);
        }
        let frame = Frame {
            width: 2,
            height: 2,
            rgba: vec![255; 16],
        };
        studio.previews.apply(
            cx,
            RenderEvent::Preview {
                generation: 2,
                frame,
            },
        );
        assert!(
            studio.previews.icon.get(cx).is_some(),
            "a drag shows every draft it outran"
        );
    }

    #[test]
    fn an_older_preview_never_replaces_a_newer_one() {
        let (mut app, studio) = mount(stage);
        deliver_icon(&mut app, studio);
        let cx = app.ui().cx();
        let current = studio.previews.icon.get(cx);
        let frame = Frame {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
        studio.previews.apply(
            cx,
            RenderEvent::Preview {
                generation: 0,
                frame,
            },
        );
        assert_eq!(studio.previews.icon.get(cx), current);
    }

    #[test]
    fn replacing_the_preview_frees_the_old_texture() {
        let (mut app, studio) = mount(stage);
        deliver_icon(&mut app, studio);
        deliver_icon(&mut app, studio);
        assert_eq!(app.inline().renderer().image_count(), 1);
    }

    #[test]
    fn the_dark_backdrop_paints_its_own_gradient() {
        let (mut app, studio) = mount(stage);
        let light = app.frame_snapshot();
        studio.backdrop.set(app.ui().cx(), Backdrop::Dark);
        app.settle();
        assert_ne!(app.frame_snapshot(), light);
        studio.backdrop.set(app.ui().cx(), Backdrop::Wallpaper);
        app.settle();
        assert_eq!(
            app.frame_snapshot(),
            light,
            "no wallpaper yet: the light backdrop"
        );
    }
}
