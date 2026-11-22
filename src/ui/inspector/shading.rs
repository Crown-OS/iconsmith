//! The grade of an automatic fill: how deep it runs and which way.

use crownui::prelude::{AnyView, Cx, Runtime};

use super::super::parts::{edited_slider, percent};
use super::fill::{ANGLE_RANGE, FillTarget, apply, current, degrees};
use crate::app::Studio;
use crate::document::{Fill, Shading, Unit};

fn shading(runtime: &mut Runtime, studio: Studio, target: FillTarget) -> Shading {
    match current(runtime, studio, target) {
        Some(Fill::Automatic(_, shading)) => shading,
        _ => Shading::DEFAULT,
    }
}

fn reshade(
    runtime: &mut Runtime,
    studio: Studio,
    target: FillTarget,
    change: impl FnOnce(&mut Shading),
) {
    if let Some(Fill::Automatic(color, mut shading)) = current(runtime, studio, target) {
        change(&mut shading);
        apply(
            runtime,
            studio,
            target,
            Some(Fill::Automatic(color, shading)),
        );
    }
}

pub fn rows(cx: &mut Cx, studio: Studio, target: FillTarget) -> [AnyView; 2] {
    let depth = edited_slider(
        cx,
        "Depth",
        (0.0, 1.0),
        percent,
        move |runtime| shading(runtime, studio, target).depth.get(),
        move |runtime, depth| {
            reshade(runtime, studio, target, |shading| {
                shading.depth = Unit::new(depth);
            });
        },
    );
    let angle = edited_slider(
        cx,
        "Angle",
        ANGLE_RANGE,
        degrees,
        move |runtime| shading(runtime, studio, target).angle,
        move |runtime, angle| reshade(runtime, studio, target, |shading| shading.angle = angle),
    );
    [depth, angle]
}
