// What the Settings panel (Cmd+,) changes, kept in the cache dir like the zoom. Every instance
// reads it again when its window gets focus, so a change in one reaches the others.

use serde::{Deserialize, Serialize};

use crate::style::{Accent, ThemeName};
use crate::utils::{get_cache, save_to_cache};

const SETTINGS_CACHE_FILE: &str = "settings.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    Dark,
    Light,
    System, // Follows the system's light or dark appearance
}

// Another organization whose people count as colleagues, like the rest of a corporate group
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupDomain {
    pub domain: String,
    pub tenant: String, // The one the domain signs in to
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    pub dark_theme: ThemeName,
    pub light_theme: ThemeName,
    pub accent: Option<Accent>, // None keeps the theme's own
    pub notifications: bool,
    pub notification_previews: bool, // Shows what a message says, not only who sent it
    pub group: Vec<GroupDomain>,       // My own organization always counts
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::Dark,
            dark_theme: ThemeName::CrewsDark,
            light_theme: ThemeName::Paper,
            accent: None,
            notifications: true,
            notification_previews: true,
            group: Vec::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let mut settings = get_cache::<Settings>(SETTINGS_CACHE_FILE).unwrap_or_default();
        // A hand-edited file could put a theme in the wrong slot
        if settings.dark_theme.is_light() {
            settings.dark_theme = Settings::default().dark_theme;
        }
        if !settings.light_theme.is_light() {
            settings.light_theme = Settings::default().light_theme;
        }
        settings
    }

    pub fn save(&self) {
        save_to_cache(SETTINGS_CACHE_FILE, self);
    }

    pub fn theme(&self, system_dark: bool) -> ThemeName {
        let dark = match self.appearance {
            Appearance::Dark => true,
            Appearance::Light => false,
            Appearance::System => system_dark,
        };
        if dark { self.dark_theme } else { self.light_theme }
    }

    // Picking a theme of the other kind switches a fixed appearance over to it
    pub fn pick_theme(&mut self, theme: ThemeName) {
        if theme.is_light() {
            self.light_theme = theme;
            if self.appearance == Appearance::Dark {
                self.appearance = Appearance::Light;
            }
        } else {
            self.dark_theme = theme;
            if self.appearance == Appearance::Light {
                self.appearance = Appearance::Dark;
            }
        }
    }
}

// iced pins the window's appearance to the app's theme, so the window never sees the system change
// and iced's own theme_changes() stays quiet. Asks the system instead, every minute and when the
// window gets focus. Dark when it can't tell.
#[cfg(not(target_os = "macos"))]
pub fn system_is_dark() -> bool {
    // The freedesktop appearance setting (GNOME, KDE, COSMIC…) on Linux, the apps theme in the
    // registry on Windows
    !matches!(dark_light::detect(), Ok(dark_light::Mode::Light))
}

#[cfg(target_os = "macos")]
pub fn system_is_dark() -> bool {
    match std::process::Command::new("defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output()
    {
        // The key only exists in dark mode
        Ok(output) => String::from_utf8_lossy(&output.stdout).trim() == "Dark",
        Err(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_a_light_theme_switches_a_dark_appearance() {
        let mut settings = Settings::default();
        settings.pick_theme(ThemeName::Sand);
        assert_eq!(settings.appearance, Appearance::Light);
        assert_eq!(settings.theme(true), ThemeName::Sand);
        assert_eq!(settings.dark_theme, ThemeName::CrewsDark);
    }

    #[test]
    fn following_macos_keeps_the_appearance() {
        let mut settings = Settings { appearance: Appearance::System, ..Settings::default() };
        settings.pick_theme(ThemeName::Nord);
        assert_eq!(settings.appearance, Appearance::System);
        assert_eq!(settings.theme(true), ThemeName::Nord);
        assert_eq!(settings.theme(false), ThemeName::Paper);
    }

    #[test]
    fn reads_the_saved_names() {
        let settings: Settings =
            serde_json::from_str(r#"{"appearance":"system","dark_theme":"high-contrast","accent":"teal"}"#).unwrap();
        assert_eq!(settings.dark_theme, ThemeName::HighContrast);
        assert_eq!(settings.light_theme, ThemeName::Paper);
        assert_eq!(settings.accent, Some(Accent::Teal));
    }
}
