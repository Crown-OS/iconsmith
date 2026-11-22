//! The sidebar: the icon itself, then its groups top of the stack first,
//! each folding open onto its layers. A right-click on any row opens its menu.

mod menu;
mod row;

use crownui::kit::{sidebar_collapse, sidebar_section};
use crownui::prelude::{Cx, Semantic, Styled, View, for_each, scroll_view, vstack};

use crate::app::Studio;
use crate::app::selection::Selection;
use crate::util::bridge::derived;
pub use menu::{RowMenu, row_menu_layer};
use row::tree_row;

const SECTION_GAP: f32 = 16.0;
const ROW_GAP: f32 = 2.0;

/// Indices from the top of the stack down: the last is painted first.
fn top_first(count: usize) -> Vec<usize> {
    (0..count).rev().collect()
}

pub fn panel(cx: &mut Cx, studio: Studio, menu: RowMenu) -> impl View + use<> {
    let groups = derived(cx, move |runtime| {
        studio
            .editor
            .with(runtime, |editor| top_first(editor.document().groups.len()))
    });
    let groups = for_each(
        groups,
        |group| *group,
        move |cx, group| {
            let group = group.get(cx);
            group_rows(cx, studio, menu, group)
        },
    );
    let icon = tree_row(cx, studio, menu, Selection::Document, None);
    scroll_view(
        vstack((
            sidebar_section("Icon", (icon,)),
            sidebar_section("Layers", vstack(groups).gap(ROW_GAP)),
        ))
        .gap(SECTION_GAP)
        .w_full(),
    )
    .label("Layers")
    .flex_1()
    .w_full()
}

fn group_rows(cx: &mut Cx, studio: Studio, menu: RowMenu, group: usize) -> impl View + use<> {
    let open = cx.signal(true);
    let layers = derived(cx, move |runtime| {
        studio.editor.with(runtime, |editor| {
            top_first(
                editor
                    .document()
                    .groups
                    .get(group)
                    .map_or(0, |group| group.layers.len()),
            )
        })
    });
    let layers = for_each(
        layers,
        |layer| *layer,
        move |cx, layer| {
            let layer = layer.get(cx);
            tree_row(cx, studio, menu, Selection::Layer { group, layer }, None)
        },
    );
    let header = tree_row(cx, studio, menu, Selection::Group(group), Some(open));
    vstack((
        header,
        sidebar_collapse(vstack(layers).gap(ROW_GAP).w_full(), open),
    ))
    .gap(ROW_GAP)
    .w_full()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crowntest::{Role, TestApp, role};
    use crownui::ext::Modifiers;
    use crownui::prelude::{Listeners, zstack};

    use super::*;
    use crate::ui::fixtures::{mount, mount_document, right_click};
    use crate::util::texture::Texture;

    fn sidebar(cx: &mut Cx, studio: Studio) -> impl View + use<> {
        let menu = RowMenu::new(cx);
        zstack((panel(cx, studio, menu), row_menu_layer(studio, menu)))
            .w_full()
            .h_full()
            .on_pointer_down(move |cx, event| menu.track_pointer(cx, event.position))
    }

    fn row_names(app: &mut TestApp) -> Vec<String> {
        role(Role::ListItem)
            .find_all(app.ui().semantic_tree())
            .into_iter()
            .filter_map(|row| row.name.clone())
            .collect()
    }

    fn selection(app: &mut TestApp, studio: Studio) -> Selection {
        studio.selection(app.ui().cx())
    }

    fn group_count(app: &mut TestApp, studio: Studio) -> usize {
        studio
            .editor
            .with(app.ui().cx(), |editor| editor.document().groups.len())
    }

    fn ctrl_click(app: &mut TestApp, name: &str) {
        let ctrl = Modifiers {
            ctrl_key: true,
            ..Modifiers::NONE
        };
        app.hold_modifiers(ctrl)
            .click(role(Role::ListItem).name(name))
            .hold_modifiers(Modifiers::NONE);
    }

    fn two_groups() -> crate::document::Document {
        let mut document = crate::app::starter_document().expect("builds");
        let mut copy = document.groups[0].clone();
        copy.name = "Top".into();
        document.groups.push(copy);
        document
    }

    #[test]
    fn rows_list_the_top_of_the_stack_first_and_name_only() {
        let (mut app, studio) = mount_document(two_groups(), sidebar);
        let names = row_names(&mut app);
        let layers = studio.editor.with(app.ui().cx(), |editor| {
            editor.document().groups[0].layers.len()
        });
        assert_eq!(names.len(), 3 + 2 * layers);
        assert_eq!(names[..2], ["Untitled", "Top"]);
        assert_eq!(names[2 + layers], "Glyph");
        for caption in ["Gradient", "Solid", "Original", "4 layers"] {
            assert!(
                !app.exists(crowntest::text(caption)),
                "no layer type: {caption}"
            );
        }
    }

    #[test]
    fn clicking_a_row_selects_it() {
        let (mut app, studio) = mount(sidebar);
        let names = row_names(&mut app);
        app.click(role(Role::ListItem).name("Glyph"));
        assert_eq!(selection(&mut app, studio), Selection::Group(0));
        app.click(role(Role::ListItem).name(&names[2]));
        assert!(matches!(
            selection(&mut app, studio),
            Selection::Layer { .. }
        ));
    }

    #[test]
    fn the_eye_hides_without_selecting() {
        let (mut app, studio) = mount(sidebar);
        let hidden = |app: &mut TestApp| {
            studio
                .editor
                .with(app.ui().cx(), |editor| editor.document().groups[0].hidden)
        };
        app.click(role(Role::Button).name("Hide Glyph"));
        assert_eq!(selection(&mut app, studio), Selection::Document);
        assert!(hidden(&mut app));
        app.click(role(Role::Button).name("Show Glyph"));
        assert!(!hidden(&mut app));
    }

    #[test]
    fn a_group_folds_its_layers_away_and_back() {
        let (mut app, _) = mount_document(two_groups(), sidebar);
        let glyph_y =
            |app: &mut TestApp| app.find(role(Role::ListItem).name("Glyph")).bounds.origin.y;
        let open = glyph_y(&mut app);
        app.click(role(Role::Button).name("Collapse Top")).settle();
        assert!(glyph_y(&mut app) < open, "the top group's layers fold away");
        app.click(role(Role::Button).name("Expand Top")).settle();
        assert_eq!(glyph_y(&mut app), open);
    }

    #[test]
    fn there_is_no_footer_any_more() {
        let (mut app, _) = mount(sidebar);
        for name in ["Duplicate", "Move up", "Move down", "Delete"] {
            assert!(!app.exists(role(Role::Button).name(name)), "{name}");
        }
    }

    #[test]
    fn a_right_click_selects_the_row_and_its_menu_edits_it() {
        let (mut app, studio) = mount(sidebar);
        right_click(&mut app, role(Role::ListItem).name("Glyph"));
        assert_eq!(selection(&mut app, studio), Selection::Group(0));
        assert!(app.exists(role(Role::Menu)));
        assert!(!app.exists(role(Role::MenuItem).name("Group Layer")));
        app.click(role(Role::MenuItem).name("Duplicate"));
        assert!(!app.exists(role(Role::Menu)), "a row click closes the menu");
        assert_eq!(group_count(&mut app, studio), 2);
        assert_eq!(row_names(&mut app)[1], "Glyph copy", "the copy sits on top");

        right_click(&mut app, role(Role::ListItem).name("Glyph copy"));
        app.click(role(Role::MenuItem).name("Move Down"));
        assert_eq!(row_names(&mut app)[1], "Glyph");
        right_click(&mut app, role(Role::ListItem).name("Glyph"));
        app.click(role(Role::MenuItem).name("Delete"));
        assert_eq!(group_count(&mut app, studio), 1);
    }

    #[test]
    fn ctrl_clicked_layers_group_from_the_menu() {
        let (mut app, studio) = mount(sidebar);
        let names = row_names(&mut app);
        let (first, second) = (names[2].clone(), names[3].clone());
        app.click(role(Role::ListItem).name(&first));
        ctrl_click(&mut app, &second);
        right_click(&mut app, role(Role::ListItem).name(&second));
        assert!(
            studio
                .editor
                .with(app.ui().cx(), |editor| editor.picked_layers().len() == 2),
            "a right-click on a picked row keeps the picks"
        );
        app.click(role(Role::MenuItem).name("Group 2 Layers"));
        assert_eq!(group_count(&mut app, studio), 2);
        assert_eq!(selection(&mut app, studio), Selection::Group(1));
        let names = row_names(&mut app);
        assert_eq!(names[1], "Group 2");
        assert_eq!(names[2..4], [first, second]);
    }

    #[test]
    fn a_scrolled_tree_paints_where_clicks_land() {
        let mut document = crate::app::starter_document().expect("builds");
        let copies = vec![document.groups[0].clone(); 8];
        document.groups.extend(copies);
        let (mut app, studio) = mount_document(document, sidebar);
        app.scroll(role(Role::ScrollView).name("Layers"), 200.0);
        app.advance_ms(16);
        assert!(app.frame_snapshot().contains("layer at 0,-200"));
        let groups = role(Role::ListItem)
            .name("Glyph")
            .find_all(app.ui().semantic_tree())
            .into_iter()
            .map(|row| row.bounds)
            .collect::<Vec<_>>();
        let (from_top, row) = groups
            .iter()
            .enumerate()
            .find(|(_, row)| row.origin.y > 0.0)
            .expect("a group row stays in view");
        let (x, y) = (row.origin.x + 12.0, row.origin.y + row.size.height / 2.0);
        app.pointer_down(x, y).pointer_up(x, y).settle();
        assert_eq!(
            selection(&mut app, studio),
            Selection::Group(groups.len() - 1 - from_top)
        );
    }

    #[test]
    fn a_layer_thumbnail_draws_its_rendered_asset() {
        let (mut app, studio) = mount(sidebar);
        let images = |app: &mut TestApp| app.frame_snapshot().matches("image #").count();
        let blank = images(&mut app);
        let cx = app.ui().cx();
        let asset = studio.editor.with(cx, |editor| {
            editor.document().groups[0].layers[0].asset.clone()
        });
        let image = cx.register_image(1, 1, vec![255; 4]);
        let texture = Texture {
            image,
            width: 1,
            height: 1,
        };
        studio
            .previews
            .layers
            .set(cx, BTreeMap::from([(asset, texture)]));
        app.settle();
        assert_eq!(images(&mut app), blank + 1);
    }
}
