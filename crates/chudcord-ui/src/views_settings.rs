use chudcord_core::{model::PresenceStatus, theme::MessageDensity};
use chudcord_media::SoundCue;
use iced::{
    widget::{
        button, column, container, image, pick_list, row, scrollable, slider, text, text_input,
        toggler, Column, Row,
    },
    Alignment, Color, ContentFit, Element, Length, Padding,
};

use crate::{
    app::{
        ChudCordApp, KeybindField, Message, SettingsTab, SoundField, ThemeColorField,
    },
    icons::Icon,
    palette::{
        danger_button, elevated_card_style, ghost_button, hex_color, panel_style, pill_badge_style,
        primary_button, surface_button, themed_input, toned_button, ButtonTone, Palette,
    },
    views::{horizontal_space, presence_color},
};

impl ChudCordApp {
    pub fn view_settings(&self, active_tab: SettingsTab, p: Palette) -> Element<'_, Message> {
        let nav_items = [
            (SettingsTab::Profile, Icon::User, "My Profile"),
            (SettingsTab::Appearance, Icon::Palette, "Appearance & Themes"),
            (SettingsTab::VoiceVideo, Icon::Mic, "Voice & Screen Share"),
            (SettingsTab::Keybinds, Icon::Keyboard, "Keybinds & General"),
            (SettingsTab::NetworkPrivacy, Icon::Shield, "P2P Network & Privacy"),
            (
                SettingsTab::StorageIdentity,
                Icon::Database,
                "Storage & Identity",
            ),
        ];

        let mut nav = Column::new().spacing(4).padding([18, 12]);
        nav = nav.push(
            container(text("CHUDCORD SETTINGS").size(10).color(p.text_muted)).padding([4, 8]),
        );

        for (tab, icon, label) in nav_items {
            let active = active_tab == tab;
            nav = nav.push(
                button(
                    row![
                        icon.view(15.0, if active { p.text_primary } else { p.text_muted }),
                        text(label).size(13),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([9, 12])
                .on_press(Message::OpenSettings(tab))
                .style(ghost_button(p, active)),
            );
        }

        nav = nav.push(
            container(
                button(
                    row![
                        Icon::Close.view(14.0, Color::WHITE),
                        text("Back to Chat (Esc)").size(13),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .on_press(Message::CloseSettings)
                .style(primary_button(p)),
            )
            .padding(Padding {
                top: 20.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            }),
        );

        let left_nav = container(nav)
            .width(250)
            .height(Length::Fill)
            .style(panel_style(p.bg_sidebar, None, 0.0));

        let right_content: Element<'_, Message> = match active_tab {
            SettingsTab::Profile => self.view_settings_profile(p),
            SettingsTab::Appearance => self.view_settings_appearance(p),
            SettingsTab::VoiceVideo => self.view_settings_voice_video(p),
            SettingsTab::Keybinds => self.view_settings_keybinds(p),
            SettingsTab::NetworkPrivacy => self.view_settings_network(p),
            SettingsTab::StorageIdentity => self.view_settings_storage_identity(p),
        };

        row![
            left_nav,
            container(scrollable(
                container(right_content).padding(28).width(Length::Fill),
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(panel_style(p.bg_chat, None, 0.0)),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_settings_profile(&self, p: Palette) -> Element<'_, Message> {
        let pr = &self.profile_draft;
        let banner_bg = hex_color(&pr.banner_color, p.accent);
        let accent1 = hex_color(&pr.accent_primary, p.accent);

        let banner_elem: Element<'_, Message> = if let Some(ref b_hash) = pr.banner_blob {
            if let Some(handle) = self.image_cache.get(b_hash) {
                image(handle.clone())
                    .width(Length::Fill)
                    .height(Length::Fixed(110.0))
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(text("Banner Loaded").size(12).color(Color::WHITE))
                    .padding([24, 18])
                    .width(Length::Fill)
                    .style(panel_style(banner_bg, None, 0.0))
                    .into()
            }
        } else {
            container(text("Profile Banner Preview").size(12).color(Color::WHITE))
                .padding([28, 18])
                .width(Length::Fill)
                .style(panel_style(banner_bg, None, 0.0))
                .into()
        };

        let preview_card = container(
            column![
                banner_elem,
                row![
                    self.view_avatar(
                        self.identity.user_id(),
                        pr.avatar_blob.as_ref(),
                        62.0,
                        false,
                        p,
                    ),
                    column![
                        row![
                            text(&pr.display_name).size(18).color(p.text_primary),
                            if !pr.pronouns.is_empty() {
                                text(format!("({})", pr.pronouns))
                                    .size(12)
                                    .color(p.text_muted)
                            } else {
                                text("").size(12)
                            },
                            horizontal_space(),
                            row![
                                container(text(""))
                                    .width(Length::Fixed(8.0))
                                    .height(Length::Fixed(8.0))
                                    .style(pill_badge_style(presence_color(pr.presence, p))),
                                text(pr.presence.label()).size(12).color(p.text_secondary),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        text(format!("@{}", pr.handle)).size(12).color(accent1),
                        if !pr.custom_status_text.is_empty() {
                            text(format!(
                                "{} {}",
                                pr.custom_status_emoji, pr.custom_status_text
                            ))
                            .size(12)
                            .color(p.text_secondary)
                        } else {
                            text("No custom status").size(12).color(p.text_muted)
                        },
                        text(if pr.bio.is_empty() {
                            "Write a bio below to customize your P2P profile card."
                        } else {
                            &pr.bio
                        })
                        .size(13)
                        .color(p.text_secondary),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                ]
                .spacing(14)
                .padding(16)
                .align_y(Alignment::Center),
            ],
        )
        .width(Length::Fill)
        .clip(true)
        .style(elevated_card_style(p.bg_surface, accent1, p.radius + 2.0));

        column![
            text("Profile Customization (Free Nitro-Grade)")
                .size(22)
                .color(p.text_primary),
            preview_card,
            row![
                column![
                    text("Display Name").size(12).color(p.text_secondary),
                    text_input("Display Name", &pr.display_name)
                        .on_input(Message::ProfileDisplayNameChanged)
                        .padding(9)
                        .style(themed_input(p)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    text("Handle").size(12).color(p.text_secondary),
                    text_input("handle", &pr.handle)
                        .on_input(Message::ProfileHandleChanged)
                        .padding(9)
                        .style(themed_input(p)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    text("Pronouns").size(12).color(p.text_secondary),
                    text_input("e.g. he/him", &pr.pronouns)
                        .on_input(Message::ProfilePronounsChanged)
                        .padding(9)
                        .style(themed_input(p)),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .spacing(10),
            row![
                column![
                    text("Presence").size(12).color(p.text_secondary),
                    pick_list(
                        PresenceStatus::all_selectable(),
                        Some(pr.presence),
                        Message::ProfilePresenceSelected
                    )
                    .width(Length::Fill),
                ]
                .spacing(4)
                .width(180),
                column![
                    text("Emoji").size(12).color(p.text_secondary),
                    text_input("🎮", &pr.custom_status_emoji)
                        .on_input(Message::ProfileStatusEmojiChanged)
                        .padding(9)
                        .style(themed_input(p)),
                ]
                .spacing(4)
                .width(80),
                column![
                    text("Custom Status").size(12).color(p.text_secondary),
                    text_input("Chilling in ChudCord...", &pr.custom_status_text)
                        .on_input(Message::ProfileStatusTextChanged)
                        .padding(9)
                        .style(themed_input(p)),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .spacing(10),
            column![
                text("Bio / About Me").size(12).color(p.text_secondary),
                text_input("Tell friends about yourself...", &pr.bio)
                    .on_input(Message::ProfileBioChanged)
                    .padding(9)
                    .style(themed_input(p)),
            ]
            .spacing(4),
            row![
                swatch_hex_input(
                    "Banner Color",
                    &pr.banner_color,
                    Message::ProfileBannerColorChanged,
                    p,
                ),
                swatch_hex_input(
                    "Card Accent Primary",
                    &pr.accent_primary,
                    Message::ProfileAccentPrimaryChanged,
                    p,
                ),
                swatch_hex_input(
                    "Card Accent Secondary",
                    &pr.accent_secondary,
                    Message::ProfileAccentSecondaryChanged,
                    p,
                ),
            ]
            .spacing(10),
            row![
                button(text("Upload Avatar (PNG/GIF/WebP)").size(12))
                    .on_press(Message::PickAvatarFile)
                    .style(surface_button(p, false))
                    .padding([8, 14]),
                button(text("Upload Banner Image").size(12))
                    .on_press(Message::PickBannerFile)
                    .style(surface_button(p, false))
                    .padding([8, 14]),
            ]
            .spacing(10),
            column![
                text("Per-Space Nickname Override (Active Space)")
                    .size(12)
                    .color(p.text_secondary),
                text_input(
                    "Leave empty to use global Display Name",
                    &self.space_nickname_draft
                )
                .on_input(Message::SpaceNicknameChanged)
                .padding(9)
                .style(themed_input(p)),
            ]
            .spacing(4),
            button(text("Save & Sync Profile P2P").size(14))
                .on_press(Message::SaveProfile)
                .style(primary_button(p))
                .padding([10, 22]),
        ]
        .spacing(14)
        .max_width(780)
        .into()
    }

    fn view_settings_appearance(&self, p: Palette) -> Element<'_, Message> {
        let mut preset_row = Row::new().spacing(8);
        for t in &self.themes {
            let active = self.active_theme.name == t.name;
            let sw = hex_color(&t.colors.accent, p.accent);
            preset_row = preset_row.push(
                button(
                    row![
                        container(text(""))
                            .width(Length::Fixed(10.0))
                            .height(Length::Fixed(10.0))
                            .style(pill_badge_style(sw)),
                        text(&t.name).size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::SelectThemePreset(t.name.clone()))
                .style(surface_button(p, active))
                .padding([8, 12]),
            );
        }

        let t = &self.active_theme;

        column![
            text("Appearance, Live Theme Editor & Custom Sounds")
                .size(22)
                .color(p.text_primary),
            text("Built-in themes, live hex color swatches, layout sizing, TOML import/export, and custom .wav/.ogg audio cues.")
                .size(13)
                .color(p.text_secondary),
            text("Theme Presets").size(13).color(p.text_primary),
            preset_row,
            row![
                button(text("Cozy Messages").size(12))
                    .on_press(Message::SetDensity(MessageDensity::Cozy))
                    .style(surface_button(p, t.layout.density == MessageDensity::Cozy))
                    .padding([7, 14]),
                button(text("Compact Messages").size(12))
                    .on_press(Message::SetDensity(MessageDensity::Compact))
                    .style(surface_button(
                        p,
                        t.layout.density == MessageDensity::Compact
                    ))
                    .padding([7, 14]),
            ]
            .spacing(8),
            container(
                column![
                    text("Live Color Palette (Hex with Swatches)")
                        .size(14)
                        .color(p.text_primary),
                    row![
                        theme_color_field("Rail Bg", &t.colors.bg_rail, ThemeColorField::BgRail, p),
                        theme_color_field(
                            "Sidebar Bg",
                            &t.colors.bg_sidebar,
                            ThemeColorField::BgSidebar,
                            p
                        ),
                        theme_color_field("Chat Bg", &t.colors.bg_chat, ThemeColorField::BgChat, p),
                        theme_color_field(
                            "Surface Bg",
                            &t.colors.bg_surface,
                            ThemeColorField::BgSurface,
                            p
                        ),
                    ]
                    .spacing(10),
                    row![
                        theme_color_field("Accent", &t.colors.accent, ThemeColorField::Accent, p),
                        theme_color_field(
                            "Text Primary",
                            &t.colors.text_primary,
                            ThemeColorField::TextPrimary,
                            p
                        ),
                        theme_color_field(
                            "Text Secondary",
                            &t.colors.text_secondary,
                            ThemeColorField::TextSecondary,
                            p
                        ),
                        theme_color_field("Border", &t.colors.border, ThemeColorField::Border, p),
                    ]
                    .spacing(10),
                    row![
                        column![
                            text(format!("Corner Radius: {:.0}px", t.layout.border_radius))
                                .size(12)
                                .color(p.text_secondary),
                            slider(
                                2.0..=18.0,
                                t.layout.border_radius,
                                Message::ThemeRadiusChanged
                            ),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        column![
                            text(format!("Font Size: {:.1}px", t.typography.base_size))
                                .size(12)
                                .color(p.text_secondary),
                            slider(
                                12.0..=18.0,
                                t.typography.base_size,
                                Message::ThemeBaseSizeChanged
                            )
                            .step(0.5_f32),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        column![
                            text(format!("Sidebar Width: {:.0}px", t.layout.sidebar_width))
                                .size(12)
                                .color(p.text_secondary),
                            slider(
                                220.0..=300.0,
                                t.layout.sidebar_width,
                                Message::ThemeSidebarWidthChanged
                            )
                            .step(4.0_f32),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                    ]
                    .spacing(14),
                    row![
                        text_input("Custom Theme Name", &self.custom_theme_name)
                            .on_input(Message::ThemeCustomNameChanged)
                            .padding(8)
                            .width(220)
                            .style(themed_input(p)),
                        button(text("Save .toml Theme").size(12))
                            .on_press(Message::SaveCustomTheme)
                            .style(primary_button(p))
                            .padding([8, 14]),
                        button(text("Import .toml").size(12))
                            .on_press(Message::ImportThemeFile)
                            .style(surface_button(p, false))
                            .padding([8, 14]),
                        button(text("Copy TOML").size(12))
                            .on_press(Message::ExportActiveTheme)
                            .style(surface_button(p, false))
                            .padding([8, 14]),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(12),
            )
            .padding(16)
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
            container(
                column![
                    text("Custom Audio Cues (.wav / .ogg / .mp3)")
                        .size(14)
                        .color(p.text_primary),
                    text("Defaults to built-in soft harmonic chimes if unset.")
                        .size(12)
                        .color(p.text_muted),
                    sound_row(
                        "Voice Join",
                        t.sounds.voice_join_sound.as_deref(),
                        SoundField::VoiceJoin,
                        SoundCue::VoiceJoin,
                        p
                    ),
                    sound_row(
                        "Voice Leave",
                        t.sounds.voice_leave_sound.as_deref(),
                        SoundField::VoiceLeave,
                        SoundCue::VoiceLeave,
                        p
                    ),
                    sound_row(
                        "Mute / Unmute",
                        t.sounds.mute_sound.as_deref(),
                        SoundField::Mute,
                        SoundCue::Mute,
                        p
                    ),
                    sound_row(
                        "Deafen",
                        t.sounds.deafen_sound.as_deref(),
                        SoundField::Deafen,
                        SoundCue::Deafen,
                        p
                    ),
                    sound_row(
                        "New Message",
                        t.sounds.message_sound.as_deref(),
                        SoundField::Message,
                        SoundCue::Message,
                        p
                    ),
                    sound_row(
                        "Mention Ping",
                        t.sounds.mention_sound.as_deref(),
                        SoundField::Mention,
                        SoundCue::Mention,
                        p
                    ),
                ]
                .spacing(8),
            )
            .padding(16)
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
        ]
        .spacing(14)
        .max_width(820)
        .into()
    }

    fn view_settings_voice_video(&self, p: Palette) -> Element<'_, Message> {
        let a = &self.config.audio;
        let v = &self.config.video;

        let selected_in = self
            .input_devices
            .iter()
            .find(|d| a.input_device.as_deref() == Some(d.name.as_str()))
            .or_else(|| self.input_devices.first())
            .cloned();
        let selected_out = self
            .output_devices
            .iter()
            .find(|d| a.output_device.as_deref() == Some(d.name.as_str()))
            .or_else(|| self.output_devices.first())
            .cloned();

        // Real live dB meter bar (-75 dB .. 0 dB mapped to 0..100%).
        let meter_pct = ((self.mic_db + 75.0) / 75.0).clamp(0.0, 1.0);
        let fill_w = (meter_pct * 460.0).max(4.0);
        let meter_color = if self.mic_db >= a.vad_threshold_db {
            p.status_online
        } else {
            p.text_muted
        };

        column![
            text("Voice Chat & Screen Sharing")
                .size(22)
                .color(p.text_primary),
            container(
                column![
                    row![
                        text("Audio Devices (WASAPI / CPAL)")
                            .size(15)
                            .color(p.text_primary),
                        horizontal_space(),
                        button(
                            row![Icon::Sync.view(13.0, p.text_primary), text("Refresh").size(12)]
                                .spacing(6)
                                .align_y(Alignment::Center),
                        )
                        .on_press(Message::RefreshAudioDevices)
                        .style(surface_button(p, false))
                        .padding([5, 10]),
                    ]
                    .align_y(Alignment::Center),
                    row![
                        column![
                            text("Input Microphone").size(12).color(p.text_secondary),
                            pick_list(
                                self.input_devices.as_slice(),
                                selected_in,
                                Message::SelectInputDevice
                            )
                            .width(Length::Fill),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        column![
                            text("Output Headphones / Speakers")
                                .size(12)
                                .color(p.text_secondary),
                            pick_list(
                                self.output_devices.as_slice(),
                                selected_out,
                                Message::SelectOutputDevice
                            )
                            .width(Length::Fill),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                    ]
                    .spacing(12),
                    row![
                        button(
                            row![
                                Icon::Mic.view(14.0, Color::WHITE),
                                text(if self.mic_test_active {
                                    "Stop Mic Test"
                                } else {
                                    "Start Live Mic Test"
                                })
                                .size(12),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::ToggleMicTest)
                        .style(toned_button(
                            p,
                            if self.mic_test_active {
                                ButtonTone::Danger
                            } else {
                                ButtonTone::Success
                            },
                        ))
                        .padding([7, 14]),
                        text(format!("Live Input Level: {:.1} dBFS", self.mic_db))
                            .size(12)
                            .color(meter_color),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                    container(
                        container(text(""))
                            .width(Length::Fixed(fill_w))
                            .height(Length::Fixed(10.0))
                            .style(pill_badge_style(meter_color)),
                    )
                    .width(Length::Fixed(460.0))
                    .height(Length::Fixed(10.0))
                    .style(panel_style(p.bg_chat, Some(p.border), 999.0)),
                    toggler(a.rnnoise_enabled)
                        .label("RNNoise Neural Noise Suppression (Pure Rust nnnoiseless)")
                        .on_toggle(Message::ToggleRnnoise),
                    toggler(a.push_to_talk)
                        .label("Push-to-Talk Mode (uses Global PTT Keybind; off = Voice Activity)")
                        .on_toggle(Message::TogglePushToTalk),
                    text(format!("VAD Threshold: {:.0} dBFS", a.vad_threshold_db))
                        .size(12)
                        .color(p.text_secondary),
                    slider(-70.0..=-15.0, a.vad_threshold_db, Message::VadThresholdChanged)
                        .step(1.0_f32),
                    row![
                        column![
                            text(format!("Input Gain: {:.0}%", a.input_volume * 100.0))
                                .size(12)
                                .color(p.text_secondary),
                            slider(0.0..=2.0, a.input_volume, Message::InputVolumeChanged)
                                .step(0.05_f32),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        column![
                            text(format!("Output Volume: {:.0}%", a.output_volume * 100.0))
                                .size(12)
                                .color(p.text_secondary),
                            slider(0.0..=2.0, a.output_volume, Message::OutputVolumeChanged)
                                .step(0.05_f32),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                    ]
                    .spacing(14),
                ]
                .spacing(12),
            )
            .padding(18)
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
            container(
                column![
                    text("Screen Sharing Defaults (H.264 + 2-Hop Peer Relay Tree)")
                        .size(15)
                        .color(p.text_primary),
                    row![
                        button(text("720p").size(12))
                            .on_press(Message::SelectVideoHeight(720))
                            .style(surface_button(p, v.preferred_height == 720))
                            .padding([6, 14]),
                        button(text("1080p").size(12))
                            .on_press(Message::SelectVideoHeight(1080))
                            .style(surface_button(p, v.preferred_height == 1080))
                            .padding([6, 14]),
                        button(text("30 FPS").size(12))
                            .on_press(Message::SelectVideoFps(30))
                            .style(surface_button(p, v.preferred_fps == 30))
                            .padding([6, 14]),
                        button(text("60 FPS").size(12))
                            .on_press(Message::SelectVideoFps(60))
                            .style(surface_button(p, v.preferred_fps == 60))
                            .padding([6, 14]),
                    ]
                    .spacing(8),
                    toggler(v.hardware_encoding)
                        .label("Prefer Low-Latency Fast H.264 Encoding Profile")
                        .on_toggle(Message::ToggleHardwareEncoding),
                    toggler(v.capture_system_audio)
                        .label("Capture System Audio (Windows WASAPI Loopback -> Stereo Opus)")
                        .on_toggle(Message::ToggleCaptureSystemAudio),
                ]
                .spacing(10),
            )
            .padding(18)
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
        ]
        .spacing(14)
        .max_width(780)
        .into()
    }

    fn view_settings_keybinds(&self, p: Palette) -> Element<'_, Message> {
        let kb = &self.config.keybinds;
        column![
            text("Global Hotkeys & Desktop Behavior")
                .size(22)
                .color(p.text_primary),
            text("Global hotkeys (including Mouse4 / Mouse5 Push-to-Talk) work even while in fullscreen games.")
                .size(13)
                .color(p.text_secondary),
            container(
                column![
                    keybind_row("Global Toggle Mute", &kb.toggle_mute, KeybindField::ToggleMute, p),
                    keybind_row(
                        "Global Toggle Deafen",
                        &kb.toggle_deafen,
                        KeybindField::ToggleDeafen,
                        p
                    ),
                    keybind_row(
                        "Global Push-to-Talk (e.g. Mouse4, V, CapsLock)",
                        &kb.push_to_talk,
                        KeybindField::PushToTalk,
                        p
                    ),
                    keybind_row(
                        "Quick Switcher",
                        &kb.quick_switcher,
                        KeybindField::QuickSwitcher,
                        p
                    ),
                    keybind_row(
                        "Search Messages",
                        &kb.search_messages,
                        KeybindField::SearchMessages,
                        p
                    ),
                ]
                .spacing(10),
            )
            .padding(18)
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
            container(
                column![
                    row![
                        Icon::Bell.view(15.0, p.accent),
                        text("Notifications & Startup").size(14).color(p.text_primary),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    toggler(self.config.general.minimize_to_tray)
                        .label("Keep ChudCord Active in Windows System Tray")
                        .on_toggle(Message::ToggleMinimizeToTray),
                    toggler(self.config.general.start_on_boot)
                        .label("Launch ChudCord Automatically on Windows Startup")
                        .on_toggle(Message::ToggleStartOnBoot),
                    toggler(self.config.general.desktop_notifications)
                        .label("Native Windows 10/11 Toast Notifications for Incoming Messages")
                        .on_toggle(Message::ToggleDesktopNotifications),
                    toggler(self.config.general.custom_sounds_enabled)
                        .label("Enable Audio Cues (Voice Join/Leave, Mute, Messages)")
                        .on_toggle(Message::ToggleCustomSounds),
                ]
                .spacing(12),
            )
            .padding(18)
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
        ]
        .spacing(14)
        .max_width(760)
        .into()
    }

    fn view_settings_network(&self, p: Palette) -> Element<'_, Message> {
        let endpoint_str = self
            .net
            .as_ref()
            .map(|n| n.endpoint_id_string())
            .unwrap_or_else(|| "Initializing...".into());
        let relay_str = self
            .relay_url
            .as_deref()
            .unwrap_or("Auto (Iroh Public NAT Relays)");

        column![
            text("P2P Network & IP Privacy")
                .size(22)
                .color(p.text_primary),
            container(
                column![
                    row![
                        container(text(""))
                            .width(Length::Fixed(9.0))
                            .height(Length::Fixed(9.0))
                            .style(pill_badge_style(if self.is_online {
                                p.status_online
                            } else {
                                p.status_idle
                            })),
                        text(&self.net_status).size(14).color(p.text_primary),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(format!("Iroh Endpoint ID: {endpoint_str}"))
                        .size(12)
                        .color(p.text_secondary),
                    text(format!("Home NAT Relay: {relay_str}"))
                        .size(12)
                        .color(p.text_secondary),
                    button(
                        row![
                            Icon::Sync.view(13.0, p.text_primary),
                            text("Force Anti-Entropy Sync All Spaces").size(12),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::TriggerManualSync)
                    .style(surface_button(p, false))
                    .padding([8, 14]),
                ]
                .spacing(10),
            )
            .padding(18)
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
            container(
                column![
                    toggler(self.config.network.relay_only_ip_privacy)
                        .label("IP Privacy Mode (Relay-Only): never share direct IP addresses with peers")
                        .on_toggle(Message::ToggleRelayOnlyPrivacy),
                    row![
                        column![
                            text("Upload Cap (kbps, 0 = unlimited)")
                                .size(12)
                                .color(p.text_secondary),
                            text_input("0", &self.config.network.upload_cap_kbps.to_string())
                                .on_input(Message::UploadCapChanged)
                                .padding(9)
                                .style(themed_input(p)),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        column![
                            text("Download Cap (kbps, 0 = unlimited)")
                                .size(12)
                                .color(p.text_secondary),
                            text_input("0", &self.config.network.download_cap_kbps.to_string())
                                .on_input(Message::DownloadCapChanged)
                                .padding(9)
                                .style(themed_input(p)),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                    ]
                    .spacing(12),
                ]
                .spacing(12),
            )
            .padding(18)
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
        ]
        .spacing(14)
        .max_width(760)
        .into()
    }

    fn view_settings_storage_identity(&self, p: Palette) -> Element<'_, Message> {
        let cache_mb = self.blob_cache_bytes as f64 / 1_048_576.0;
        let phrase_text = if self.reveal_recovery_phrase {
            self.identity.recovery_phrase()
        } else {
            "••••-••••-••••-••••-••••-••••-•••• (Click Reveal)".into()
        };

        column![
            text("Storage, Cache & Cryptographic Identity")
                .size(22)
                .color(p.text_primary),
            container(
                column![
                    text(format!("Data Directory: {}", self.paths.root_dir().display()))
                        .size(12)
                        .color(p.text_secondary),
                    text(format!("Local Media & Attachment Cache: {cache_mb:.2} MiB"))
                        .size(13)
                        .color(p.text_primary),
                    row![
                        column![
                            text("Max Cache Limit (MiB)")
                                .size(12)
                                .color(p.text_secondary),
                            text_input(
                                "512",
                                &self.config.storage.max_blob_cache_mb.to_string()
                            )
                            .on_input(Message::MaxCacheMbChanged)
                            .padding(9)
                            .style(themed_input(p)),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        column![
                            text("Auto-Download Media Limit (MiB)")
                                .size(12)
                                .color(p.text_secondary),
                            text_input(
                                "10",
                                &self.config.storage.auto_download_max_mb.to_string()
                            )
                            .on_input(Message::AutoDownloadMbChanged)
                            .padding(9)
                            .style(themed_input(p)),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                    ]
                    .spacing(12),
                    button(text("Clear Local Blob Cache").size(12))
                        .on_press(Message::ClearBlobCache)
                        .style(danger_button(p))
                        .padding([8, 14]),
                ]
                .spacing(10),
            )
            .padding(18)
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
            container(
                column![
                    row![
                        Icon::Key.view(15.0, p.accent),
                        text("Export Root Identity & Device Subkey")
                            .size(15)
                            .color(p.text_primary),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(format!("Root UserId: {}", self.identity.user_id()))
                        .size(11)
                        .color(p.text_muted),
                    text(format!("Device Subkey: {}", self.identity.device_id().to_hex()))
                        .size(11)
                        .color(p.text_muted),
                    container(text(phrase_text).size(12).color(p.accent))
                        .padding([8, 12])
                        .width(Length::Fill)
                        .style(panel_style(p.bg_chat, Some(p.border), p.radius)),
                    row![
                        button(
                            text(if self.reveal_recovery_phrase {
                                "Hide Phrase"
                            } else {
                                "Reveal Recovery Phrase"
                            })
                            .size(12),
                        )
                        .on_press(Message::ToggleRevealRecoveryPhrase)
                        .style(surface_button(p, false))
                        .padding([7, 12]),
                        button(text("Copy Recovery Phrase").size(12))
                            .on_press(Message::CopyRecoveryPhrase)
                            .style(surface_button(p, false))
                            .padding([7, 12]),
                    ]
                    .spacing(8),
                    row![
                        text_input("Backup passphrase (min 4 chars)...", &self.backup_passphrase)
                            .on_input(Message::BackupPassphraseChanged)
                            .secure(true)
                            .padding(9)
                            .width(260)
                            .style(themed_input(p)),
                        button(text("Copy Encrypted Backup").size(12))
                            .on_press(Message::ExportEncryptedBackup)
                            .style(primary_button(p))
                            .padding([8, 14]),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(10),
            )
            .padding(18)
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
            container(
                column![
                    text("Restore Existing Identity on This PC")
                        .size(15)
                        .color(p.text_primary),
                    text("Restoring replaces local identity.json with your recovered Root Key and mints a fresh Device Subkey.")
                        .size(12)
                        .color(p.text_muted),
                    row![
                        text_input("Paste recovery phrase (XXXX-XXXX-...)", &self.restore_phrase_input)
                            .on_input(Message::RestorePhraseChanged)
                            .padding(9)
                            .width(Length::Fill)
                            .style(themed_input(p)),
                        button(text("Restore Phrase").size(12))
                            .on_press(Message::RestoreFromPhraseSubmit)
                            .style(danger_button(p))
                            .padding([8, 14]),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text_input("Paste chudcord-backup-v1:...", &self.restore_backup_input)
                            .on_input(Message::RestoreBackupInputChanged)
                            .padding(9)
                            .width(Length::Fill)
                            .style(themed_input(p)),
                        text_input("Passphrase", &self.restore_backup_pass)
                            .on_input(Message::RestoreBackupPassChanged)
                            .secure(true)
                            .padding(9)
                            .width(150)
                            .style(themed_input(p)),
                        button(text("Import Backup").size(12))
                            .on_press(Message::RestoreFromBackupSubmit)
                            .style(danger_button(p))
                            .padding([8, 14]),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(10),
            )
            .padding(18)
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
        ]
        .spacing(14)
        .max_width(780)
        .into()
    }
}

fn swatch_hex_input<'a>(
    label: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
    p: Palette,
) -> Element<'a, Message> {
    let swatch = hex_color(value, p.accent);
    column![
        text(label).size(12).color(p.text_secondary),
        row![
            container(text(""))
                .width(Length::Fixed(24.0))
                .height(Length::Fixed(24.0))
                .style(panel_style(swatch, Some(p.border), 6.0)),
            text_input("#5865F2", value)
                .on_input(on_input)
                .padding(7)
                .size(12)
                .style(themed_input(p)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

fn theme_color_field<'a>(
    label: &'a str,
    value: &'a str,
    field: ThemeColorField,
    p: Palette,
) -> Element<'a, Message> {
    swatch_hex_input(label, value, move |s| Message::ThemeColorEdited(field, s), p)
}

fn sound_row<'a>(
    label: &'a str,
    current_path: Option<&'a str>,
    field: SoundField,
    cue: SoundCue,
    p: Palette,
) -> Element<'a, Message> {
    let status = current_path
        .and_then(|s| std::path::Path::new(s).file_name()?.to_str())
        .unwrap_or("Built-in Chime");
    row![
        text(label).size(13).color(p.text_primary).width(140),
        text(status)
            .size(12)
            .color(p.text_muted)
            .width(Length::Fill),
        button(Icon::Play.view(12.0, p.text_primary))
            .on_press(Message::TestSoundCue(cue))
            .style(surface_button(p, false))
            .padding([5, 8]),
        button(text("Choose File").size(11))
            .on_press(Message::PickSoundCueFile(field))
            .style(surface_button(p, false))
            .padding([5, 10]),
        button(text("Reset").size(11))
            .on_press(Message::ClearSoundCueFile(field))
            .style(ghost_button(p, false))
            .padding([5, 8]),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn keybind_row<'a>(
    label: &'a str,
    value: &'a str,
    field: KeybindField,
    p: Palette,
) -> Element<'a, Message> {
    row![
        text(label).size(13).color(p.text_primary).width(Length::Fill),
        text_input("Keybind...", value)
            .on_input(move |s| Message::KeybindChanged(field, s))
            .width(210)
            .padding(8)
            .size(12)
            .style(themed_input(p)),
    ]
    .align_y(Alignment::Center)
    .spacing(12)
    .into()
}
