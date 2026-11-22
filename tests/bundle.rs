use std::fs;

use iconsmith::bundle;
use iconsmith::compose::compose;
use iconsmith::document::{Appearance, Rgba, Unit};
use iconsmith::import::split;
use iconsmith::style::stylize;

const HEART: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#e11d48" d="M12 21s-7-4.35-9.5-8.5C.5 8.5 3 4 7 4c2 0 3.5 1 5 3 1.5-2 3-3 5-3 4 0 6.5 4.5 4.5 8.5C19 16.65 12 21 12 21z"/></svg>"##;

#[test]
fn bundle_round_trips_document_and_assets() {
    let directory = std::env::temp_dir().join(format!("iconsmith-bundle-{}", std::process::id()));
    let bundle_path = directory.join("Heart.icon");
    let mut document = stylize("Heart", split(HEART.as_bytes()).expect("imports")).expect("styles");
    document.groups[0].layers[0].variants.dark.opacity = Some(Unit::new(0.5));
    document.background.variants.mono.fill =
        Some(iconsmith::document::Fill::Solid(Rgba::hex(0x111111)));

    bundle::save(&document, &bundle_path).expect("saves");
    let loaded = bundle::load(&bundle_path).expect("loads");
    assert_eq!(loaded, document);
    for appearance in Appearance::ALL {
        assert_eq!(compose(&loaded, appearance), compose(&document, appearance));
    }

    let stale = bundle_path.join("Assets/stale.svg");
    fs::write(&stale, HEART).expect("writes stale asset");
    bundle::save(&document, &bundle_path).expect("saves again");
    assert!(!stale.exists(), "unreferenced assets are removed");
    fs::remove_dir_all(&directory).ok();
}
