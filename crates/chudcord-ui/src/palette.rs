use chudcord_core::identity::UserId;
use chudcord_core::theme::{parse_hex_rgba, ChudTheme};
use iced::{
    border, font,
    widget::{button, container, scrollable, text_input, toggler},
    Background, Border, Color, Font, Shadow, Theme, Vector,
};

pub const BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..Font::DEFAULT
};

pub const SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::DEFAULT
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
            bg_rail: hex_color(&c.bg_rail, Color::from_rgb8(0x12, 0x12, 0x14)),
            bg_sidebar: hex_color(&c.bg_sidebar, Color::from_rgb8(0x16, 0x16, 0x19)),
            bg_chat: hex_color(&c.bg_chat, Color::from_rgb8(0x1A, 0x1A, 0x1E)),
            bg_surface: hex_color(&c.bg_surface, Color::from_rgb8(0x20, 0x20, 0x24)),
            bg_input: hex_color(&c.bg_input, Color::from_rgb8(0x22, 0x23, 0x27)),
            bg_hover: hex_color(&c.bg_hover, Color::from_rgb8(0x26, 0x27, 0x2D)),
            accent: hex_color(&c.accent, Color::from_rgb8(0x58, 0x65, 0xF2)),
            accent_hover: hex_color(&c.accent_hover, Color::from_rgb8(0x47, 0x52, 0xC4)),
            text_primary: hex_color(&c.text_primary, Color::from_rgb8(0xF2, 0xF3, 0xF5)),
            text_secondary: hex_color(&c.text_secondary, Color::from_rgb8(0xDB, 0xDE, 0xE1)),
            text_muted: hex_color(&c.text_muted, Color::from_rgb8(0x94, 0x9B, 0xA4)),
            border: hex_color(&c.border, Color::from_rgb8(0x26, 0x26, 0x2B)),
            status_online: hex_color(&c.status_online, Color::from_rgb8(0x23, 0xA5, 0x5A)),
            status_idle: hex_color(&c.status_idle, Color::from_rgb8(0xF0, 0xB2, 0x32)),
            status_dnd: hex_color(&c.status_dnd, Color::from_rgb8(0xF2, 0x3F, 0x43)),
            status_offline: hex_color(&c.status_offline, Color::from_rgb8(0x80, 0x84, 0x8E)),
            danger: hex_color(&c.danger, Color::from_rgb8(0xDA, 0x37, 0x3C)),
            success: hex_color(&c.success, Color::from_rgb8(0x23, 0xA5, 0x5A)),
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

/// Deterministic Discord-style user avatar color derived from `UserId`.
pub fn user_accent_color(user_id: UserId) -> Color {
    const PALETTE: &[(u8, u8, u8)] = &[
        (0x58, 0x65, 0xF2), // Blurple
        (0xEB, 0x45, 0x9E), // Fuchsia
        (0x23, 0xA5, 0x5A), // Green
        (0xF0, 0xB2, 0x32), // Yellow
        (0xED, 0x42, 0x45), // Red
        (0x3B, 0xA5, 0x5C), // Emerald
        (0x00, 0xA8, 0xFC), // Sky
        (0x9B, 0x59, 0xB6), // Amethyst
    ];
    let idx = (user_id.0[0] as usize) % PALETTE.len();
    let (r, g, b) = PALETTE[idx];
    Color::from_rgb8(r, g, b)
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

/// Discord's subtle full-width message row hover tint (`#2E3035` on dark) + reply highlight.
pub fn discord_message_row_style(
    p: Palette,
    hovered: bool,
    highlighted: bool,
) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let bg = if highlighted {
            Some(Background::Color(Color {
                a: 0.14,
                ..p.accent
            }))
        } else if hovered {
            Some(Background::Color(Color {
                a: 0.45,
                ..p.bg_surface
            }))
        } else {
            None
        };
        container::Style {
            background: bg,
            border: Border {
                color: if highlighted {
                    p.accent
                } else {
                    Color::TRANSPARENT
                },
                width: if highlighted { 1.0 } else { 0.0 },
                radius: border::Radius::from(4.0),
            },
            ..Default::default()
        }
    }
}

/// Discord's floating top-right message action toolbar (`#313338` + `#1F2023` border + drop shadow).
pub fn floating_toolbar_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_chat)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: border::Radius::from(6.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 8.0,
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
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        },
        ..Default::default()
    }
}

pub fn server_dropdown_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(Color::from_rgb8(0x11, 0x12, 0x14))),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: border::Radius::from(6.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 16.0,
        },
        ..Default::default()
    }
}

pub fn speaking_tile_style(p: Palette, speaking: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_surface)),
        border: Border {
            color: if speaking { p.status_online } else { p.border },
            width: if speaking { 2.5 } else { 1.0 },
            radius: border::Radius::from(p.radius + 2.0),
        },
        shadow: if speaking {
            Shadow {
                color: Color {
                    a: 0.38,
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

pub fn circle_badge_style(
    bg: Color,
    border_color: Option<Color>,
) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_color.unwrap_or(Color::TRANSPARENT),
            width: if border_color.is_some() { 2.5 } else { 0.0 },
            radius: border::Radius::from(999.0),
        },
        ..Default::default()
    }
}

/// Overlapping presence dot with surface cutout ring (exact Discord avatar status indicator!).
pub fn status_cutout_dot_style(
    dot_color: Color,
    cutout_bg: Color,
    border_width: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(dot_color)),
        border: Border {
            color: cutout_bg,
            width: border_width,
            radius: border::Radius::from(999.0),
        },
        ..Default::default()
    }
}

pub fn alpha_color(c: Color, alpha: f32) -> Color {
    Color {
        a: alpha.clamp(0.0, 1.0),
        ..c
    }
}

pub fn rounded_top_left_panel(
    bg: Color,
    border_color: Option<Color>,
    radius: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_color.unwrap_or(Color::TRANSPARENT),
            width: if border_color.is_some() { 1.0 } else { 0.0 },
            radius: border::Radius {
                top_left: radius,
                top_right: 0.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
        },
        ..Default::default()
    }
}

/// Current Discord 2025/2026 floating bottom-left user/voice panel spanning rail + sidebar.
pub fn floating_dock_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_surface)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: border::Radius::from(10.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.42),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        ..Default::default()
    }
}

pub fn composer_box_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_input)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: border::Radius::from(10.0),
        },
        ..Default::default()
    }
}

/// Outer shell for Discord's current 300px profile popout (`#222327` surface, soft drop shadow).
pub fn popout_card_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_input)),
        border: Border {
            color: Color {
                r: (p.border.r * 1.18).min(1.0),
                g: (p.border.g * 1.18).min(1.0),
                b: (p.border.b * 1.18).min(1.0),
                a: 1.0,
            },
            width: 1.0,
            radius: border::Radius::from(10.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.58),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        },
        ..Default::default()
    }
}

/// Lifted grouped action card / role pill surface inside Discord's profile popout (`~#2B2C32`).
pub fn popout_group_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let lifted = Color {
            r: (p.bg_hover.r * 1.10).min(1.0),
            g: (p.bg_hover.g * 1.10).min(1.0),
            b: (p.bg_hover.b * 1.10).min(1.0),
            a: 1.0,
        };
        container::Style {
            background: Some(Background::Color(lifted)),
            border: Border {
                color: Color {
                    a: 0.12,
                    ..p.text_primary
                },
                width: 1.0,
                radius: border::Radius::from(8.0),
            },
            ..Default::default()
        }
    }
}

/// Thought-bubble custom status pill & trailing dots inside Discord's profile popout.
pub fn popout_bubble_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let lifted = Color {
            r: (p.bg_hover.r * 1.12).min(1.0),
            g: (p.bg_hover.g * 1.12).min(1.0),
            b: (p.bg_hover.b * 1.12).min(1.0),
            a: 1.0,
        };
        container::Style {
            background: Some(Background::Color(lifted)),
            border: Border {
                color: Color {
                    a: 0.10,
                    ..p.text_primary
                },
                width: 1.0,
                radius: border::Radius::from(14.0),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 10.0,
            },
            ..Default::default()
        }
    }
}

pub fn popout_row_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if hovered {
                Some(Background::Color(Color {
                    a: 0.10,
                    ..p.text_primary
                }))
            } else {
                None
            },
            text_color: if hovered {
                p.text_primary
            } else {
                p.text_secondary
            },
            border: Border {
                radius: border::Radius::from(6.0),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn avatar_cutout_ring_style(ring_color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(ring_color)),
        border: Border {
            radius: border::Radius::from(999.0),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Vibrant Discord Blurple pill toggle switch (`#5865F2` on, `#4E5058` off, crisp white knob).
pub fn discord_toggler(p: Palette) -> impl Fn(&Theme, toggler::Status) -> toggler::Style {
    move |_, status| {
        let (is_toggled, hovered) = match status {
            toggler::Status::Active { is_toggled } => (is_toggled, false),
            toggler::Status::Hovered { is_toggled } => (is_toggled, true),
            toggler::Status::Disabled { is_toggled } => (is_toggled, false),
        };
        let bg = if is_toggled {
            if hovered {
                Color {
                    r: (p.accent.r * 1.08).min(1.0),
                    g: (p.accent.g * 1.08).min(1.0),
                    b: (p.accent.b * 1.08).min(1.0),
                    a: 1.0,
                }
            } else {
                p.accent
            }
        } else if hovered {
            Color::from_rgb8(0x5B, 0x5E, 0x67)
        } else {
            Color::from_rgb8(0x4E, 0x50, 0x58)
        };
        toggler::Style {
            background: Background::Color(bg),
            background_border_width: 0.0,
            background_border_color: Color::TRANSPARENT,
            foreground: Background::Color(Color::WHITE),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            text_color: Some(p.text_primary),
            border_radius: None,
            padding_ratio: 0.14,
        }
    }
}

pub fn settings_edit_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if hovered {
            Color::from_rgb8(0x38, 0x3A, 0x42)
        } else {
            Color {
                r: (p.bg_hover.r * 1.12).min(1.0),
                g: (p.bg_hover.g * 1.12).min(1.0),
                b: (p.bg_hover.b * 1.12).min(1.0),
                a: 1.0,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text_primary,
            border: Border {
                color: Color {
                    a: 0.08,
                    ..p.text_primary
                },
                width: 1.0,
                radius: border::Radius::from(6.0),
            },
            ..Default::default()
        }
    }
}

pub fn settings_info_callout_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(alpha_color(p.accent, 0.12))),
        border: Border {
            color: alpha_color(p.accent, 0.48),
            width: 1.0,
            radius: border::Radius::from(8.0),
        },
        ..Default::default()
    }
}

pub fn settings_section_card_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_input)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: border::Radius::from(10.0),
        },
        ..Default::default()
    }
}

pub fn link_text_button(_p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: None,
            text_color: if hovered {
                Color::WHITE
            } else {
                Color::from_rgb8(0x8E, 0xA1, 0xE1)
            },
            border: Border {
                radius: border::Radius::from(4.0),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn widget_tag_chip_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_hover)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: border::Radius::from(6.0),
        },
        ..Default::default()
    }
}

pub fn top_rounded_style(bg: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            radius: border::Radius {
                top_left: radius,
                top_right: radius,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn settings_modal_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_chat)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: border::Radius::from(12.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.65),
            offset: Vector::new(0.0, 16.0),
            blur_radius: 40.0,
        },
        ..Default::default()
    }
}

pub fn settings_sidebar_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_sidebar)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: border::Radius {
                top_left: 12.0,
                top_right: 0.0,
                bottom_right: 0.0,
                bottom_left: 12.0,
            },
        },
        ..Default::default()
    }
}

/// Slim rounded Discord scrollbar that adapts automatically to dark and light themes.
pub fn discord_scrollable(
    p: Palette,
) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let mut style = scrollable::default(theme, status);
        let scroller_color = match status {
            scrollable::Status::Active { .. } => alpha_color(p.text_muted, 0.22),
            scrollable::Status::Hovered {
                is_vertical_scrollbar_hovered,
                is_horizontal_scrollbar_hovered,
                ..
            } => {
                if is_vertical_scrollbar_hovered || is_horizontal_scrollbar_hovered {
                    alpha_color(p.text_muted, 0.48)
                } else {
                    alpha_color(p.text_muted, 0.30)
                }
            }
            scrollable::Status::Dragged { .. } => alpha_color(p.text_muted, 0.62),
        };
        let rail = scrollable::Rail {
            background: None,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: border::Radius::from(999.0),
            },
            scroller: scrollable::Scroller {
                background: Background::Color(scroller_color),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::Radius::from(999.0),
                },
            },
        };
        style.container = container::Style::default();
        style.vertical_rail = rail;
        style.horizontal_rail = rail;
        style.gap = None;
        style
    }
}

pub fn search_box_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_rail)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: border::Radius::from(6.0),
        },
        ..Default::default()
    }
}

pub fn menu_item_button(
    p: Palette,
    danger: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if hovered {
            Some(Background::Color(if danger { p.danger } else { p.accent }))
        } else {
            None
        };
        let text_color = if hovered {
            Color::WHITE
        } else if danger {
            p.danger
        } else {
            p.text_secondary
        };
        button::Style {
            background: bg,
            text_color,
            border: Border {
                radius: border::Radius::from(4.0),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn friends_tab_button(
    p: Palette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            Some(Background::Color(p.bg_surface))
        } else if hovered {
            Some(Background::Color(p.bg_hover))
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if active || hovered {
                p.text_primary
            } else {
                p.text_muted
            },
            border: Border {
                color: if active { p.border } else { Color::TRANSPARENT },
                width: if active { 1.0 } else { 0.0 },
                radius: border::Radius::from(6.0),
            },
            ..Default::default()
        }
    }
}

pub fn add_friend_button(
    p: Palette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        if active {
            button::Style {
                background: if hovered {
                    Some(Background::Color(p.bg_hover))
                } else {
                    None
                },
                text_color: p.success,
                border: Border {
                    radius: border::Radius::from(4.0),
                    ..Default::default()
                },
                ..Default::default()
            }
        } else {
            button::Style {
                background: Some(Background::Color(if hovered {
                    Color {
                        a: 0.88,
                        ..p.success
                    }
                } else {
                    p.success
                })),
                text_color: Color::WHITE,
                border: Border {
                    radius: border::Radius::from(4.0),
                    ..Default::default()
                },
                ..Default::default()
            }
        }
    }
}

pub fn icon_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if hovered {
                Some(Background::Color(p.bg_hover))
            } else {
                None
            },
            text_color: if hovered {
                p.text_primary
            } else {
                p.text_secondary
            },
            border: Border {
                radius: border::Radius::from(4.0),
                ..Default::default()
            },
            ..Default::default()
        }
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

/// Discord Server Rail icon: 48×48 circle (`24px` radius) morphing into `16px` squircle on hover/active!
pub fn rail_button(
    p: Palette,
    active: bool,
    hover_accent: Option<Color>,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let target_accent = hover_accent.unwrap_or(p.accent);
        let bg = if active || hovered {
            target_accent
        } else {
            p.bg_chat
        };
        let radius = if active || hovered { 15.0 } else { 24.0 };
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

/// Discord sidebar channel row button (`#404249` active, `#35373C` hover, `6px` rounded).
pub fn channel_row_button(
    p: Palette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            Some(Background::Color(Color {
                r: (p.bg_hover.r * 1.15).min(1.0),
                g: (p.bg_hover.g * 1.15).min(1.0),
                b: (p.bg_hover.b * 1.15).min(1.0),
                a: 1.0,
            }))
        } else if hovered {
            Some(Background::Color(p.bg_hover))
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if active || hovered {
                p.text_primary
            } else {
                p.text_muted
            },
            border: Border {
                radius: border::Radius::from(5.0),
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
                    Color {
                        a: 0.88,
                        ..p.success
                    }
                } else {
                    p.success
                },
                Color::WHITE,
                Color::TRANSPARENT,
            ),
            ButtonTone::Danger => (
                if hovered {
                    Color {
                        a: 0.86,
                        ..p.danger
                    }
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
                radius: border::Radius::from(p.radius.min(8.0)),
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
                radius: border::Radius::from(p.radius.min(6.0)),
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
                radius: border::Radius::from(p.radius.min(6.0)),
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
                    Some(Background::Color(p.bg_hover))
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
                radius: border::Radius::from(5.0),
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
                a: 0.20,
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
            text_color: if is_alert {
                p.danger
            } else {
                p.text_secondary
            },
            border: Border {
                radius: border::Radius::from(5.0),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn surface_button(
    p: Palette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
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
                radius: border::Radius::from(p.radius.min(6.0)),
            },
            ..Default::default()
        }
    }
}

pub fn reaction_pill(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            Color {
                a: 0.22,
                ..p.accent
            }
        } else {
            match status {
                button::Status::Hovered => p.bg_hover,
                _ => p.bg_surface,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active {
                p.text_primary
            } else {
                p.text_secondary
            },
            border: Border {
                color: if active { p.accent } else { p.border },
                width: 1.0,
                radius: border::Radius::from(6.0),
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
            background: Background::Color(p.bg_rail),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: border::Radius::from(p.radius.min(6.0)),
            },
            icon: p.text_muted,
            placeholder: p.text_muted,
            value: p.text_primary,
            selection: p.accent,
        }
    }
}
