use std::path::{Path, PathBuf};

use crownos_config::Appearance;
use crownui::kit::ThemeMode;

const SYSTEM_WALLPAPERS: &str = "/usr/share/backgrounds";
const WALLPAPER_EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
const MAX_WALLPAPERS: usize = 64;

/// What the canvas shows behind the icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backdrop {
    #[default]
    Light,
    Dark,
    Wallpaper,
}

impl Backdrop {
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::Wallpaper];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }
}

impl From<ThemeMode> for Backdrop {
    fn from(mode: ThemeMode) -> Self {
        if mode.is_dark() {
            Self::Dark
        } else {
            Self::Light
        }
    }
}

/// The desktop's current wallpaper first, then the system collection.
pub struct Wallpapers {
    pub paths: Vec<PathBuf>,
    pub index: usize,
}

impl Wallpapers {
    pub fn new(paths: Vec<PathBuf>) -> Self {
        Self { paths, index: 0 }
    }

    pub fn discover() -> Self {
        let current = crownos_config::load::<Appearance>(Appearance::SECTION).wallpaper;
        let mut paths: Vec<PathBuf> = std::iter::once(PathBuf::from(current))
            .filter(|path| is_wallpaper(path))
            .collect();
        collect(Path::new(SYSTEM_WALLPAPERS), 2, &mut paths);
        paths.dedup();
        paths.truncate(MAX_WALLPAPERS);
        Self::new(paths)
    }

    pub fn current(&self) -> Option<&Path> {
        self.paths.get(self.index).map(PathBuf::as_path)
    }

    pub fn advance(&mut self) -> Option<&Path> {
        if !self.paths.is_empty() {
            self.index = (self.index + 1) % self.paths.len();
        }
        self.current()
    }
}

fn is_wallpaper(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                WALLPAPER_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
            })
}

fn collect(directory: &Path, depth: u8, paths: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    entries.sort();
    for path in entries {
        if paths.len() >= MAX_WALLPAPERS {
            return;
        }
        if is_wallpaper(&path) {
            paths.push(path);
        } else if depth > 0 && path.is_dir() {
            collect(&path, depth - 1, paths);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advancing_wraps_around_and_an_empty_list_stays_empty() {
        let mut wallpapers = Wallpapers::new(vec!["a.png".into(), "b.png".into()]);
        assert_eq!(wallpapers.advance(), Some(Path::new("b.png")));
        assert_eq!(wallpapers.advance(), Some(Path::new("a.png")));
        assert_eq!(Wallpapers::new(Vec::new()).advance(), None);
    }

    #[test]
    fn backdrop_indices_round_trip() {
        for backdrop in Backdrop::ALL {
            assert_eq!(Backdrop::from_index(backdrop.index()), backdrop);
        }
    }

    #[test]
    fn the_theme_mode_picks_the_matching_backdrop() {
        assert_eq!(Backdrop::from(ThemeMode::Dark), Backdrop::Dark);
        assert_eq!(Backdrop::from(ThemeMode::Light), Backdrop::Light);
    }

    #[test]
    fn only_image_files_are_wallpapers() {
        assert!(!is_wallpaper(Path::new("/nonexistent.png")));
        assert!(!is_wallpaper(Path::new(env!("CARGO_MANIFEST_DIR"))));
    }
}
