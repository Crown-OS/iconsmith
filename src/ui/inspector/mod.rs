//! The inspector: the properties of whatever the sidebar selects, and how
//! it looks in the appearance being previewed.

mod appearance;
mod composition;
mod effects;
mod fields;
mod fill;
mod group;
mod harmony;
mod icon;
mod layer;
mod shading;

use crownui::kit::slide_transition;
use crownui::prelude::{
    AnyView, Cx, Semantic, Styled, View, bind, component, scroll_view, show, vstack,
};

use super::parts::{hairline, separated};
use crate::app::Studio;
use crate::app::selection::Selection;
use crate::document::Appearance;
use crate::util::bridge::derived;
use fill::FillTarget;

/// Which page the selection calls for, in sidebar depth order so the page
/// slides in from the side the selection moved towards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    Icon,
    Group,
    Layer,
}

impl Shown {
    const ALL: [Self; 3] = [Self::Icon, Self::Group, Self::Layer];

    fn of(selection: Selection) -> Self {
        match selection {
            Selection::Document => Self::Icon,
            Selection::Group(_) => Self::Group,
            Selection::Layer { .. } => Self::Layer,
        }
    }
}

/// The selection's properties, filling the inspector column.
pub fn page(cx: &mut Cx, studio: Studio) -> impl View + use<> {
    let shown = derived(cx, move |runtime| {
        Shown::of(studio.selection(runtime)) as usize
    });
    slide_transition(shown, move |cx, index| {
        let shown = Shown::ALL.get(index).copied().unwrap_or(Shown::Icon);
        scrolled_page(cx, studio, shown)
    })
    .flex_1()
    .min_h(0.0)
    .w_full()
}

fn scrolled_page(cx: &mut Cx, studio: Studio, shown: Shown) -> impl View + use<> {
    let previewing = bind(move |runtime| studio.appearance.get(runtime) != Appearance::Default);
    let banner = show(
        previewing,
        move || component(move |cx| vstack((appearance::banner(cx, studio), hairline())).w_full()),
        || vstack(()).display_none(),
    );
    scroll_view(vstack((banner, vstack(sections(cx, studio, shown)).w_full())).w_full())
        .label("Inspector")
        .flex_1()
}

fn sections(cx: &mut Cx, studio: Studio, shown: Shown) -> Vec<AnyView> {
    separated(match shown {
        Shown::Icon => vec![
            icon::section_view(cx, studio).boxed(),
            fill::section_view(cx, studio, FillTarget::Background).boxed(),
            effects::section_view(cx, studio, true).boxed(),
        ],
        Shown::Group => vec![
            group::section_view(cx, studio).boxed(),
            composition::section_view(cx, studio).boxed(),
        ],
        Shown::Layer => vec![
            layer::section_view(cx, studio).boxed(),
            fill::section_view(cx, studio, FillTarget::Layer).boxed(),
            effects::section_view(cx, studio, false).boxed(),
            composition::section_view(cx, studio).boxed(),
        ],
    })
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, TestApp, role};

    use super::*;
    use crate::ui::fixtures::mount;

    fn headings(app: &mut TestApp) -> Vec<String> {
        role(Role::Heading)
            .find_all(app.ui().semantic_tree())
            .into_iter()
            .filter_map(|heading| heading.name.clone())
            .collect()
    }

    #[test]
    fn each_selection_shows_its_own_sections() {
        let (mut app, studio) = mount(page);
        assert_eq!(headings(&mut app), ["Icon", "Background", "Enclosure"]);
        studio.select(app.ui().cx(), Selection::Group(0));
        app.settle();
        assert_eq!(headings(&mut app), ["Group", "Composition"]);
        studio.select(app.ui().cx(), Selection::Layer { group: 0, layer: 0 });
        app.settle();
        assert_eq!(
            headings(&mut app),
            ["Layer", "Color", "Glass", "Composition"]
        );
    }

    #[test]
    fn the_banner_shows_only_while_previewing_another_appearance() {
        let (mut app, studio) = mount(page);
        assert!(!headings(&mut app).contains(&"Appearance".to_owned()));
        studio.appearance.set(app.ui().cx(), Appearance::Dark);
        app.settle();
        assert_eq!(headings(&mut app)[0], "Appearance");
    }

    #[test]
    fn switching_layers_keeps_the_sections_and_follows_the_values() {
        let mut document = crate::app::starter_document().expect("builds");
        let mut copy = document.groups[0].layers[0].clone();
        copy.name = "Second".into();
        document.groups[0].layers.push(copy);
        let last = document.groups[0].layers.len() - 1;
        let (mut app, studio) = crate::ui::fixtures::mount_document(document, page);
        studio.select(app.ui().cx(), Selection::Layer { group: 0, layer: 0 });
        app.settle();
        let first = app.find(role(Role::TextField).name("Name")).value;
        studio.select(
            app.ui().cx(),
            Selection::Layer {
                group: 0,
                layer: last,
            },
        );
        app.settle();
        let second = app.find(role(Role::TextField).name("Name")).value;
        assert_ne!(first, second);
        assert_eq!(second.as_deref(), Some("Second"));
    }
}
