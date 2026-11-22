use crownui::prelude::{Cx, Runtime, Signal};

/// A signal holding what `read` derives, for a kit control that edits a
/// `Signal`. Every edit the user makes that differs from the source is handed
/// to `write`; every change of the source flows back into the signal, so the
/// control follows undo, selection changes and appearance switches.
pub fn bridge<T: Clone + PartialEq + 'static>(
    cx: &mut Cx,
    mut read: impl FnMut(&mut Runtime) -> T + 'static,
    mut write: impl FnMut(&mut Runtime, T) + 'static,
) -> Signal<T> {
    let initial = cx.untrack(|runtime| read(runtime));
    let known = cx.store(initial.clone());
    let local = cx.signal(initial);
    cx.effect(move |runtime| {
        let value = read(runtime);
        if local.with_untracked(runtime, |current| *current != value) {
            local.set(runtime, value.clone());
        }
        known.update(runtime, |known| *known = value);
    });
    cx.effect(move |runtime| {
        let value = local.get(runtime);
        if known.with(runtime, |known| *known != value) {
            runtime.untrack(|runtime| write(runtime, value));
        }
    });
    local
}

/// A read-only signal following what `read` derives; it only notifies when
/// the derived value actually changes.
pub fn derived<T: Clone + PartialEq + 'static>(
    cx: &mut Cx,
    read: impl FnMut(&mut Runtime) -> T + 'static,
) -> Signal<T> {
    bridge(cx, read, |_, _| {})
}

#[cfg(test)]
mod tests {
    use crowntest::{Role, TestApp, role, text};
    use crownui::kit::{SliderOptions, slider};
    use crownui::prelude::{Listeners, Semantic, bind, button, component, text as label, vstack};

    use super::*;

    #[test]
    fn edits_reach_the_source_and_source_changes_reach_the_control() {
        let mut app = TestApp::new(component(|cx| {
            let source = cx.signal(0.25_f32);
            let value = bridge(
                cx,
                move |runtime| source.get(runtime),
                move |runtime, value| source.set(runtime, value),
            );
            vstack((
                slider(value).range(0.0, 1.0).label("Amount"),
                label(bind(move |runtime| {
                    format!("source {:.2}", source.get(runtime))
                })),
                button("Reset").on_click(move |cx, _| source.set(cx, 0.75)),
            ))
        }));
        app.focus(role(Role::Slider).name("Amount"));
        app.press_key("End");
        assert!(app.exists(text("source 1.00")));
        app.click(role(Role::Button).name("Reset"));
        assert_eq!(
            app.find(role(Role::Slider).name("Amount")).value.as_deref(),
            Some("0.75")
        );
    }
}
