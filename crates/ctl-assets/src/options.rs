use super::*;

use ctl_core::types::Name;
use serde::Deserializer;

// NOTE !!!!!!!!!
// Modifying most things in this file has to be backwards compatible to preserve user data.

fn ok_or_default<'de, T, D>(deserializer: D) -> Result<T, D::Error>
where
    T: DeserializeOwned + Default,
    D: Deserializer<'de>,
{
    Ok(T::deserialize(deserializer).unwrap_or_else(|err| {
        log::error!(
            "failed to deserialize type {}, using default, error: {:?}",
            std::any::type_name::<T>(),
            err
        );
        T::default()
    }))
}

// NOTE: modifying this struct has to be backwards compatible to preserve user data.
#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Options {
    #[serde(deserialize_with = "ok_or_default")]
    pub account: AccountOptions,
    #[serde(deserialize_with = "ok_or_default")]
    pub volume: VolumeOptions,
    #[serde(deserialize_with = "ok_or_default")]
    pub theme: Theme,
    #[serde(deserialize_with = "ok_or_default")]
    pub graphics: GraphicsOptions,
    #[serde(deserialize_with = "ok_or_default")]
    pub cursor: CursorOptions,
    #[serde(deserialize_with = "ok_or_default")]
    pub gameplay: GameplayOptions,
}

// NOTE: modifying this struct has to be backwards compatible to preserve user data.
#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CustomThemes(pub Vec<CustomTheme>);

#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CustomTheme {
    pub name: Name,
    pub palette: Theme,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AccountOptions {
    pub auto_login: bool,
}

impl Default for AccountOptions {
    fn default() -> Self {
        Self { auto_login: true }
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GraphicsOptions {
    pub display: GraphicsDisplayOptions,
    pub crt: GraphicsCrtOptions,
    pub lights: GraphicsLightsOptions,
    pub colors: GraphicsColorsOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GraphicsDisplayOptions {
    pub vsync: bool,
}

impl Default for GraphicsDisplayOptions {
    fn default() -> Self {
        Self { vsync: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GraphicsCrtOptions {
    pub enabled: bool,
    #[serde(skip)]
    pub curvature: f32,
    #[serde(skip)]
    pub vignette: f32,
    #[serde(skip)]
    pub scanlines: f32,
}

impl Default for GraphicsCrtOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            curvature: 0.05,
            vignette: 0.2,
            scanlines: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GraphicsColorsOptions {
    pub blue: f32,
    pub saturation: f32,
    pub brightness: f32,
}

impl Default for GraphicsColorsOptions {
    fn default() -> Self {
        Self {
            blue: 1.0,
            saturation: 1.0,
            brightness: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GraphicsLightsOptions {
    pub telegraph_color: ThemeColor,
    pub telegraph_brightness: f32,
    pub telegraph_width: f32,
    pub perfect_color: ThemeColor,
}

impl Default for GraphicsLightsOptions {
    fn default() -> Self {
        Self {
            telegraph_color: ThemeColor::Light,
            telegraph_brightness: 0.5,
            telegraph_width: 0.05,
            perfect_color: ThemeColor::Highlight,
        }
    }
}

impl GraphicsLightsOptions {
    pub fn telegraph_brightness(&self, palette_swap: f32) -> f32 {
        let swap_t = palette_swap * 2.0 - 1.0;
        let modifier = (1.0 - self.telegraph_brightness) * swap_t;
        1.0 + modifier
    }
}

#[test]
fn test_brightness() {
    let mut options = GraphicsLightsOptions {
        telegraph_brightness: 1.0,
        ..default()
    };
    assert_eq!(options.telegraph_brightness(0.0), 1.0);
    assert_eq!(options.telegraph_brightness(0.5), 1.0);
    assert_eq!(options.telegraph_brightness(1.0), 1.0);

    options.telegraph_brightness = 0.5;
    assert_eq!(options.telegraph_brightness(0.0), 0.5);
    assert_eq!(options.telegraph_brightness(0.5), 1.0);
    assert_eq!(options.telegraph_brightness(1.0), 1.5);

    options.telegraph_brightness = 0.0;
    assert_eq!(options.telegraph_brightness(0.0), 0.0);
    assert_eq!(options.telegraph_brightness(0.5), 1.0);
    assert_eq!(options.telegraph_brightness(1.0), 2.0);
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CursorOptions {
    /// Render the trail.
    pub show_trail: bool,
    /// Radius of the trail.
    pub inner_radius: f32,
    /// Render the radius of the player's collider where it's counted as perfectly inside of the light.
    pub show_perfect_radius: bool,
    /// Size of the *perfect radius*.
    pub outer_radius: f32,
    /// Color of the *perfect radius*.
    pub outer_color: ThemeColor,
    /// Display rhythm feedback circles during gameplay.
    pub show_rhythm_circles: bool,
    /// Display only missed rhythm circles.
    pub show_rhythm_only_miss: bool,
}

impl Default for CursorOptions {
    fn default() -> Self {
        Self {
            show_trail: true,
            inner_radius: 0.15,
            show_perfect_radius: true,
            outer_radius: 0.05,
            outer_color: ThemeColor::Light,
            show_rhythm_circles: true,
            show_rhythm_only_miss: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GameplayOptions {
    /// Music offset in ms.
    pub music_offset: f32,
}

impl Default for GameplayOptions {
    fn default() -> Self {
        Self { music_offset: 0.0 }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Theme {
    pub dark: Color,
    pub light: Color,
    pub danger: Color,
    pub highlight: Color,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum ThemeColor {
    Dark,
    Light,
    Danger,
    Highlight,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct VolumeOptions {
    /// Volume in range `0..=100`.
    pub master: f32, // TODO: range should be part of the type
    pub main_music_enabled: bool,
}

impl VolumeOptions {
    pub fn master(&self) -> f32 {
        self.master / 100.0
    }

    pub fn music(&self) -> f32 {
        self.master()
    }

    pub fn main_music(&self) -> f32 {
        if self.main_music_enabled {
            self.master()
        } else {
            0.0
        }
    }

    pub fn sfx(&self) -> f32 {
        self.master()
    }
}

impl Default for VolumeOptions {
    fn default() -> Self {
        Self {
            master: 50.0,
            main_music_enabled: true,
        }
    }
}

impl Theme {
    pub fn new(dark: &str, light: &str, danger: &str, highlight: &str) -> anyhow::Result<Self> {
        Ok(Self {
            dark: Color::try_from(dark)?,
            light: Color::try_from(light)?,
            danger: Color::try_from(danger)?,
            highlight: Color::try_from(highlight)?,
        })
    }

    pub fn classic() -> Self {
        Self::new("#000000", "#ffffff", "#ff0000", "#00ffff").unwrap()
    }

    pub fn stargazer() -> Self {
        Self::new("#162246", "#f9bc76", "#ad3454", "#1e8294").unwrap()
    }

    pub fn corruption() -> Self {
        Self::new("#2b172a", "#db9d51", "#a23f6d", "#30aabb").unwrap()
    }

    pub fn linksider() -> Self {
        Self::new("#46425E", "#FFEECC", "#FF6973", "#00B9BE").unwrap()
    }

    pub fn frostlight() -> Self {
        Self::new("#18284A", "#EBF9FF", "#D75672", "#369ADD").unwrap()
    }

    pub fn oxide() -> Self {
        Self::new("#2B303A", "#209C77", "#AF4C12", "#1f6682").unwrap()
    }

    /// Make `dark` color transparent black.
    pub fn transparent(self) -> Self {
        Self {
            dark: Color::TRANSPARENT_BLACK,
            ..self
        }
    }

    pub fn get_color(&self, color: ThemeColor) -> Color {
        match color {
            ThemeColor::Dark => self.dark,
            ThemeColor::Light => self.light,
            ThemeColor::Danger => self.danger,
            ThemeColor::Highlight => self.highlight,
        }
    }

    pub fn swap(self, t: f32) -> Self {
        Self {
            light: Color::lerp(self.light, self.dark, t),
            dark: Color::lerp(self.dark, self.light, t),
            ..self
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        if cfg!(feature = "demo") {
            Self::classic()
        } else {
            Self::frostlight()
        }
    }
}
