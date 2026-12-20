use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageDensity {
    Cozy,
    Compact,
}

impl std::fmt::Display for MessageDensity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MessageDensity::Cozy => write!(f, "Cozy"),
            MessageDensity::Compact => write!(f, "Compact"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeColors {
    pub bg_rail: String,
    pub bg_sidebar: String,
    pub bg_chat: String,
    pub bg_surface: String,
    pub bg_input: String,
    pub bg_hover: String,
    pub accent: String,
    pub accent_hover: String,
    pub text_primary: String,
    pub text_secondary: String,
    pub text_muted: String,
    pub border: String,
    pub status_online: String,
    pub status_idle: String,
    pub status_dnd: String,
    pub status_offline: String,
    pub danger: String,
    pub success: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeTypography {
    pub font_family: String,
    pub base_size: f32,
    pub code_size: f32,
    pub heading_size: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeLayout {
    pub border_radius: f32,
    pub message_spacing: f32,
    pub sidebar_width: f32,
    pub member_list_width: f32,
    pub density: MessageDensity,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ThemeSounds {
    pub message_sound: Option<String>,
    pub mention_sound: Option<String>,
    pub voice_join_sound: Option<String>,
    pub voice_leave_sound: Option<String>,
    pub mute_sound: Option<String>,
    pub deafen_sound: Option<String>,
}

/// Declarative, human-editable TOML theme definition for ChudCord.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChudTheme {
    pub name: String,
    pub author: String,
    pub is_dark: bool,
    pub colors: ThemeColors,
    pub typography: ThemeTypography,
    pub layout: ThemeLayout,
    #[serde(default)]
    pub sounds: ThemeSounds,
}

impl ChudTheme {
    pub fn to_toml(&self) -> CoreResult<String> {
        toml::to_string_pretty(self).map_err(|e| CoreError::Serialization(e.to_string()))
    }

    pub fn from_toml(raw: &str) -> CoreResult<Self> {
        toml::from_str(raw).map_err(|e| CoreError::InvalidFormat(format!("invalid theme TOML: {e}")))
    }

    pub fn built_in_presets() -> Vec<Self> {
        vec![
            Self::discord_dark(),
            Self::discord_classic(),
            Self::chud_dark(),
            Self::oled_pitch(),
            Self::catppuccin_mocha(),
            Self::nord_frost(),
            Self::chud_light(),
        ]
    }

    /// Current Discord Desktop Visual Refresh (2025/2026 Ash/Dark palette).
    pub fn discord_dark() -> Self {
        Self {
            name: "Discord Dark".into(),
            author: "ChudCord".into(),
            is_dark: true,
            colors: ThemeColors {
                bg_rail: "#121214".into(),
                bg_sidebar: "#161619".into(),
                bg_chat: "#1A1A1E".into(),
                bg_surface: "#202024".into(),
                bg_input: "#222327".into(),
                bg_hover: "#26272D".into(),
                accent: "#5865F2".into(),
                accent_hover: "#4752C4".into(),
                text_primary: "#F2F3F5".into(),
                text_secondary: "#DBDEE1".into(),
                text_muted: "#949BA4".into(),
                border: "#26262B".into(),
                status_online: "#23A55A".into(),
                status_idle: "#F0B232".into(),
                status_dnd: "#F23F43".into(),
                status_offline: "#80848E".into(),
                danger: "#DA373C".into(),
                success: "#23A55A".into(),
            },
            typography: ThemeTypography {
                font_family: "Segoe UI".into(),
                base_size: 15.0,
                code_size: 13.5,
                heading_size: 20.0,
            },
            layout: ThemeLayout {
                border_radius: 10.0,
                message_spacing: 4.0,
                sidebar_width: 240.0,
                member_list_width: 240.0,
                density: MessageDensity::Cozy,
            },
            sounds: ThemeSounds::default(),
        }
    }

    /// Classic pre-refresh Discord Dark palette (#1E1F22 rail / #2B2D31 sidebar / #313338 chat).
    pub fn discord_classic() -> Self {
        Self {
            name: "Discord Classic".into(),
            author: "ChudCord".into(),
            is_dark: true,
            colors: ThemeColors {
                bg_rail: "#1E1F22".into(),
                bg_sidebar: "#2B2D31".into(),
                bg_chat: "#313338".into(),
                bg_surface: "#232428".into(),
                bg_input: "#383A40".into(),
                bg_hover: "#35373C".into(),
                accent: "#5865F2".into(),
                accent_hover: "#4752C4".into(),
                text_primary: "#F2F3F5".into(),
                text_secondary: "#DBDEE1".into(),
                text_muted: "#949BA4".into(),
                border: "#1F2023".into(),
                status_online: "#23A55A".into(),
                status_idle: "#F0B232".into(),
                status_dnd: "#F23F43".into(),
                status_offline: "#80848E".into(),
                danger: "#DA373C".into(),
                success: "#23A55A".into(),
            },
            typography: ThemeTypography {
                font_family: "Segoe UI".into(),
                base_size: 15.0,
                code_size: 13.5,
                heading_size: 20.0,
            },
            layout: ThemeLayout {
                border_radius: 8.0,
                message_spacing: 4.0,
                sidebar_width: 240.0,
                member_list_width: 240.0,
                density: MessageDensity::Cozy,
            },
            sounds: ThemeSounds::default(),
        }
    }

    pub fn chud_dark() -> Self {
        Self {
            name: "Obsidian Dark".into(),
            author: "ChudCord".into(),
            is_dark: true,
            colors: ThemeColors {
                bg_rail: "#0D0E12".into(),
                bg_sidebar: "#13151B".into(),
                bg_chat: "#181A22".into(),
                bg_surface: "#20232E".into(),
                bg_input: "#232734".into(),
                bg_hover: "#272B3A".into(),
                accent: "#6366F1".into(),
                accent_hover: "#7578F5".into(),
                text_primary: "#F3F5F9".into(),
                text_secondary: "#B0B7C6".into(),
                text_muted: "#6F778A".into(),
                border: "#252938".into(),
                status_online: "#22C55E".into(),
                status_idle: "#F59E0B".into(),
                status_dnd: "#EF4444".into(),
                status_offline: "#646B7A".into(),
                danger: "#EF4444".into(),
                success: "#22C55E".into(),
            },
            typography: ThemeTypography {
                font_family: "Segoe UI".into(),
                base_size: 14.5,
                code_size: 13.0,
                heading_size: 18.0,
            },
            layout: ThemeLayout {
                border_radius: 10.0,
                message_spacing: 6.0,
                sidebar_width: 248.0,
                member_list_width: 236.0,
                density: MessageDensity::Cozy,
            },
            sounds: ThemeSounds::default(),
        }
    }

    pub fn oled_pitch() -> Self {
        let mut t = Self::chud_dark();
        t.name = "OLED Pitch".into();
        t.colors.bg_rail = "#000000".into();
        t.colors.bg_sidebar = "#060709".into();
        t.colors.bg_chat = "#0B0C10".into();
        t.colors.bg_surface = "#13151B".into();
        t.colors.bg_input = "#171A21".into();
        t.colors.bg_hover = "#1F232D".into();
        t.colors.border = "#1D202A".into();
        t.colors.accent = "#7C5CFF".into();
        t.colors.accent_hover = "#9175FF".into();
        t
    }

    pub fn catppuccin_mocha() -> Self {
        let mut t = Self::chud_dark();
        t.name = "Catppuccin Mocha".into();
        t.colors.bg_rail = "#11111B".into();
        t.colors.bg_sidebar = "#181825".into();
        t.colors.bg_chat = "#1E1E2E".into();
        t.colors.bg_surface = "#26263A".into();
        t.colors.bg_input = "#313244".into();
        t.colors.bg_hover = "#3B3D54".into();
        t.colors.accent = "#CBA6F7".into();
        t.colors.accent_hover = "#DDBFF9".into();
        t.colors.text_primary = "#CDD6F4".into();
        t.colors.text_secondary = "#BAC2DE".into();
        t.colors.text_muted = "#7F849C".into();
        t.colors.border = "#313244".into();
        t.colors.status_online = "#A6E3A1".into();
        t.colors.status_idle = "#F9E2AF".into();
        t.colors.status_dnd = "#F38BA8".into();
        t.colors.danger = "#F38BA8".into();
        t.colors.success = "#A6E3A1".into();
        t
    }

    pub fn nord_frost() -> Self {
        let mut t = Self::chud_dark();
        t.name = "Nord Frost".into();
        t.colors.bg_rail = "#242933".into();
        t.colors.bg_sidebar = "#2E3440".into();
        t.colors.bg_chat = "#353C4A".into();
        t.colors.bg_surface = "#3B4252".into();
        t.colors.bg_input = "#434C5E".into();
        t.colors.bg_hover = "#4C566A".into();
        t.colors.accent = "#88C0D0".into();
        t.colors.accent_hover = "#8FBCBB".into();
        t.colors.text_primary = "#ECEFF4".into();
        t.colors.text_secondary = "#D8DEE9".into();
        t.colors.text_muted = "#9AA5B8".into();
        t.colors.border = "#434C5E".into();
        t.colors.status_online = "#A3BE8C".into();
        t.colors.status_idle = "#EBCB8B".into();
        t.colors.status_dnd = "#BF616A".into();
        t
    }

    pub fn chud_light() -> Self {
        Self {
            name: "Chud Light".into(),
            author: "ChudCord".into(),
            is_dark: false,
            colors: ThemeColors {
                bg_rail: "#DCE0E8".into(),
                bg_sidebar: "#E9ECF2".into(),
                bg_chat: "#F8F9FC".into(),
                bg_surface: "#FFFFFF".into(),
                bg_input: "#EEF1F6".into(),
                bg_hover: "#E2E6EF".into(),
                accent: "#4F5CE6".into(),
                accent_hover: "#3E4BD4".into(),
                text_primary: "#1C1F26".into(),
                text_secondary: "#4A5162".into(),
                text_muted: "#767E91".into(),
                border: "#D5DAE4".into(),
                status_online: "#1F9650".into(),
                status_idle: "#D99B16".into(),
                status_dnd: "#DC3545".into(),
                status_offline: "#8E96A8".into(),
                danger: "#D9303E".into(),
                success: "#1F9650".into(),
            },
            typography: ThemeTypography {
                font_family: "Inter".into(),
                base_size: 14.5,
                code_size: 13.0,
                heading_size: 18.0,
            },
            layout: ThemeLayout {
                border_radius: 10.0,
                message_spacing: 10.0,
                sidebar_width: 240.0,
                member_list_width: 228.0,
                density: MessageDensity::Cozy,
            },
            sounds: ThemeSounds::default(),
        }
    }
}

/// Parse `#RRGGBB` or `#RRGGBBAA` into normalized `(r, g, b, a)` floats in `0.0..=1.0`.
pub fn parse_hex_rgba(hex_str: &str) -> Option<(f32, f32, f32, f32)> {
    let s = hex_str.trim().trim_start_matches('#');
    match s.len() {
        6 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            Some((r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0))
        }
        8 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            let a = u8::from_str_radix(&s[6..8], 16).ok()?;
            Some((
                r as f32 / 255.0,
                g as f32 / 255.0,
                b as f32 / 255.0,
                a as f32 / 255.0,
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_toml_roundtrip() {
        let dark = ChudTheme::chud_dark();
        let toml_str = dark.to_toml().expect("serialize");
        let parsed = ChudTheme::from_toml(&toml_str).expect("deserialize");
        assert_eq!(dark, parsed);
    }

    #[test]
    fn hex_rgba_parser() {
        let (r, g, b, a) = parse_hex_rgba("#5865F2").expect("parse");
        assert!((r - 0.345).abs() < 0.01);
        assert!((g - 0.396).abs() < 0.01);
        assert!((b - 0.949).abs() < 0.01);
        assert_eq!(a, 1.0);
    }
}
