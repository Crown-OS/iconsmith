//! The canvas filling the content card, with its view controls (backdrop,
//! zoom) and the appearance previews floating along its bottom edge. The
//! light and dark backdrops follow the desktop theme until a wallpaper is
//! picked.

use crownui::kit::{
    ButtonOptions, ButtonVariant, CARD_BORDER_WIDTH, TEXT_SIZE, ToggleItem, icon_button, icons,
    toggle_group, use_theme,
};
use crownui::prelude::{
    Cx, Listeners, Rect, Role, Semantic, Shadow, Styled, TRANSPARENT, Vector, View, bind, canvas,
    hstack, show, spacer, text, vstack, zstack,
};

use super::widgets::canvas::stage_canvas;
use crate::app::backdrop::Backdrop;
use crate::app::{Studio, Zoom};
use crate::document::Appearance;
use crate::util::bridge::bridge;
use crate::util::tint::tint;

const PREVIEW: f32 = 40.0;
const BAR_INSET: f32 = 14.0;
/// The content card's 16-point corners, inside its 1-point border.
const STAGE_RADIUS: f32 = 15.0;
const PILL_PADDING: f32 = 6.0;
const PREVIEW_RADIUS: f32 = 12.0;
const PILL_SHADOW_BLUR: f32 = 16.0;
const PILL_SHADOW_DROP: f32 = 4.0;

/// The canvas with its floating controls, filling the content card.
pub fn stage(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    follow_theme_mode(cx, studio);
    zstack((stage_canvas(cx, studio), bottom_bar(cx, studio)))
        .rounded(STAGE_RADIUS)
        .overflow_hidden()
        .flex_1()
        .min_h(0.0)
        .w_full()
}

fn follow_theme_mode(cx: &mut Cx, studio: Studio) {
    let theme = use_theme(cx);
    cx.effect(move |runtime| {
        let matching = Backdrop::from(theme.with(runtime, |theme| theme.mode));
        let follows = studio.backdrop.with_untracked(runtime, |backdrop| {
            ![Backdrop::Wallpaper, matching].contains(backdrop)
        });
        if follows {
            studio.backdrop.set(runtime, matching);
        }
    });
}

fn bottom_bar(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    let backdrop = bridge(
        cx,
        move |runtime| studio.backdrop.get(runtime).index(),
        move |runtime, index| studio.backdrop.set(runtime, Backdrop::from_index(index)),
    );
    let backdrops = toggle_group(
        [
            ToggleItem::icon(icons::SUN, "Light backdrop"),
            ToggleItem::icon(icons::MOON, "Dark backdrop"),
            ToggleItem::icon(icons::WALLPAPER, "Wallpaper backdrop"),
        ],
        backdrop,
    )
    .label("Backdrop");
    let browsing = bind(move |runtime| {
        studio.backdrop.get(runtime) == Backdrop::Wallpaper
            && studio
                .wallpapers
                .with(runtime, |wallpapers| wallpapers.paths.len() > 1)
    });
    let next = show(
        browsing,
        move || {
            icon_button(icons::IMAGES, "Next wallpaper")
                .variant(ButtonVariant::Secondary)
                .on_click(move |cx, _| studio.next_wallpaper(cx))
        },
        || vstack(()),
    );
    let previews: Vec<_> = Appearance::ALL
        .into_iter()
        .map(|appearance| appearance_preview(cx, studio, appearance))
        .collect();
    let zoom = bridge(
        cx,
        move |runtime| studio.zoom.get(runtime).index(),
        move |runtime, index| studio.zoom.set(runtime, Zoom::from_index(index)),
    );
    let zoom =
        toggle_group(Zoom::ALL.map(|zoom| ToggleItem::text(zoom.label())), zoom).label("Zoom");
    hstack((
        chip(
            cx,
            hstack((backdrops, next, zoom))
                .gap(PILL_PADDING)
                .items_center(),
        ),
        spacer(),
        chip(cx, hstack(previews).gap(PILL_PADDING)),
    ))
    .items_end()
    .absolute()
    .left(BAR_INSET)
    .right(BAR_INSET)
    .bottom(BAR_INSET)
}

/// A floating pill of controls, lifted off the canvas by a soft shadow.
fn chip<C: Styled + View>(cx: &mut Cx, content: C) -> impl View + use<C> {
    let theme = use_theme(cx);
    let shadow = theme.with(cx, |theme| theme.surface.shadow);
    content
        .p(PILL_PADDING)
        .bg(tint(theme, |theme| theme.popover.bg))
        .border(CARD_BORDER_WIDTH)
        .border_color(tint(theme, |theme| theme.surface.border))
        .rounded(PREVIEW_RADIUS + PILL_PADDING)
        .shadow(Shadow {
            color: shadow,
            blur: PILL_SHADOW_BLUR,
            offset: Vector::new(0.0, PILL_SHADOW_DROP),
        })
}

fn appearance_preview(cx: &mut Cx, studio: Studio, appearance: Appearance) -> impl View + use<> {
    let theme = use_theme(cx);
    let thumbnail = studio.previews.thumbnail(appearance);
    let picture = canvas(move |runtime, size, list| {
        if let Some(texture) = thumbnail.get(runtime) {
            let side = size.width.min(size.height);
            list.image(texture.image, Rect::from_xywh(0.0, 0.0, side, side));
        }
    })
    .size(PREVIEW);
    vstack((
        picture,
        text(appearance.label())
            .text_size(TEXT_SIZE - 3.0)
            .text_color(bind(move |runtime| {
                let selected = studio.appearance.get(runtime) == appearance;
                theme.with(runtime, |theme| {
                    if selected {
                        theme.sidebar.selected_text
                    } else {
                        theme.text.muted
                    }
                })
            })),
    ))
    .gap(2.0)
    .items_center()
    .p(4.0)
    .rounded(PREVIEW_RADIUS)
    .bg(bind(move |runtime| {
        if studio.appearance.get(runtime) == appearance {
            theme.with(runtime, |theme| theme.sidebar.selected_bg)
        } else {
            TRANSPARENT
        }
    }))
    .role(Role::Button)
    .label(appearance.label())
    .focusable(true)
    .on_click(move |cx, _| studio.appearance.set(cx, appearance))
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, TestApp, role};
    use crownui::kit::{Theme, provide_theme};
    use crownui::prelude::Signal;

    use super::*;
    use crate::app::backdrop::Wallpapers;
    use crate::ui::fixtures::mount;

    fn bar(cx: &mut Cx, studio: Studio) -> impl View + use<> {
        zstack((bottom_bar(cx, studio),)).w(800.0).h(400.0)
    }

    #[test]
    fn the_backdrop_follows_the_theme_until_a_wallpaper_is_picked() {
        let (mut app, studio) = mount(|cx, studio| {
            let theme = provide_theme(cx, Theme::light());
            zstack((stage(cx, studio), switcher(theme)))
                .w(800.0)
                .h(400.0)
        });
        assert_eq!(studio.backdrop.get(app.ui().cx()), Backdrop::Light);
        app.click(role(Role::Button).name("Dark theme"));
        assert_eq!(studio.backdrop.get(app.ui().cx()), Backdrop::Dark);
        app.click(role(Role::RadioButton).name("Wallpaper backdrop"));
        app.click(role(Role::Button).name("Light theme"));
        assert_eq!(studio.backdrop.get(app.ui().cx()), Backdrop::Wallpaper);
    }

    fn switcher(theme: Signal<Theme>) -> impl View {
        hstack((
            icon_button(icons::MOON, "Dark theme")
                .on_click(move |cx, _| theme.set(cx, Theme::dark())),
            icon_button(icons::SUN, "Light theme")
                .on_click(move |cx, _| theme.set(cx, Theme::light())),
        ))
    }

    #[test]
    fn appearance_previews_pick_the_appearance() {
        let (mut app, studio) = mount(bar);
        for appearance in Appearance::ALL {
            app.click(role(Role::Button).name(appearance.label()));
            assert_eq!(studio.appearance.get(app.ui().cx()), appearance);
        }
    }

    #[test]
    fn backdrop_segments_set_the_backdrop() {
        let (mut app, studio) = mount(bar);
        app.click(role(Role::RadioButton).name("Dark backdrop"));
        assert_eq!(studio.backdrop.get(app.ui().cx()), Backdrop::Dark);
        app.click(role(Role::RadioButton).name("Wallpaper backdrop"));
        assert_eq!(studio.backdrop.get(app.ui().cx()), Backdrop::Wallpaper);
    }

    #[test]
    fn zoom_segments_set_the_zoom() {
        let (mut app, studio) = mount(bar);
        app.click(role(Role::RadioButton).name("100%"));
        assert_eq!(studio.zoom.get(app.ui().cx()), Zoom::Actual);
        studio.zoom.set(app.ui().cx(), Zoom::Half);
        app.settle();
        assert_eq!(
            app.find(role(Role::RadioButton).name("50%")).states.checked,
            Some(true)
        );
    }

    #[test]
    fn next_wallpaper_only_shows_with_several_wallpapers() {
        let (mut app, studio) = mount(bar);
        let next = |app: &mut TestApp| app.exists(role(Role::Button).name("Next wallpaper"));
        app.click(role(Role::RadioButton).name("Wallpaper backdrop"));
        assert!(!next(&mut app), "none to advance to");

        let paths = vec!["a.png".into(), "b.png".into()];
        studio.wallpapers.set(app.ui().cx(), Wallpapers::new(paths));
        app.settle();
        assert!(next(&mut app));
        app.click(role(Role::Button).name("Next wallpaper"));
        assert_eq!(
            studio
                .wallpapers
                .with(app.ui().cx(), |wallpapers| wallpapers.index),
            1
        );

        app.click(role(Role::RadioButton).name("Light backdrop"));
        assert!(!next(&mut app));
    }
}
