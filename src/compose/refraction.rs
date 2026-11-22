use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use resvg::tiny_skia::{Pixmap, PremultipliedColorU8, Rect, Transform};

use crate::document::Asset;
use crate::util::blur::box_blur;

/// A lens map only needs to capture the silhouette's broad slopes; the
/// displacement filter interpolates it across the layer.
const MAP_SIZE: u32 = 160;
const SMOOTHING_RADIUS: usize = 7;
const NEUTRAL: u8 = 128;
/// Enough for every refracting layer of the open icon in all three appearances.
const CACHED_MAPS: usize = 24;

/// A map, keyed by the asset it was traced from. The `Weak` keeps the asset's
/// address from being reused while the entry lives.
struct CachedMap {
    asset: Weak<Asset>,
    transform: Transform,
    rect: Rect,
    href: Arc<str>,
}

static CACHE: Mutex<VecDeque<CachedMap>> = Mutex::new(VecDeque::new());

/// [`trace`], remembered: editing anything but the layer's artwork or
/// placement reuses the map instead of rasterising and encoding it again.
pub(super) fn lens_map(asset: &Arc<Asset>, transform: Transform, rect: Rect) -> Option<Arc<str>> {
    let is_same = |map: &CachedMap| {
        map.asset.as_ptr() == Arc::as_ptr(asset) && map.transform == transform && map.rect == rect
    };
    let cached = CACHE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|map| is_same(map))
        .map(|map| Arc::clone(&map.href));
    if cached.is_some() {
        return cached;
    }
    let href: Arc<str> = trace(asset, transform, rect)?.into();
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if cache.len() == CACHED_MAPS {
        cache.pop_front();
    }
    cache.push_back(CachedMap {
        asset: Arc::downgrade(asset),
        transform,
        rect,
        href: Arc::clone(&href),
    });
    Some(href)
}

/// A PNG data URI whose red and green channels hold the slope of the layer's
/// softened alpha over `rect`: the normals of a pillowy glass slab.
fn trace(asset: &Asset, transform: Transform, rect: Rect) -> Option<String> {
    let mut pixmap = Pixmap::new(MAP_SIZE, MAP_SIZE)?;
    let to_map = Transform::from_translate(-rect.left(), -rect.top()).post_scale(
        MAP_SIZE as f32 / rect.width(),
        MAP_SIZE as f32 / rect.height(),
    );
    let placement = asset.fit().post_concat(transform).post_concat(to_map);
    resvg::render(asset.tree(), placement, &mut pixmap.as_mut());

    let side = MAP_SIZE as usize;
    let mut height: Vec<f32> = pixmap
        .pixels()
        .iter()
        .map(|pixel| f32::from(pixel.alpha()) / 255.0)
        .collect();
    box_blur(&mut height, side, side, SMOOTHING_RADIUS, 3);

    let at = |x: usize, y: usize| height[y * side + x];
    let slopes: Vec<(f32, f32)> = (0..side * side)
        .map(|index| {
            let (x, y) = (index % side, index / side);
            let dx = at((x + 1).min(side - 1), y) - at(x.saturating_sub(1), y);
            let dy = at(x, (y + 1).min(side - 1)) - at(x, y.saturating_sub(1));
            (dx, dy)
        })
        .collect();
    let peak = slopes
        .iter()
        .map(|(dx, dy)| dx.abs().max(dy.abs()))
        .fold(f32::EPSILON, f32::max);
    let encode = |slope: f32| (f32::from(NEUTRAL) + 127.0 * slope / peak).round() as u8;
    for (pixel, (dx, dy)) in pixmap.pixels_mut().iter_mut().zip(slopes) {
        if let Some(normal) = PremultipliedColorU8::from_rgba(encode(dx), encode(dy), NEUTRAL, 255)
        {
            *pixel = normal;
        }
    }
    let png = pixmap.encode_png().ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(png)))
}
