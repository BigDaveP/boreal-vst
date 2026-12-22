//! The player's favourite pedals, in `pedals.toml` beside the settings:
//! they are the player's, not a project's. Every instance of the plugin
//! shares the file, so a star is written over what the file holds by then.

use crate::settings::{one_at_a_time, write_atomically};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "pedals.toml";

/// Pedals by their permanent identifier, those of a later version included.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Favorites {
    #[serde(default)]
    favorites: BTreeSet<String>,
}

impl Favorites {
    /// The file beside the settings file `settings`.
    pub fn beside(settings: &Path) -> PathBuf {
        settings.with_file_name(FILE_NAME)
    }

    /// Those of `path`; none if there is no file or it is damaged.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn holds(&self, pedal: &str) -> bool {
        self.favorites.contains(pedal)
    }

    pub fn set(&mut self, pedal: &str, on: bool) {
        if on {
            self.favorites.insert(pedal.to_owned());
        } else {
            self.favorites.remove(pedal);
        }
    }

    /// Stars `pedal`, or not, in the file too, whose other stars these take.
    /// A failed save leaves the star in force for this session.
    pub fn save(&mut self, pedal: &str, on: bool, path: &Path) -> io::Result<()> {
        let _one = one_at_a_time();
        if path.exists() {
            // Unreadable, it is left alone.
            let text = std::fs::read_to_string(path)?;
            if let Ok(held) = toml::from_str(&text) {
                *self = held;
            }
        }
        self.set(pedal, on);
        let text = toml::to_string(self).map_err(io::Error::other)?;
        write_atomically(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_of_two_instances_add_up() {
        let dir = std::env::temp_dir().join(format!("boreal-favorites-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = Favorites::beside(&dir.join("settings.toml"));
        assert_eq!(Favorites::load(&path), Favorites::default());
        let (mut a, mut b) = (Favorites::default(), Favorites::default());
        a.save("ember", true, &path).unwrap();
        b.save("x.later", true, &path).unwrap();
        assert!(b.holds("ember") && b.holds("x.later"));
        a.save("ember", false, &path).unwrap();
        assert!(!a.holds("ember") && a.holds("x.later"));
        assert_eq!(Favorites::load(&path), a);
        std::fs::write(&path, "favorites = 3").unwrap();
        assert_eq!(Favorites::load(&path), Favorites::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
