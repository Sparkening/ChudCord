use chudcord_core::identity::UserId;
use chudcord_core::theme::{parse_hex_rgba, ChudTheme};
use iced::{
    border,
    widget::{button, container, text_input},
    Background, Border, Color, Shadow, Theme, Vector,
};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_rail: Color,
    pub bg_sidebar: Color,
    pub bg_chat: Color,
    pub bg_surface: Color,
    pub bg_input: Color,
    pub bg_hover: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub border: Color,
    pub status_online: Color,
    pub status_idle: Color,
    pub status_dnd: Color,
    pub status_offline: Color,
    pub danger: Color,
    pub success: Color,
    pub radius: f32,
}

impl Palette {
    pub fn from_theme(theme: &ChudTheme) -> Self {
        let c = &theme.colors;
        Self {
            bg_rail: hex_color(&c.bg_rail, Color::from_rgb(0.05, 0.05, 0.07)),
            bg_sidebar: hex_color(&c.bg_sidebar, Color::from_rgb(0.07, 0.08, 0.11)),
            bg_chat: hex_color(&c.bg_chat, Color::from_rgb(0.09, 0.10, 0.13)),
            bg_surface: hex_color(&c.bg_surface, Color::from_rgb(0.13, 0.14, 0.18)),
            bg_input: hex_color(&c.bg_input, Color::from_rgb(0.14, 0.15, 0.20)),
            bg_hover: hex_color(&c.bg_hover, Color::from_rgb(0.15, 0.17, 0.23)),
            accent: hex_color(&c.accent, Color::from_rgb(0.39, 0.40, 0.95)),
            accent_hover: hex_color(&c.accent_hover, Color::from_rgb(0.46, 0.47, 0.96)),
            text_primary: hex_color(&c.text_primary, Color::WHITE),
            text_secondary: hex_color(&c.text_secondary, Color::from_rgb(0.69, 0.72, 0.78)),
            text_muted: hex_color(&c.text_muted, Color::from_rgb(0.44, 0.47, 0.54)),
            border: hex_color(&c.border, Color::from_rgb(0.15, 0.16, 0.22)),
            status_online: hex_color(&c.status_online, Color::from_rgb(0.13, 0.77, 0.37)),
            status_idle: hex_color(&c.status_idle, Color::from_rgb(0.96, 0.62, 0.04)),
            status_dnd: hex_color(&c.status_dnd, Color::from_rgb(0.94, 0.27, 0.27)),
            status_offline: hex_color(&c.status_offline, Color::from_rgb(0.39, 0.42, 0.48)),
            danger: hex_color(&c.danger, Color::from_rgb(0.94, 0.27, 0.27)),
            success: hex_color(&c.success, Color::from_rgb(0.13, 0.77, 0.37)),
            radius: theme.layout.border_radius.clamp(2.0, 20.0),
        }
    }

    pub fn to_iced_theme(&self, name: &str) -> Theme {
        Theme::custom(
            name.to_string(),
            iced::theme::Palette {
                background: self.bg_chat,
                text: self.text_primary,
                primary: self.accent,
                success: self.success,
                warning: self.status_idle,
                danger: self.danger,
            },
        )
    }
}

pub fn hex_color(raw: &str, fallback: Color) -> Color {
    match parse_hex_rgba(raw) {
        Some((r, g, b, a)) => Color::from_rgba(r, g, b, a),
        None => fallback,
    }
}

/// Deterministic pleasant avatar color derived from a UserId.
pub fn user_accent_color(user_id: UserId) -> Color {
    const PALETTE: &[(f32, f32, f32)] = &[
        (0.39, 0.40, 0.95), // Indigo
        (0.93, 0.28, 0.60), // Pink
        (0.08, 0.72, 0.65), // Teal
        (0.96, 0.62, 0.04), // Amber
        (0.55, 0.36, 0.96), // Violet
        (0.06, 0.65, 0.91), // Sky
        (0.20, 0.83, 0.60), // Emerald
        (0.98, 0.45, 0.09), // Orange
    ];
    let idx = (user_id.0[0] as usize) % PALETTE.len();
    let (r, g, b) = PALETTE[idx];
    Color::from_rgb(r, g, b)
}

pub fn panel_style(
    bg: Color,
    border_color: Option<Color>,
    radius: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_color.unwrap_or(Color::TRANSPARENT),
            width: if border_color.is_some() { 1.0 } else { 0.0 },
            radius: border::Radius::from(radius),
        },
        ..Default::default()
    }
}

pub fn elevated_card_style(
    bg: Color,
    border_color: Color,
    radius: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: border::Radius::from(radius),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.42),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 26.0,
        },
        ..Default::default()
    }
}

pub fn speaking_tile_style(
    p: Palette,
    speaking: bool,
) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_surface)),
        border: Border {
            color: if speaking { p.status_online } else { p.border },
            width: if speaking { 2.5 } else { 1.0 },
            radius: border::Radius::from(p.radius + 4.0),
        },
        shadow: if speaking {
            Shadow {
                color: Color {
                    a: 0.35,
                    ..p.status_online
                },
                offset: Vector::new(0.0, 0.0),
                blur_radius: 14.0,
            }
        } else {
            Shadow::default()
        },
        ..Default::default()
    }
}

pub fn circle_badge_style(bg: Color, border_color: Option<Color>) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_color.unwrap_or(Color::TRANSPARENT),
            width: if border_color.is_some() { 2.0 } else { 0.0 },
            radius: border::Radius::from(999.0),
        },
        ..Default::default()
    }
}

pub fn divider_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(color)),
        ..Default::default()
    }
}

pub fn pill_badge_style(bg: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            radius: border::Radius::from(999.0),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn rail_button(
    p: Palette,
    active: bool,
    custom_bg: Option<Color>,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            p.accent
        } else if hovered {
            custom_bg.unwrap_or(p.accent)
        } else {
            custom_bg.unwrap_or(p.bg_surface)
        };
        let radius = if active || hovered { 14.0 } else { 23.0 };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active || hovered {
                Color::WHITE
            } else {
                p.text_primary
            },
            border: Border {
                radius: border::Radius::from(radius),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonTone {
    Primary,
    Success,
    Danger,
    Surface,
}

pub fn toned_button(
    p: Palette,
    tone: ButtonTone,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, text_color, border_col) = match tone {
            ButtonTone::Primary => (
                if hovered { p.accent_hover } else { p.accent },
                Color::WHITE,
                Color::TRANSPARENT,
            ),
            ButtonTone::Success => (
                if hovered {
                    Color { a: 0.88, ..p.success }
                } else {
                    p.success
                },
                Color::WHITE,
                Color::TRANSPARENT,
            ),
            ButtonTone::Danger => (
                if hovered {
                    Color { a: 0.86, ..p.danger }
                } else {
                    p.danger
                },
                Color::WHITE,
                Color::TRANSPARENT,
            ),
            ButtonTone::Surface => (
                if hovered { p.bg_hover } else { p.bg_surface },
                p.text_primary,
                p.border,
            ),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border_col,
                width: if tone == ButtonTone::Surface { 1.0 } else { 0.0 },
                radius: border::Radius::from(p.radius.min(10.0)),
            },
            ..Default::default()
        }
    }
}

pub fn primary_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => p.accent_hover,
            _ => p.accent,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: Color::WHITE,
            border: Border {
                radius: border::Radius::from(p.radius.min(10.0)),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn danger_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered => Color {
                a: 0.86,
                ..p.danger
            },
            _ => p.danger,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: Color::WHITE,
            border: Border {
                radius: border::Radius::from(p.radius.min(10.0)),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn ghost_button(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            Some(Background::Color(p.bg_hover))
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(p.bg_surface))
                }
                _ => None,
            }
        };
        button::Style {
            background: bg,
            text_color: if active {
                p.text_primary
            } else {
                p.text_secondary
            },
            border: Border {
                radius: border::Radius::from(p.radius.min(8.0)),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn icon_danger_toggle(
    p: Palette,
    is_alert: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if is_alert {
            Some(Background::Color(Color {
                a: 0.22,
                ..p.danger
            }))
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(p.bg_hover))
                }
                _ => None,
            }
        };
        button::Style {
            background: bg,
            text_color: if is_alert { p.danger } else { p.text_secondary },
            border: Border {
                radius: border::Radius::from(8.0),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn surface_button(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            p.accent
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => p.bg_hover,
                _ => p.bg_surface,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { Color::WHITE } else { p.text_primary },
            border: Border {
                color: if active { p.accent } else { p.border },
                width: 1.0,
                radius: border::Radius::from(p.radius.min(10.0)),
            },
            ..Default::default()
        }
    }
}

pub fn reaction_pill(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            Color { a: 0.22, ..p.accent }
        } else {
            match status {
                button::Status::Hovered => p.bg_hover,
                _ => p.bg_surface,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { p.text_primary } else { p.text_secondary },
            border: Border {
                color: if active { p.accent } else { p.border },
                width: 1.0,
                radius: border::Radius::from(999.0),
            },
            ..Default::default()
        }
    }
}

pub fn transparent_input(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, _| text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: border::Radius::from(0.0),
        },
        icon: p.text_muted,
        placeholder: p.text_muted,
        value: p.text_primary,
        selection: p.accent,
    }
}

pub fn themed_input(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let border_color = match status {
            text_input::Status::Focused { .. } => p.accent,
            text_input::Status::Hovered => p.text_muted,
            _ => p.border,
        };
        text_input::Style {
            background: Background::Color(p.bg_input),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: border::Radius::from(p.radius.min(10.0)),
            },
            icon: p.text_muted,
            placeholder: p.text_muted,
            value: p.text_primary,
            selection: p.accent,
        }
    }
}
