use chudcord_core::{model::PresenceStatus, theme::MessageDensity};
use chudcord_media::SoundCue;
use chrono::{Local, TimeZone};
use iced::{
    widget::{
        button, column, container, pick_list, row, scrollable, slider, text, text_input, toggler,
        Column, Row,
    },
    Alignment, Color, Element, Length, Padding,
};

use crate::{
    app::{
        AccountEditField, ChudCordApp, KeybindField, Message, SettingsTab, SoundField,
        ThemeColorField,
    },
    icons::Icon,
    palette::{
        alpha_color, channel_row_button, danger_button, discord_scrollable, discord_toggler,
        divider_style, ghost_button, hex_color, icon_button, link_text_button, panel_style,
        pill_badge_style, primary_button, search_box_style, settings_edit_button,
        settings_info_callout_style, settings_modal_style, settings_section_card_style,
        settings_sidebar_style, surface_button, themed_input, toned_button, transparent_input,
        ButtonTone, Palette, SEMIBOLD,
    },
    views::{horizontal_space, truncate_label},
};

struct NavSpec {
    tab: SettingsTab,
    icon: Icon,
    label: &'static str,
    keywords: &'static str,
    subs: &'static [&'static str],
}

const NAV_GROUPS: &[(&str, &[NavSpec])] = &[
    (
        "",
        &[
            NavSpec {
                tab: SettingsTab::Account,
                icon: Icon::User,
                label: "Account",
                keywords: "account username handle pronouns id friend code recovery phrase backup restore security identity device p2p node relay",
                subs: &["Account Info", "Identity & Security", "P2P Node Status"],
            },
            NavSpec {
                tab: SettingsTab::DataPrivacy,
                icon: Icon::Shield,
                label: "Data & Privacy",
                keywords: "privacy ip relay upload download bandwidth sync activity",
                subs: &["Network Privacy", "Bandwidth & Sync"],
            },
            NavSpec {
                tab: SettingsTab::Notifications,
                icon: Icon::Bell,
                label: "Notifications",
                keywords: "notifications alerts toast sound audio cue chime mute deafen message mention",
                subs: &["Desktop Alerts", "Sound Cues"],
            },
        ],
    ),
    (
        "Experience",
        &[
            NavSpec {
                tab: SettingsTab::VoiceVideo,
                icon: Icon::Mic,
                label: "Voice & Video",
                keywords: "audio microphone headphones rnnoise opus vad push to talk screen share 720p 1080p fps system audio",
                subs: &["Audio Devices", "Voice Processing", "Screen Share"],
            },
            NavSpec {
                tab: SettingsTab::Appearance,
                icon: Icon::Palette,
                label: "Appearance",
                keywords: "theme dark light colors palette toml density cozy compact font radius sidebar",
                subs: &["Themes", "Theme Editor"],
            },
            NavSpec {
                tab: SettingsTab::Accessibility,
                icon: Icon::Sliders,
                label: "Accessibility",
                keywords: "reduced motion animation accessibility font size density",
                subs: &["Motion & Display"],
            },
            NavSpec {
                tab: SettingsTab::KeybindsSystem,
                icon: Icon::Keyboard,
                label: "Keybinds & System",
                keywords: "keybinds hotkeys shortcut mouse4 push to talk tray boot startup",
                subs: &["Global Hotkeys", "Desktop & Startup"],
            },
        ],
    ),
    (
        "Games & Apps",
        &[
            NavSpec {
                tab: SettingsTab::RegisteredGames,
                icon: Icon::Gamepad,
                label: "Registered Games",
                keywords: "games apps activity playing detected add toggle status",
                subs: &["Current Game", "Added Games"],
            },
            NavSpec {
                tab: SettingsTab::StorageCache,
                icon: Icon::Database,
                label: "Storage & Cache",
                keywords: "storage cache blobs disk limit auto download clear directory",
                subs: &["Local Blob Cache", "Data Directory"],
            },
        ],
    ),
];

impl ChudCordApp {
    pub fn view_settings(&self, active_tab: SettingsTab, p: Palette) -> Element<'_, Message> {
        if active_tab == SettingsTab::ProfileEditor {
            return self.view_profile_editor(p);
        }

        let q = self.settings_search.trim().to_lowercase();

        // Top rounded Edit Profiles card (exact match to Screenshots 1 & 2)
        let my_avatar = self.view_avatar_status(
            self.identity.user_id(),
            self.profile_draft.avatar_blob.as_ref(),
            40.0,
            p.bg_input,
            p,
        );
        let profile_card = container(
            container(
                button(
                    row![
                        my_avatar,
                        column![
                            text(truncate_label(&self.profile_draft.display_name, 16))
                                .size(14)
                                .font(SEMIBOLD)
                                .color(p.text_primary)
                                .wrapping(text::Wrapping::None),
                            row![
                                text("Edit Profiles")
                                    .size(12)
                                    .color(p.text_muted)
                                    .wrapping(text::Wrapping::None),
                                Icon::Edit.view(11.0, p.text_muted),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        ]
                        .spacing(1),
                        horizontal_space(),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([8, 10])
                .on_press(Message::OpenSettings(SettingsTab::ProfileEditor))
                .style(ghost_button(p, false)),
            )
            .width(Length::Fill)
            .style(panel_style(p.bg_input, Some(p.border), 8.0)),
        )
        .padding(Padding {
            top: 12.0,
            right: 12.0,
            bottom: 6.0,
            left: 12.0,
        });

        // Search input
        let mut search_inner = row![
            Icon::Search.view(14.0, p.text_muted),
            text_input("Search", &self.settings_search)
                .on_input(Message::SettingsSearchChanged)
                .size(13)
                .padding([5, 4])
                .width(Length::Fill)
                .style(transparent_input(p)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if !self.settings_search.is_empty() {
            search_inner = search_inner.push(
                button(Icon::Close.view(12.0, p.text_muted))
                    .padding([2, 4])
                    .on_press(Message::ClearSettingsSearch)
                    .style(icon_button(p)),
            );
        }

        let search_bar = container(
            container(search_inner)
                .padding([2, 8])
                .width(Length::Fill)
                .style(search_box_style(p)),
        )
        .padding(Padding {
            top: 4.0,
            right: 12.0,
            bottom: 8.0,
            left: 12.0,
        });

        let mut nav = Column::new().spacing(2).padding([4, 10]);
        let mut total_matches = 0usize;

        for (group_idx, (group_title, items)) in NAV_GROUPS.iter().enumerate() {
            let matched: Vec<&NavSpec> = items
                .iter()
                .filter(|item| {
                    q.is_empty()
                        || item.label.to_lowercase().contains(&q)
                        || item.keywords.contains(&q)
                })
                .collect();
            if matched.is_empty() {
                continue;
            }
            if group_idx > 0 && total_matches > 0 {
                nav = nav.push(
                    container(
                        container(text(""))
                            .width(Length::Fill)
                            .height(Length::Fixed(1.0))
                            .style(divider_style(p.border)),
                    )
                    .padding([8, 6]),
                );
            }
            total_matches += matched.len();
            if !group_title.is_empty() {
                nav = nav.push(
                    container(
                        text(*group_title)
                            .size(12)
                            .font(SEMIBOLD)
                            .color(p.text_muted),
                    )
                    .padding(Padding {
                        top: 4.0,
                        right: 10.0,
                        bottom: 4.0,
                        left: 10.0,
                    }),
                );
            }

            for item in matched {
                let active = active_tab == item.tab;
                nav = nav.push(
                    button(
                        row![
                            item.icon.view(
                                16.0,
                                if active { Color::WHITE } else { p.text_muted },
                            ),
                            text(item.label)
                                .size(14)
                                .font(if active {
                                    SEMIBOLD
                                } else {
                                    iced::Font::DEFAULT
                                })
                                .color(if active {
                                    Color::WHITE
                                } else {
                                    p.text_secondary
                                }),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([7, 10])
                    .on_press(Message::OpenSettings(item.tab))
                    .style(channel_row_button(p, active)),
                );

                // Indented tree sub-items with 2px white vertical indicator bar under active item
                if active && q.is_empty() && !item.subs.is_empty() {
                    let mut sub_col = Column::new().spacing(1).padding(Padding {
                        top: 2.0,
                        right: 0.0,
                        bottom: 4.0,
                        left: 16.0,
                    });
                    for (sub_idx, sub_label) in item.subs.iter().enumerate() {
                        let sub_active = self.settings_sub == sub_idx;
                        let bar_color = if sub_active {
                            Color::WHITE
                        } else {
                            Color::TRANSPARENT
                        };
                        sub_col = sub_col.push(
                            button(
                                row![
                                    container(text(""))
                                        .width(Length::Fixed(2.0))
                                        .height(Length::Fixed(18.0))
                                        .style(divider_style(bar_color)),
                                    text(*sub_label)
                                        .size(13)
                                        .font(if sub_active {
                                            SEMIBOLD
                                        } else {
                                            iced::Font::DEFAULT
                                        })
                                        .color(if sub_active {
                                            Color::WHITE
                                        } else {
                                            p.text_muted
                                        }),
                                ]
                                .spacing(10)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding([4, 6])
                            .on_press(Message::SelectSettingsSub(sub_idx))
                            .style(ghost_button(p, false)),
                        );
                    }
                    nav = nav.push(sub_col);
                }
            }
        }

        if total_matches == 0 {
            nav = nav.push(
                container(
                    text(format!("No settings match \"{}\"", self.settings_search))
                        .size(12)
                        .color(p.text_muted),
                )
                .padding([12, 10]),
            );
        }

        // Bottom red Quit ChudCord row (matching Screenshot 2's Log Out row)
        nav = nav.push(
            container(
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(1.0))
                    .style(divider_style(p.border)),
            )
            .padding([8, 6]),
        );
        nav = nav.push(
            button(
                row![
                    Icon::LogOut.view(16.0, p.danger),
                    text("Quit ChudCord").size(14).color(p.danger),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([7, 10])
            .on_press(Message::QuitApp)
            .style(ghost_button(p, false)),
        );

        let left_pane = container(
            column![
                profile_card,
                search_bar,
                scrollable(nav)
                    .height(Length::Fill)
                    .style(discord_scrollable(p)),
            ]
            .height(Length::Fill),
        )
        .width(Length::Fixed(238.0))
        .height(Length::Fill)
        .style(settings_sidebar_style(p));

        let (tab_heading, right_content): (&str, Element<'_, Message>) = match active_tab {
            SettingsTab::Account => ("Account", self.view_settings_account(p)),
            SettingsTab::DataPrivacy => ("Data & Privacy", self.view_settings_data_privacy(p)),
            SettingsTab::Notifications => ("Notifications", self.view_settings_notifications(p)),
            SettingsTab::VoiceVideo => ("Voice & Video", self.view_settings_voice_video(p)),
            SettingsTab::Appearance => ("Appearance", self.view_settings_appearance(p)),
            SettingsTab::Accessibility => ("Accessibility", self.view_settings_accessibility(p)),
            SettingsTab::KeybindsSystem => ("Keybinds & System", self.view_settings_keybinds(p)),
            SettingsTab::RegisteredGames => {
                ("Registered Games", self.view_settings_registered_games(p))
            }
            SettingsTab::StorageCache => ("Storage & Cache", self.view_settings_storage(p)),
            SettingsTab::ProfileEditor => ("Edit Profiles", container(text("")).into()),
        };

        // Slim 48px header with minimalist X (no circle ring, no "ESC" text)
        let header = container(
            row![
                text(tab_heading)
                    .size(14)
                    .font(SEMIBOLD)
                    .color(p.text_primary),
                horizontal_space(),
                button(container(Icon::Close.view(18.0, p.text_muted)).center(Length::Fill))
                    .width(30)
                    .height(30)
                    .padding(0)
                    .on_press(Message::CloseSettings)
                    .style(icon_button(p)),
            ]
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(48.0))
        .center_y(Length::Fixed(48.0))
        .padding([0, 20])
        .width(Length::Fill);

        let tab_glide = if self.config.general.reduced_motion {
            0.0
        } else {
            self.tab_anim
                .interpolate_with(|t| (1.0 - t) * 10.0, self.anim_now)
        };

        let right_pane = container(
            column![
                header,
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(1.0))
                    .style(divider_style(p.border)),
                scrollable(
                    container(
                        container(right_content)
                            .max_width(680)
                            .width(Length::Fill),
                    )
                    .width(Length::Fill)
                    .center_x(Length::Fill)
                    .padding(Padding {
                        top: 28.0 + tab_glide,
                        right: 32.0,
                        bottom: 48.0,
                        left: 32.0,
                    }),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .style(discord_scrollable(p)),
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(panel_style(p.bg_chat, None, 0.0));

        container(
            row![
                left_pane,
                container(text(""))
                    .width(Length::Fixed(1.0))
                    .height(Length::Fill)
                    .style(divider_style(p.border)),
                right_pane,
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .max_width(1140)
        .max_height(780)
        .width(Length::Fill)
        .height(Length::Fill)
        .clip(true)
        .style(settings_modal_style(p))
        .into()
    }

    // -----------------------------------------------------------------------
    // 1. ACCOUNT (1-to-1 with Screenshot 1)
    // -----------------------------------------------------------------------
    fn view_settings_account(&self, p: Palette) -> Element<'_, Message> {
        let pr = &self.profile_draft;
        let user_hex = self.identity.user_id().to_hex();
        let masked_uid = format!("••••••••••••{}", self.identity.user_id().short_id());
        let endpoint_str = self
            .net
            .as_ref()
            .map(|n| n.endpoint_id_string())
            .unwrap_or_else(|| "Initializing...".into());
        let endpoint_short = if endpoint_str.len() > 22 {
            format!("{}…{}", &endpoint_str[..10], &endpoint_str[endpoint_str.len() - 8..])
        } else {
            endpoint_str.clone()
        };
        let relay_str = self
            .relay_url
            .as_deref()
            .unwrap_or("Auto (Iroh Public NAT Relays)");

        let phrase_display = if self.reveal_recovery_phrase {
            self.identity.recovery_phrase()
        } else {
            "••••-••••-••••-••••-••••-••••".into()
        };

        let mut col = Column::new().spacing(0).width(Length::Fill);

        // Account Info
        col = col.push(section_heading("Account Info", p));
        col = col.push(self.account_inline_row(
            "Display Name",
            &pr.display_name,
            AccountEditField::DisplayName,
            p,
        ));
        col = col.push(self.account_inline_row(
            "Username",
            &pr.handle,
            AccountEditField::Handle,
            p,
        ));
        col = col.push(self.account_inline_row(
            "Pronouns",
            if pr.pronouns.trim().is_empty() {
                "Not set"
            } else {
                &pr.pronouns
            },
            AccountEditField::Pronouns,
            p,
        ));
        col = col.push(
            container(
                row![
                    text("User ID").size(14).color(p.text_primary),
                    horizontal_space(),
                    text(masked_uid).size(14).color(p.text_secondary),
                    button(text("Copy").size(13))
                        .padding([2, 6])
                        .on_press(Message::CopyText(user_hex))
                        .style(link_text_button(p)),
                    button(text("Friend Code").size(13).font(SEMIBOLD))
                        .padding([6, 14])
                        .on_press(Message::CopyMyFriendCode)
                        .style(settings_edit_button(p)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([12, 0]),
        );

        col = col.push(section_divider(p));

        // Identity & Security
        col = col.push(section_heading("Identity & Security", p));
        col = col.push(
            container(
                row![
                    column![
                        text("Recovery Phrase").size(14).color(p.text_primary),
                        text(phrase_display).size(12).color(p.text_muted),
                    ]
                    .spacing(3),
                    horizontal_space(),
                    button(
                        text(if self.reveal_recovery_phrase {
                            "Hide"
                        } else {
                            "Reveal"
                        })
                        .size(13),
                    )
                    .padding([2, 6])
                    .on_press(Message::ToggleRevealRecoveryPhrase)
                    .style(link_text_button(p)),
                    button(text("Copy").size(13).font(SEMIBOLD))
                        .padding([6, 14])
                        .on_press(Message::CopyRecoveryPhrase)
                        .style(settings_edit_button(p)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([12, 0]),
        );
        col = col.push(
            container(
                row![
                    text("Device Subkey").size(14).color(p.text_primary),
                    horizontal_space(),
                    text({
                        let hex = self.identity.device_id().to_hex();
                        format!("{} • Ed25519 + X25519", &hex[..10.min(hex.len())])
                    })
                    .size(13)
                    .color(p.text_secondary),
                ]
                .align_y(Alignment::Center),
            )
            .padding([12, 0]),
        );
        col = col.push(
            container(
                row![
                    column![
                        text("Encrypted Backup").size(14).color(p.text_primary),
                        text("Argon2id + XChaCha20-Poly1305 portable identity bundle")
                            .size(12)
                            .color(p.text_muted),
                    ]
                    .spacing(2),
                    horizontal_space(),
                    text_input("Passphrase (4+ chars)", &self.backup_passphrase)
                        .on_input(Message::BackupPassphraseChanged)
                        .secure(true)
                        .width(175)
                        .padding([6, 10])
                        .size(13)
                        .style(themed_input(p)),
                    button(text("Copy Backup").size(13).font(SEMIBOLD))
                        .padding([6, 14])
                        .on_press(Message::ExportEncryptedBackup)
                        .style(settings_edit_button(p)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([12, 0]),
        );
        col = col.push(
            container(
                column![
                    text("Restore Existing Identity")
                        .size(14)
                        .color(p.text_primary),
                    row![
                        text_input("Paste recovery phrase (XXXX-XXXX-...)", &self.restore_phrase_input)
                            .on_input(Message::RestorePhraseChanged)
                            .padding([7, 10])
                            .size(13)
                            .width(Length::Fill)
                            .style(themed_input(p)),
                        button(text("Restore").size(13).font(SEMIBOLD))
                            .on_press(Message::RestoreFromPhraseSubmit)
                            .style(danger_button(p))
                            .padding([7, 14]),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text_input("Paste chudcord-backup-v1:...", &self.restore_backup_input)
                            .on_input(Message::RestoreBackupInputChanged)
                            .padding([7, 10])
                            .size(13)
                            .width(Length::Fill)
                            .style(themed_input(p)),
                        text_input("Passphrase", &self.restore_backup_pass)
                            .on_input(Message::RestoreBackupPassChanged)
                            .secure(true)
                            .padding([7, 10])
                            .size(13)
                            .width(120)
                            .style(themed_input(p)),
                        button(text("Import").size(13).font(SEMIBOLD))
                            .on_press(Message::RestoreFromBackupSubmit)
                            .style(danger_button(p))
                            .padding([7, 14]),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(8),
            )
            .padding([12, 0]),
        );

        col = col.push(section_divider(p));

        // P2P Node Status (with Blurple info callout matching Screenshot 1!)
        col = col.push(section_heading("P2P Node Status", p));
        if !self.account_callout_dismissed {
            col = col.push(
                container(
                    container(
                        row![
                            Icon::Info.view(16.0, p.accent),
                            text("ChudCord runs 100% serverless over encrypted Iroh QUIC P2P. Your identity keys and messages stay on your device.")
                                .size(13)
                                .color(p.text_primary)
                                .width(Length::Fill),
                            button(Icon::Close.view(14.0, p.text_muted))
                                .padding([2, 4])
                                .on_press(Message::DismissAccountCallout)
                                .style(icon_button(p)),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .padding([12, 14])
                    .width(Length::Fill)
                    .style(settings_info_callout_style(p)),
                )
                .padding(Padding {
                    top: 6.0,
                    right: 0.0,
                    bottom: 10.0,
                    left: 0.0,
                }),
            );
        }

        col = col.push(
            container(
                row![
                    text("Connection Status").size(14).color(p.text_primary),
                    horizontal_space(),
                    container(text(""))
                        .width(Length::Fixed(8.0))
                        .height(Length::Fixed(8.0))
                        .style(pill_badge_style(if self.is_online {
                            p.status_online
                        } else {
                            p.status_idle
                        })),
                    text(&self.net_status).size(14).color(p.text_secondary),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([10, 0]),
        );
        col = col.push(
            container(
                row![
                    text("Iroh Endpoint ID").size(14).color(p.text_primary),
                    horizontal_space(),
                    text(endpoint_short).size(13).color(p.text_secondary),
                    button(text("Copy").size(13))
                        .padding([2, 6])
                        .on_press(Message::CopyText(endpoint_str))
                        .style(link_text_button(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([10, 0]),
        );
        col = col.push(
            container(
                row![
                    text("Home NAT Relay").size(14).color(p.text_primary),
                    horizontal_space(),
                    text(truncate_label(relay_str, 42))
                        .size(13)
                        .color(p.text_secondary),
                    button(text("Sync All").size(13).font(SEMIBOLD))
                        .padding([6, 14])
                        .on_press(Message::TriggerManualSync)
                        .style(settings_edit_button(p)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([10, 0]),
        );

        col.into()
    }

    fn account_inline_row<'a>(
        &'a self,
        label: &'static str,
        current_value: &'a str,
        field: AccountEditField,
        p: Palette,
    ) -> Element<'a, Message> {
        let is_editing = self.editing_account_field == Some(field);
        let right: Element<'a, Message> = if is_editing {
            row![
                text_input(label, &self.account_edit_draft)
                    .on_input(Message::AccountEditDraftChanged)
                    .on_submit(Message::SaveAccountEdit)
                    .width(210)
                    .padding([6, 10])
                    .size(13)
                    .style(themed_input(p)),
                button(text("Save").size(13).font(SEMIBOLD))
                    .padding([6, 14])
                    .on_press(Message::SaveAccountEdit)
                    .style(primary_button(p)),
                button(text("Cancel").size(13))
                    .padding([6, 10])
                    .on_press(Message::CancelAccountEdit)
                    .style(ghost_button(p, false)),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        } else {
            row![
                text(current_value).size(14).color(p.text_secondary),
                button(text("Edit").size(13).font(SEMIBOLD))
                    .padding([6, 16])
                    .on_press(Message::StartAccountEdit(field))
                    .style(settings_edit_button(p)),
            ]
            .spacing(14)
            .align_y(Alignment::Center)
            .into()
        };

        container(
            row![text(label).size(14).color(p.text_primary), horizontal_space(), right]
                .align_y(Alignment::Center),
        )
        .padding([11, 0])
        .into()
    }

    // -----------------------------------------------------------------------
    // 2. REGISTERED GAMES (1-to-1 with Screenshot 2)
    // -----------------------------------------------------------------------
    fn view_settings_registered_games(&self, p: Palette) -> Element<'_, Message> {
        let mut col = Column::new().spacing(0).width(Length::Fill);

        col = col.push(section_heading("Current Game", p));

        let current_card_body: Element<'_, Message> = if let Some(ref game) = self.detected_game {
            row![
                container(text(""))
                    .width(Length::Fixed(10.0))
                    .height(Length::Fixed(10.0))
                    .style(pill_badge_style(p.status_online)),
                column![
                    text(format!("Playing {game}"))
                        .size(15)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                    text("Detected live from your running Windows apps")
                        .size(12)
                        .color(p.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                button(text("Refresh").size(12).font(SEMIBOLD))
                    .padding([6, 12])
                    .on_press(Message::RefreshRunningApps)
                    .style(settings_edit_button(p)),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .into()
        } else {
            row![
                column![
                    text("No game detected")
                        .size(15)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                    row![
                        text("Not seeing your game?").size(13).color(p.text_muted),
                        button(text("Add it!").size(13))
                            .padding([0, 2])
                            .on_press(Message::ToggleAddGameForm)
                            .style(link_text_button(p)),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                ]
                .spacing(3),
                horizontal_space(),
                button(text("Scan").size(12).font(SEMIBOLD))
                    .padding([6, 14])
                    .on_press(Message::RefreshRunningApps)
                    .style(settings_edit_button(p)),
            ]
            .align_y(Alignment::Center)
            .into()
        };

        col = col.push(
            container(current_card_body)
                .padding(18)
                .width(Length::Fill)
                .style(settings_section_card_style(p)),
        );

        if self.adding_game_open {
            let mut picker = Column::new().spacing(10);
            picker = picker.push(
                row![
                    text_input("Game or app name (e.g. Minecraft)", &self.new_game_input)
                        .on_input(Message::NewGameInputChanged)
                        .on_submit(Message::AddRegisteredGame(
                            self.new_game_input.clone(),
                            self.new_game_input.clone(),
                        ))
                        .padding([7, 10])
                        .size(13)
                        .width(Length::Fill)
                        .style(themed_input(p)),
                    button(text("Add Game").size(13).font(SEMIBOLD))
                        .padding([7, 14])
                        .on_press(Message::AddRegisteredGame(
                            self.new_game_input.clone(),
                            self.new_game_input.clone(),
                        ))
                        .style(primary_button(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );

            if !self.running_apps.is_empty() {
                picker = picker.push(
                    text("Detected running apps (click to add):")
                        .size(12)
                        .color(p.text_muted),
                );
                let mut apps_col = Column::new().spacing(6);
                for chunk in self.running_apps.iter().take(12).collect::<Vec<_>>().chunks(3) {
                    let mut r = Row::new().spacing(6);
                    for (app, title) in chunk {
                        let label = truncate_label(
                            if !app.is_empty() { app } else { title },
                            20,
                        );
                        r = r.push(
                            button(text(format!("+ {label}")).size(12))
                                .padding([5, 10])
                                .on_press(Message::AddRegisteredGame(app.clone(), app.clone()))
                                .style(settings_edit_button(p)),
                        );
                    }
                    apps_col = apps_col.push(r);
                }
                picker = picker.push(apps_col);
            }

            col = col.push(
                container(
                    container(picker)
                        .padding(14)
                        .width(Length::Fill)
                        .style(settings_section_card_style(p)),
                )
                .padding(Padding {
                    top: 10.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                }),
            );
        }

        col = col.push(section_divider(p));

        col = col.push(section_heading("Added Games", p));
        col = col.push(
            container(
                text("Toggle which games & apps display as your live P2P activity status.")
                    .size(13)
                    .color(p.text_muted),
            )
            .padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: 10.0,
                left: 0.0,
            }),
        );

        col = col.push(
            container(
                row![
                    text("Display current activity as a status message")
                        .size(14)
                        .color(p.text_primary),
                    horizontal_space(),
                    toggler(self.config.profile_widgets.show_activity_status)
                        .on_toggle(Message::ToggleActivityStatus)
                        .size(20)
                        .style(discord_toggler(p)),
                ]
                .align_y(Alignment::Center),
            )
            .padding([8, 0]),
        );

        if self.config.registered_games.is_empty() {
            col = col.push(
                container(
                    text("No games added yet — click 'Add it!' above to register any running app or game.")
                        .size(13)
                        .color(p.text_muted),
                )
                .padding([20, 0]),
            );
        } else {
            for (idx, g) in self.config.registered_games.iter().enumerate() {
                let verified_badge: Element<'_, Message> = if g.verified {
                    container(Icon::Check.view(9.0, Color::WHITE))
                        .width(Length::Fixed(15.0))
                        .height(Length::Fixed(15.0))
                        .center(Length::Fixed(15.0))
                        .style(pill_badge_style(p.accent))
                        .into()
                } else {
                    container(text("")).into()
                };

                col = col.push(
                    container(
                        row![
                            column![
                                row![
                                    text(&g.name)
                                        .size(15)
                                        .font(SEMIBOLD)
                                        .color(p.text_primary),
                                    verified_badge,
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                                text(format_last_played(g.last_played_ms))
                                    .size(12)
                                    .color(p.text_muted),
                            ]
                            .spacing(2),
                            horizontal_space(),
                            button(Icon::Trash.view(14.0, p.text_muted))
                                .padding([5, 6])
                                .on_press(Message::RemoveRegisteredGame(idx))
                                .style(icon_button(p)),
                            toggler(g.enabled)
                                .on_toggle(move |v| Message::ToggleRegisteredGame(idx, v))
                                .size(22)
                                .style(discord_toggler(p)),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .padding([12, 0]),
                );
            }
        }

        col.into()
    }

    // -----------------------------------------------------------------------
    // 3. DATA & PRIVACY
    // -----------------------------------------------------------------------
    fn view_settings_data_privacy(&self, p: Palette) -> Element<'_, Message> {
        column![
            section_heading("Network Privacy", p),
            row![
                column![
                    text("IP Privacy Mode (Relay-Only)")
                        .size(14)
                        .color(p.text_primary),
                    text("Never share direct IP addresses with peers; route through Iroh public relays.")
                        .size(12)
                        .color(p.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                toggler(self.config.network.relay_only_ip_privacy)
                    .on_toggle(Message::ToggleRelayOnlyPrivacy)
                    .size(22)
                    .style(discord_toggler(p)),
            ]
            .align_y(Alignment::Center),
            section_divider(p),
            section_heading("Bandwidth & Sync", p),
            row![
                column![
                    text("Upload Cap (kbps, 0 = unlimited)")
                        .size(13)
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
                        .size(13)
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
            button(
                row![
                    Icon::Sync.view(13.0, p.text_primary),
                    text("Force Anti-Entropy Sync All Spaces")
                        .size(13)
                        .font(SEMIBOLD),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .on_press(Message::TriggerManualSync)
            .style(settings_edit_button(p))
            .padding([8, 14]),
        ]
        .spacing(12)
        .into()
    }

    // -----------------------------------------------------------------------
    // 4. NOTIFICATIONS
    // -----------------------------------------------------------------------
    fn view_settings_notifications(&self, p: Palette) -> Element<'_, Message> {
        let t = &self.active_theme;
        column![
            section_heading("Desktop Alerts", p),
            row![
                column![
                    text("Enable Desktop Notifications")
                        .size(14)
                        .color(p.text_primary),
                    text("Native Windows 10/11 toast notifications for incoming messages.")
                        .size(12)
                        .color(p.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                toggler(self.config.general.desktop_notifications)
                    .on_toggle(Message::ToggleDesktopNotifications)
                    .size(22)
                    .style(discord_toggler(p)),
            ]
            .align_y(Alignment::Center),
            row![
                column![
                    text("Enable Audio Cues").size(14).color(p.text_primary),
                    text("Play chimes on voice join/leave, mute, deafen, and new messages.")
                        .size(12)
                        .color(p.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                toggler(self.config.general.custom_sounds_enabled)
                    .on_toggle(Message::ToggleCustomSounds)
                    .size(22)
                    .style(discord_toggler(p)),
            ]
            .align_y(Alignment::Center),
            section_divider(p),
            section_heading("Sound Cues (.wav / .ogg / .mp3)", p),
            sound_row("Voice Join", t.sounds.voice_join_sound.as_deref(), SoundField::VoiceJoin, SoundCue::VoiceJoin, p),
            sound_row("Voice Leave", t.sounds.voice_leave_sound.as_deref(), SoundField::VoiceLeave, SoundCue::VoiceLeave, p),
            sound_row("Mute / Unmute", t.sounds.mute_sound.as_deref(), SoundField::Mute, SoundCue::Mute, p),
            sound_row("Deafen", t.sounds.deafen_sound.as_deref(), SoundField::Deafen, SoundCue::Deafen, p),
            sound_row("New Message", t.sounds.message_sound.as_deref(), SoundField::Message, SoundCue::Message, p),
            sound_row("Mention Ping", t.sounds.mention_sound.as_deref(), SoundField::Mention, SoundCue::Mention, p),
        ]
        .spacing(12)
        .into()
    }

    // -----------------------------------------------------------------------
    // 5. VOICE & VIDEO
    // -----------------------------------------------------------------------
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

        let fill_w = (self.mic_meter_visual * 460.0).max(4.0);
        let meter_color = if self.mic_db >= a.vad_threshold_db {
            p.status_online
        } else {
            p.text_muted
        };

        column![
            row![
                section_heading("Audio Devices", p),
                horizontal_space(),
                button(
                    row![Icon::Sync.view(13.0, p.text_primary), text("Refresh").size(12)]
                        .spacing(6)
                        .align_y(Alignment::Center),
                )
                .on_press(Message::RefreshAudioDevices)
                .style(settings_edit_button(p))
                .padding([6, 12]),
            ]
            .align_y(Alignment::Center),
            row![
                column![
                    text("Input Device").size(13).color(p.text_secondary),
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
                    text("Output Device").size(13).color(p.text_secondary),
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
                            "Stop Testing"
                        } else {
                            "Let's Check"
                        })
                        .size(13)
                        .font(SEMIBOLD),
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
                        ButtonTone::Primary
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
                    .height(Length::Fixed(8.0))
                    .style(pill_badge_style(meter_color)),
            )
            .width(Length::Fixed(460.0))
            .height(Length::Fixed(8.0))
            .style(panel_style(p.bg_input, Some(p.border), 999.0)),
            section_divider(p),
            section_heading("Voice Processing", p),
            row![
                text("RNNoise Neural Noise Suppression")
                    .size(14)
                    .color(p.text_primary),
                horizontal_space(),
                toggler(a.rnnoise_enabled)
                    .on_toggle(Message::ToggleRnnoise)
                    .size(22)
                    .style(discord_toggler(p)),
            ]
            .align_y(Alignment::Center),
            row![
                text("Push-to-Talk Mode").size(14).color(p.text_primary),
                horizontal_space(),
                toggler(a.push_to_talk)
                    .on_toggle(Message::TogglePushToTalk)
                    .size(22)
                    .style(discord_toggler(p)),
            ]
            .align_y(Alignment::Center),
            text(format!("Input Sensitivity (VAD): {:.0} dBFS", a.vad_threshold_db))
                .size(13)
                .color(p.text_secondary),
            slider(-70.0..=-15.0, a.vad_threshold_db, Message::VadThresholdChanged).step(1.0_f32),
            row![
                column![
                    text(format!("Input Volume: {:.0}%", a.input_volume * 100.0))
                        .size(13)
                        .color(p.text_secondary),
                    slider(0.0..=2.0, a.input_volume, Message::InputVolumeChanged).step(0.05_f32),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    text(format!("Output Volume: {:.0}%", a.output_volume * 100.0))
                        .size(13)
                        .color(p.text_secondary),
                    slider(0.0..=2.0, a.output_volume, Message::OutputVolumeChanged).step(0.05_f32),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .spacing(14),
            section_divider(p),
            section_heading("Screen Share (Tile-Delta SIMD 60 FPS)", p),
            row![
                button(text("720p").size(13))
                    .on_press(Message::SelectVideoHeight(720))
                    .style(surface_button(p, v.preferred_height == 720))
                    .padding([6, 14]),
                button(text("1080p").size(13))
                    .on_press(Message::SelectVideoHeight(1080))
                    .style(surface_button(p, v.preferred_height == 1080))
                    .padding([6, 14]),
                button(text("30 FPS").size(13))
                    .on_press(Message::SelectVideoFps(30))
                    .style(surface_button(p, v.preferred_fps == 30))
                    .padding([6, 14]),
                button(text("60 FPS").size(13))
                    .on_press(Message::SelectVideoFps(60))
                    .style(surface_button(p, v.preferred_fps == 60))
                    .padding([6, 14]),
            ]
            .spacing(8),
            row![
                text("Low-Latency Fast Encoding Profile")
                    .size(14)
                    .color(p.text_primary),
                horizontal_space(),
                toggler(v.hardware_encoding)
                    .on_toggle(Message::ToggleHardwareEncoding)
                    .size(22)
                    .style(discord_toggler(p)),
            ]
            .align_y(Alignment::Center),
            row![
                text("Capture System Audio (WASAPI Loopback -> Stereo Opus)")
                    .size(14)
                    .color(p.text_primary),
                horizontal_space(),
                toggler(v.capture_system_audio)
                    .on_toggle(Message::ToggleCaptureSystemAudio)
                    .size(22)
                    .style(discord_toggler(p)),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12)
        .into()
    }

    // -----------------------------------------------------------------------
    // 6. APPEARANCE
    // -----------------------------------------------------------------------
    fn view_settings_appearance(&self, p: Palette) -> Element<'_, Message> {
        let mut preset_grid = Column::new().spacing(8);
        for chunk in self.themes.chunks(3) {
            let mut preset_row = Row::new().spacing(8);
            for t in chunk {
                let active = self.active_theme.name == t.name;
                let sw = hex_color(&t.colors.accent, p.accent);
                preset_row = preset_row.push(
                    button(
                        row![
                            container(text(""))
                                .width(Length::Fixed(10.0))
                                .height(Length::Fixed(10.0))
                                .style(pill_badge_style(sw)),
                            text(&t.name).size(13),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::SelectThemePreset(t.name.clone()))
                    .style(surface_button(p, active))
                    .padding([8, 14]),
                );
            }
            preset_grid = preset_grid.push(preset_row);
        }

        let t = &self.active_theme;

        column![
            section_heading("Themes", p),
            preset_grid,
            row![
                button(text("Cozy").size(13))
                    .on_press(Message::SetDensity(MessageDensity::Cozy))
                    .style(surface_button(p, t.layout.density == MessageDensity::Cozy))
                    .padding([7, 16]),
                button(text("Compact").size(13))
                    .on_press(Message::SetDensity(MessageDensity::Compact))
                    .style(surface_button(p, t.layout.density == MessageDensity::Compact))
                    .padding([7, 16]),
            ]
            .spacing(8),
            section_divider(p),
            section_heading("Live Theme Editor", p),
            row![
                theme_color_field("Rail Bg", &t.colors.bg_rail, ThemeColorField::BgRail, p),
                theme_color_field("Sidebar Bg", &t.colors.bg_sidebar, ThemeColorField::BgSidebar, p),
                theme_color_field("Chat Bg", &t.colors.bg_chat, ThemeColorField::BgChat, p),
                theme_color_field("Surface Bg", &t.colors.bg_surface, ThemeColorField::BgSurface, p),
            ]
            .spacing(10),
            row![
                theme_color_field("Accent", &t.colors.accent, ThemeColorField::Accent, p),
                theme_color_field("Text Primary", &t.colors.text_primary, ThemeColorField::TextPrimary, p),
                theme_color_field("Text Secondary", &t.colors.text_secondary, ThemeColorField::TextSecondary, p),
                theme_color_field("Border", &t.colors.border, ThemeColorField::Border, p),
            ]
            .spacing(10),
            row![
                text_input("Custom Theme Name", &self.custom_theme_name)
                    .on_input(Message::ThemeCustomNameChanged)
                    .padding(8)
                    .width(220)
                    .style(themed_input(p)),
                button(text("Save .toml").size(13).font(SEMIBOLD))
                    .on_press(Message::SaveCustomTheme)
                    .style(primary_button(p))
                    .padding([8, 14]),
                button(text("Import .toml").size(13))
                    .on_press(Message::ImportThemeFile)
                    .style(settings_edit_button(p))
                    .padding([8, 14]),
                button(text("Copy TOML").size(13))
                    .on_press(Message::ExportActiveTheme)
                    .style(settings_edit_button(p))
                    .padding([8, 14]),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(12)
        .into()
    }

    // -----------------------------------------------------------------------
    // 7. ACCESSIBILITY
    // -----------------------------------------------------------------------
    fn view_settings_accessibility(&self, p: Palette) -> Element<'_, Message> {
        let t = &self.active_theme;
        column![
            section_heading("Motion & Display", p),
            row![
                column![
                    text("Enable Reduced Motion").size(14).color(p.text_primary),
                    text("Minimize tab transitions, modal glides, and rail animations.")
                        .size(12)
                        .color(p.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                toggler(self.config.general.reduced_motion)
                    .on_toggle(Message::ToggleReducedMotion)
                    .size(22)
                    .style(discord_toggler(p)),
            ]
            .align_y(Alignment::Center),
            section_divider(p),
            column![
                text(format!("Chat Font Scaling: {:.1}px", t.typography.base_size))
                    .size(13)
                    .color(p.text_secondary),
                slider(12.0..=18.0, t.typography.base_size, Message::ThemeBaseSizeChanged)
                    .step(0.5_f32),
            ]
            .spacing(6),
            column![
                text(format!("Corner Radius: {:.0}px", t.layout.border_radius))
                    .size(13)
                    .color(p.text_secondary),
                slider(2.0..=18.0, t.layout.border_radius, Message::ThemeRadiusChanged),
            ]
            .spacing(6),
            column![
                text(format!("Sidebar Width: {:.0}px", t.layout.sidebar_width))
                    .size(13)
                    .color(p.text_secondary),
                slider(220.0..=300.0, t.layout.sidebar_width, Message::ThemeSidebarWidthChanged)
                    .step(4.0_f32),
            ]
            .spacing(6),
            text("Use Appearance -> Save .toml to persist layout sliders.")
                .size(12)
                .color(p.text_muted),
        ]
        .spacing(14)
        .into()
    }

    // -----------------------------------------------------------------------
    // 8. KEYBINDS & SYSTEM
    // -----------------------------------------------------------------------
    fn view_settings_keybinds(&self, p: Palette) -> Element<'_, Message> {
        let kb = &self.config.keybinds;
        column![
            section_heading("Global Hotkeys", p),
            keybind_row("Toggle Mute", &kb.toggle_mute, KeybindField::ToggleMute, p),
            keybind_row("Toggle Deafen", &kb.toggle_deafen, KeybindField::ToggleDeafen, p),
            keybind_row("Push-to-Talk (e.g. Mouse4, V)", &kb.push_to_talk, KeybindField::PushToTalk, p),
            keybind_row("Quick Switcher", &kb.quick_switcher, KeybindField::QuickSwitcher, p),
            keybind_row("Search Messages", &kb.search_messages, KeybindField::SearchMessages, p),
            section_divider(p),
            section_heading("Desktop & Startup", p),
            row![
                text("Keep Active in Windows System Tray")
                    .size(14)
                    .color(p.text_primary),
                horizontal_space(),
                toggler(self.config.general.minimize_to_tray)
                    .on_toggle(Message::ToggleMinimizeToTray)
                    .size(22)
                    .style(discord_toggler(p)),
            ]
            .align_y(Alignment::Center),
            row![
                text("Launch Automatically on Windows Startup")
                    .size(14)
                    .color(p.text_primary),
                horizontal_space(),
                toggler(self.config.general.start_on_boot)
                    .on_toggle(Message::ToggleStartOnBoot)
                    .size(22)
                    .style(discord_toggler(p)),
            ]
            .align_y(Alignment::Center),
            row![
                text("Presence").size(14).color(p.text_primary),
                horizontal_space(),
                pick_list(
                    PresenceStatus::all_selectable(),
                    Some(self.profile_draft.presence),
                    Message::ProfilePresenceSelected
                )
                .width(180),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12)
        .into()
    }

    // -----------------------------------------------------------------------
    // 9. STORAGE & CACHE
    // -----------------------------------------------------------------------
    fn view_settings_storage(&self, p: Palette) -> Element<'_, Message> {
        let cache_mb = self.blob_cache_bytes as f64 / 1_048_576.0;
        column![
            section_heading("Local Blob Cache", p),
            row![
                text("Cached Media & Attachments")
                    .size(14)
                    .color(p.text_primary),
                horizontal_space(),
                text(format!("{cache_mb:.2} MiB"))
                    .size(14)
                    .color(p.text_secondary),
            ]
            .align_y(Alignment::Center),
            row![
                column![
                    text("Max Cache Limit (MiB)")
                        .size(13)
                        .color(p.text_secondary),
                    text_input("512", &self.config.storage.max_blob_cache_mb.to_string())
                        .on_input(Message::MaxCacheMbChanged)
                        .padding(9)
                        .style(themed_input(p)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    text("Auto-Download Media Limit (MiB)")
                        .size(13)
                        .color(p.text_secondary),
                    text_input("10", &self.config.storage.auto_download_max_mb.to_string())
                        .on_input(Message::AutoDownloadMbChanged)
                        .padding(9)
                        .style(themed_input(p)),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .spacing(12),
            button(text("Clear Local Blob Cache").size(13).font(SEMIBOLD))
                .on_press(Message::ClearBlobCache)
                .style(danger_button(p))
                .padding([8, 16]),
            section_divider(p),
            section_heading("Data Directory", p),
            text(self.paths.root_dir().display().to_string())
                .size(13)
                .color(p.text_secondary),
        ]
        .spacing(12)
        .into()
    }
}

fn section_heading<'a>(title: &'static str, p: Palette) -> Element<'a, Message> {
    container(
        text(title)
            .size(20)
            .font(SEMIBOLD)
            .color(p.text_primary),
    )
    .padding(Padding {
        top: 6.0,
        right: 0.0,
        bottom: 6.0,
        left: 0.0,
    })
    .into()
}

fn section_divider<'a>(p: Palette) -> Element<'a, Message> {
    container(
        container(text(""))
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(divider_style(alpha_color(p.text_primary, 0.07))),
    )
    .padding(Padding {
        top: 18.0,
        right: 0.0,
        bottom: 18.0,
        left: 0.0,
    })
    .into()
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
            .style(settings_edit_button(p))
            .padding([5, 8]),
        button(text("Choose").size(12))
            .on_press(Message::PickSoundCueFile(field))
            .style(settings_edit_button(p))
            .padding([5, 10]),
        button(text("Reset").size(12))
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
        text(label).size(14).color(p.text_primary).width(Length::Fill),
        text_input("Keybind...", value)
            .on_input(move |s| Message::KeybindChanged(field, s))
            .width(210)
            .padding(8)
            .size(13)
            .style(themed_input(p)),
    ]
    .align_y(Alignment::Center)
    .spacing(12)
    .into()
}

fn format_last_played(ms: i64) -> String {
    if ms <= 0 {
        return "Added manually".into();
    }
    let now_ms = chrono::Utc::now().timestamp_millis();
    let diff_mins = ((now_ms - ms).max(0)) / 60_000;
    if diff_mins < 2 {
        "Last played just now".into()
    } else if diff_mins < 60 {
        format!("Last played {diff_mins} minutes ago")
    } else if diff_mins < 60 * 24 {
        let hrs = diff_mins / 60;
        format!("Last played {hrs} hour{} ago", if hrs == 1 { "" } else { "s" })
    } else {
        Local
            .timestamp_millis_opt(ms)
            .single()
            .map(|dt| format!("Last played {}", dt.format("%b %-d, %Y")))
            .unwrap_or_else(|| "Played recently".into())
    }
}
