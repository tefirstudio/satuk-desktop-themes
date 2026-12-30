use serde::{Serialize, Serializer};

pub const COLOR_TOKENS: [&str; 9] = [
    "background",
    "surface",
    "text",
    "text-muted",
    "accent",
    "accent-text",
    "border",
    "focus",
    "danger",
];

pub const FAMILIES: [&str; 4] = ["system", "sans", "serif", "mono"];
pub const WEIGHTS: [&str; 3] = ["regular", "medium", "bold"];
pub const WALLPAPER_MODES: [&str; 3] = ["centered", "scaled", "tiled"];

pub const MIN_SCALE: f64 = 0.75;
pub const MAX_SCALE: f64 = 2.0;
pub const MIN_UNIT: i64 = 2;
pub const MAX_UNIT: i64 = 16;
pub const MAX_BORDER: i64 = 8;
pub const MIN_TEXT_CONTRAST: f64 = 4.5;
pub const MIN_FOCUS_CONTRAST: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&self.hex())
    }
}

impl Color {
    pub fn parse(text: &str) -> Option<Color> {
        let digits = text.strip_prefix('#')?;
        let (red, green, blue) = match digits.len() {
            3 => {
                let mut channels = [0u8; 3];
                let mut letters = digits.chars();
                for channel in &mut channels {
                    let letter = letters.next()?;
                    if !letter.is_ascii_hexdigit() {
                        return None;
                    }
                    *channel = u8::from_str_radix(&format!("{letter}{letter}"), 16).ok()?;
                }
                if letters.next().is_some() {
                    return None;
                }
                (channels[0], channels[1], channels[2])
            }
            6 => {
                if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
                    return None;
                }
                let red = u8::from_str_radix(&digits[0..2], 16).ok()?;
                let green = u8::from_str_radix(&digits[2..4], 16).ok()?;
                let blue = u8::from_str_radix(&digits[4..6], 16).ok()?;
                (red, green, blue)
            }
            _ => return None,
        };
        Some(Color { red, green, blue })
    }

    pub fn hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }

    pub fn luminance(&self) -> f64 {
        let channel = |value: u8| {
            let found = f64::from(value) / 255.0;
            if found <= 0.04045 {
                found / 12.92
            } else {
                ((found + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(self.red) + 0.7152 * channel(self.green) + 0.0722 * channel(self.blue)
    }
}

pub fn contrast_ratio(first: &Color, second: &Color) -> f64 {
    let light = first.luminance().max(second.luminance());
    let dark = first.luminance().min(second.luminance());
    (light + 0.05) / (dark + 0.05)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Colors {
    pub background: Color,
    pub surface: Color,
    pub text: Color,
    #[serde(rename = "text-muted")]
    pub text_muted: Color,
    pub accent: Color,
    #[serde(rename = "accent-text")]
    pub accent_text: Color,
    pub border: Color,
    pub focus: Color,
    pub danger: Color,
}

impl Colors {
    pub fn get(&self, token: &str) -> Option<Color> {
        match token {
            "background" => Some(self.background),
            "surface" => Some(self.surface),
            "text" => Some(self.text),
            "text-muted" => Some(self.text_muted),
            "accent" => Some(self.accent),
            "accent-text" => Some(self.accent_text),
            "border" => Some(self.border),
            "focus" => Some(self.focus),
            "danger" => Some(self.danger),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Family {
    System,
    Sans,
    Serif,
    Mono,
}

impl Family {
    pub fn parse(value: &str) -> Option<Family> {
        match value {
            "system" => Some(Family::System),
            "sans" => Some(Family::Sans),
            "serif" => Some(Family::Serif),
            "mono" => Some(Family::Mono),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Family::System => "system",
            Family::Sans => "sans",
            Family::Serif => "serif",
            Family::Mono => "mono",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Weight {
    Regular,
    Medium,
    Bold,
}

impl Weight {
    pub fn parse(value: &str) -> Option<Weight> {
        match value {
            "regular" => Some(Weight::Regular),
            "medium" => Some(Weight::Medium),
            "bold" => Some(Weight::Bold),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Weight::Regular => "regular",
            Weight::Medium => "medium",
            Weight::Bold => "bold",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Typography {
    pub scale: f64,
    pub family: Family,
    pub weight: Weight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Spacing {
    pub unit: u32,
    pub gaps: i32,
    pub outer_gaps: i32,
    pub panel_height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Shape {
    pub radius: i32,
    pub border_width: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct MotionLimits {
    pub duration_ms: u32,
    pub allowed: bool,
    pub reduced: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WallpaperMode {
    Centered,
    Scaled,
    Tiled,
}

impl WallpaperMode {
    pub fn parse(value: &str) -> Option<WallpaperMode> {
        match value {
            "centered" => Some(WallpaperMode::Centered),
            "scaled" => Some(WallpaperMode::Scaled),
            "tiled" => Some(WallpaperMode::Tiled),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            WallpaperMode::Centered => "centered",
            WallpaperMode::Scaled => "scaled",
            WallpaperMode::Tiled => "tiled",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Wallpaper {
    pub path: String,
    pub mode: WallpaperMode,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tokens {
    pub colors: Colors,
    pub typography: Typography,
    pub spacing: Spacing,
    pub shape: Shape,
    pub motion: MotionLimits,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallpaper: Option<Wallpaper>,
}

pub fn wallpaper_path_ok(text: &str) -> bool {
    if text.is_empty() || text.starts_with('/') || text.ends_with('/') || text.contains('\\') {
        return false;
    }
    if text.contains(':') || text.contains('\0') {
        return false;
    }
    text.split('/')
        .all(|part| !part.is_empty() && part != "." && part != ".." && !part.starts_with('~'))
}

pub fn wallpaper_rejected_part(text: &str) -> &'static str {
    if text.starts_with('/') {
        "absolute"
    } else if text.split('/').any(|part| part == "..") {
        "parent"
    } else if text.split('/').any(|part| part.starts_with('~')) {
        "home"
    } else {
        "relative"
    }
}
