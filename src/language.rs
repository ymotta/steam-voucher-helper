//! The language of the programs: the one the user chose, else the system's.

use std::path::PathBuf;
use std::{env, fs, io};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    French,
    English,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::French, Self::English];

    /// Reads a tag such as `fr`, `fr-FR` or `en_US.UTF-8`.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let primary = tag.trim().split(['-', '_', '.']).next()?;
        Self::ALL
            .into_iter()
            .find(|language| language.tag().eq_ignore_ascii_case(primary))
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::French => "fr",
            Self::English => "en",
        }
    }

    /// The name of the language, in that language.
    pub fn name(self) -> &'static str {
        match self {
            Self::French => "Français",
            Self::English => "English",
        }
    }

    /// The language to start with.
    pub fn current() -> Self {
        let saved = settings_file().and_then(|file| fs::read_to_string(file).ok());
        Self::pick(saved.as_deref(), sys_locale::get_locales())
    }

    /// `system` holds the languages of the user, the preferred one first.
    fn pick(saved: Option<&str>, system: impl IntoIterator<Item = String>) -> Self {
        saved
            .and_then(Self::from_tag)
            .or_else(|| system.into_iter().find_map(|tag| Self::from_tag(&tag)))
            .unwrap_or(Self::English)
    }

    /// Makes this the language of both programs from now on.
    pub fn save(self) -> io::Result<()> {
        let file = settings_file().ok_or(io::ErrorKind::NotFound)?;
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, self.tag())
    }
}

/// The only file that the programs write.
fn settings_file() -> Option<PathBuf> {
    let settings = if cfg!(windows) {
        PathBuf::from(env::var_os("APPDATA")?)
    } else {
        env::home_dir()?.join(".config")
    };
    Some(settings.join("steam-voucher-helper").join("language.txt"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(saved: Option<&str>, system: &[&str]) -> Language {
        Language::pick(saved, system.iter().map(|tag| tag.to_string()))
    }

    #[test]
    fn follows_the_system() {
        assert_eq!(pick(None, &["fr-FR", "en-US"]), Language::French);
        assert_eq!(pick(None, &["fr-CA"]), Language::French);
        assert_eq!(pick(None, &["en_US.UTF-8", "fr"]), Language::English);
    }

    #[test]
    fn uses_the_next_language_of_the_user_then_english() {
        assert_eq!(pick(None, &["de-DE", "fr-FR"]), Language::French);
        assert_eq!(pick(None, &["de-DE", "frr"]), Language::English);
        assert_eq!(pick(None, &[]), Language::English);
    }

    #[test]
    fn the_choice_of_the_user_comes_first() {
        assert_eq!(pick(Some("en"), &["fr-FR"]), Language::English);
        assert_eq!(pick(Some("fr\r\n"), &["en-US"]), Language::French);
        assert_eq!(pick(Some("damaged"), &["fr-FR"]), Language::French);
    }
}
