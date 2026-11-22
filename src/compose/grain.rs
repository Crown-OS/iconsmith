use std::sync::OnceLock;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// One side of the repeating noise tile, in canvas units.
pub(super) const TILE: u32 = 64;

/// A tileable greyscale white-noise PNG as a data URI, built once per process.
/// Repeating a decoded tile is far cheaper to render than `feTurbulence`,
/// which evaluates Perlin noise for every output pixel.
pub(super) fn tile() -> Option<&'static str> {
    static TILE_URI: OnceLock<Option<String>> = OnceLock::new();
    TILE_URI
        .get_or_init(|| {
            let png = encode(&noise())?;
            Some(format!("data:image/png;base64,{}", STANDARD.encode(png)))
        })
        .as_deref()
}

fn noise() -> Vec<u8> {
    let mut state: u32 = 0x9E37_79B9;
    (0..TILE * TILE)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state >> 24) as u8
        })
        .collect()
}

fn encode(pixels: &[u8]) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, TILE, TILE);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(pixels).ok()?;
    writer.finish().ok()?;
    Some(png)
}
