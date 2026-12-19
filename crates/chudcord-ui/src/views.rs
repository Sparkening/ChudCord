use chudcord_core::{
    identity::UserId,
    model::{BlobHash, ChannelKind, ChatMessage, PresenceStatus, Role},
    theme::MessageDensity,
};
use chudcord_media::CapturedThumbnail;
use chudcord_net::VoiceParticipantState;
use chrono::{Local, TimeZone};
use iced::{
    widget::{
        button, column, container, image, markdown, row, scrollable, slider, text, text_input,
        toggler, Column, Row,
    },
    Alignment, Color, ContentFit, Element, Length, Padding,
};

use crate::{
    app::{
        ActiveOverlay, ActiveScreen, ChudCordApp, Message, SettingsTab, SharePickerTab,
        SpaceModalTab,
    },
    icons::Icon,
    palette::{
        circle_badge_style, danger_button, divider_style, elevated_card_style, ghost_button,
        hex_color, icon_danger_toggle, panel_style, pill_badge_style, primary_button, rail_button,
        reaction_pill, speaking_tile_style, surface_button, themed_input, toned_button,
        transparent_input, user_accent_color, ButtonTone, Palette,
    },
};

const QUICK_EMOJIS: &[&str] = &[
    "👍", "🔥", "😂", "❤️", "💀", "🚀", "👀", "🎉", "🫡", "💯", "🤝", "😤", "🧠", "⚡", "🎮", "🎧",
    "🖥️", "🦀", "✨", "😎", "🤔", "😢", "👏", "🙌",
];

pub fn horizontal_space<'a>() -> Element<'a, Message> {
    container(text("")).width(Length::Fill).into()
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

pub fn presence_color(status: PresenceStatus, p: Palette) -> Color {
    match status {
        PresenceStatus::Online => p.status_online,
        PresenceStatus::Idle => p.status_idle,
        PresenceStatus::DoNotDisturb => p.status_dnd,
        PresenceStatus::Invisible | PresenceStatus::Offline => p.status_offline,
    }
}

impl ChudCordApp {
    pub fn view(&self) -> Element<'_, Message> {
        let p = self.palette();

        let main_content: Element<'_, Message> = if let Some(ref ov) = self.overlay {
            self.view_overlay(ov, p)
        } else {
            match self.screen {
                ActiveScreen::Settings(tab) => self.view_settings(tab, p),
                ActiveScreen::VoiceStage if self.stream_fullscreen => {
                    self.view_voice_stage(p)
                }
                ActiveScreen::Chat | ActiveScreen::VoiceStage => self.view_workspace(p),
            }
        };

        if let Some(ref toast) = self.toast {
            let banner = container(
                row![
                    text(toast).size(13).color(Color::WHITE),
                    horizontal_space(),
                    button(Icon::Close.view(14.0, Color::WHITE))
                        .on_press(Message::DismissToast)
                        .style(ghost_button(p, false))
                        .padding([3, 6]),
                ]
                .align_y(Alignment::Center)
                .spacing(10),
            )
            .padding([8, 16])
            .width(Length::Fill)
            .style(panel_style(p.accent, None, 0.0));

            column![banner, main_content]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            main_content
        }
    }

    fn view_workspace(&self, p: Palette) -> Element<'_, Message> {
        let rail = self.view_space_rail(p);
        let sidebar = self.view_channel_sidebar(p);
        let center = match self.screen {
            ActiveScreen::VoiceStage => self.view_voice_stage(p),
            _ => self.view_chat_area(p),
        };

        let mut layout = row![rail, sidebar, center]
            .width(Length::Fill)
            .height(Length::Fill);

        if self.config.general.show_member_list && self.screen == ActiveScreen::Chat {
            layout = layout.push(self.view_member_list(p));
        }

        layout.into()
    }

    pub fn view_avatar<'a>(
        &'a self,
        user_id: UserId,
        blob: Option<&'a BlobHash>,
        size: f32,
        speaking_ring: bool,
        p: Palette,
    ) -> Element<'a, Message> {
        let ring = if speaking_ring {
            Some(p.status_online)
        } else {
            None
        };
        if let Some(hash) = blob {
            if let Some(handle) = self.image_cache.get(hash) {
                return container(
                    image(handle.clone())
                        .width(Length::Fixed(size))
                        .height(Length::Fixed(size))
                        .content_fit(ContentFit::Cover),
                )
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .style(panel_style(Color::TRANSPARENT, ring, size * 0.5))
                .clip(true)
                .into();
            }
        }
        let name = self.display_name_for(user_id);
        let initials = self.initials_for(&name);
        let bg = user_accent_color(user_id);
        container(text(initials).size((size * 0.38).max(10.0)).color(Color::WHITE))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .center_x(Length::Fixed(size))
            .center_y(Length::Fixed(size))
            .style(circle_badge_style(bg, ring))
            .into()
    }

    fn view_space_rail(&self, p: Palette) -> Element<'_, Message> {
        let mut items = Column::new()
            .spacing(8)
            .align_x(Alignment::Center)
            .padding(Padding {
                top: 12.0,
                right: 0.0,
                bottom: 12.0,
                left: 0.0,
            });

        let group_spaces: Vec<_> = self.spaces.iter().filter(|s| !s.is_dm).collect();
        let dm_spaces: Vec<_> = self.spaces.iter().filter(|s| s.is_dm).collect();

        // Group Spaces
        for space in group_spaces {
            let active = self.active_space_id.as_ref() == Some(&space.id);
            let unread = self.unread_spaces.contains(&space.id);
            let pill_h = if active {
                32.0
            } else if unread {
                10.0
            } else {
                0.0
            };
            let pill = container(text(""))
                .width(Length::Fixed(4.0))
                .height(Length::Fixed(pill_h))
                .style(pill_badge_style(Color::WHITE));

            let icon_content: Element<'_, Message> = if let Some(ref hash) = space.icon_blob {
                if let Some(handle) = self.image_cache.get(hash) {
                    image(handle.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Cover)
                        .into()
                } else {
                    text(self.initials_for(&space.name)).size(15).into()
                }
            } else {
                text(self.initials_for(&space.name)).size(15).into()
            };

            let btn = button(
                container(icon_content)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .width(46)
            .height(46)
            .padding(0)
            .on_press(Message::SelectSpace(space.id.clone()))
            .style(rail_button(p, active, None));

            items = items.push(
                row![
                    container(pill)
                        .width(Length::Fixed(6.0))
                        .center_y(Length::Fixed(46.0)),
                    btn,
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }

        // Divider before DMs
        if !dm_spaces.is_empty() {
            items = items.push(
                container(text(""))
                    .width(Length::Fixed(32.0))
                    .height(Length::Fixed(2.0))
                    .style(divider_style(p.border)),
            );
            for dm in dm_spaces {
                let active = self.active_space_id.as_ref() == Some(&dm.id);
                let unread = self.unread_spaces.contains(&dm.id);
                let pill_h = if active {
                    30.0
                } else if unread {
                    10.0
                } else {
                    0.0
                };
                let pill = container(text(""))
                    .width(Length::Fixed(4.0))
                    .height(Length::Fixed(pill_h))
                    .style(pill_badge_style(Color::WHITE));

                let btn = button(
                    container(Icon::MessageSquare.view(
                        20.0,
                        if active { Color::WHITE } else { p.text_secondary },
                    ))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
                )
                .width(46)
                .height(46)
                .on_press(Message::SelectSpace(dm.id.clone()))
                .style(rail_button(p, active, None));

                items = items.push(
                    row![
                        container(pill)
                            .width(Length::Fixed(6.0))
                            .center_y(Length::Fixed(46.0)),
                        btn,
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }
        }

        let add_btn = button(
            container(Icon::Plus.view(20.0, p.status_online))
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .width(46)
        .height(46)
        .on_press(Message::OpenOverlay(ActiveOverlay::SpaceModal(
            SpaceModalTab::CreateSpace,
        )))
        .style(rail_button(p, false, Some(p.bg_surface)));

        let settings_btn = button(
            container(Icon::Settings.view(19.0, p.text_secondary))
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .width(46)
        .height(46)
        .on_press(Message::OpenSettings(SettingsTab::Profile))
        .style(rail_button(p, false, Some(p.bg_surface)));

        let rail_col = column![
            scrollable(items).height(Length::Fill),
            container(
                column![
                    container(text(""))
                        .width(Length::Fixed(32.0))
                        .height(Length::Fixed(1.0))
                        .style(divider_style(p.border)),
                    add_btn,
                    settings_btn
                ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .padding([10, 0])
            .center_x(Length::Fill),
        ]
        .width(72)
        .height(Length::Fill);

        container(rail_col)
            .width(72)
            .height(Length::Fill)
            .style(panel_style(p.bg_rail, None, 0.0))
            .into()
    }

    fn view_channel_sidebar(&self, p: Palette) -> Element<'_, Message> {
        let space_name = self
            .active_space()
            .map(|s| s.name.as_str())
            .unwrap_or("ChudCord");
        let is_dm = self.active_space().map_or(false, |s| s.is_dm);
        let can_manage = self.my_role_in_active_space().can_manage_channels() && !is_dm;

        let mut header_actions = Row::new().spacing(4).align_y(Alignment::Center);
        if can_manage {
            header_actions = header_actions.push(
                button(Icon::Sliders.view(15.0, p.text_secondary))
                    .on_press(Message::OpenOverlay(ActiveOverlay::SpaceSettings))
                    .style(ghost_button(p, false))
                    .padding([5, 6]),
            );
        }
        header_actions = header_actions.push(
            button(Icon::Plus.view(15.0, p.text_secondary))
                .on_press(Message::ToggleNewChannelForm)
                .style(ghost_button(p, self.show_new_channel_form))
                .padding([5, 6]),
        );

        let header = container(
            row![
                text(space_name).size(15).color(p.text_primary),
                horizontal_space(),
                header_actions,
            ]
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(54.0))
        .center_y(Length::Fixed(54.0))
        .padding([0, 14])
        .width(Length::Fill)
        .style(panel_style(p.bg_sidebar, None, 0.0));

        let mut list = Column::new().spacing(3).padding([10, 8]);

        // Quick P2P Invite / Sync Action Strip
        list = list.push(
            container(
                row![
                    button(
                        row![
                            Icon::Copy.view(12.0, p.text_primary),
                            text(if is_dm { "Friend Code" } else { "Invite" }).size(11),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .on_press(if is_dm {
                        Message::CopyMyFriendCode
                    } else {
                        Message::CopyActiveInvite
                    })
                    .style(surface_button(p, false))
                    .padding([6, 10]),
                    button(
                        row![
                            Icon::Sync.view(12.0, p.text_secondary),
                            text("Sync").size(11),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::TriggerManualSync)
                    .style(ghost_button(p, false))
                    .padding([6, 9]),
                ]
                .spacing(6),
            )
            .padding(Padding {
                top: 0.0,
                right: 2.0,
                bottom: 8.0,
                left: 2.0,
            }),
        );

        if self.show_new_channel_form {
            let kind_row = row![
                button(
                    row![Icon::Hash.view(12.0, Color::WHITE), text("Text").size(11)]
                        .spacing(4)
                        .align_y(Alignment::Center),
                )
                .on_press(Message::NewChannelKindSelected(ChannelKind::Text))
                .style(surface_button(p, self.new_channel_kind == ChannelKind::Text))
                .padding([5, 9]),
                button(
                    row![Icon::Volume.view(12.0, Color::WHITE), text("Voice").size(11)]
                        .spacing(4)
                        .align_y(Alignment::Center),
                )
                .on_press(Message::NewChannelKindSelected(ChannelKind::Voice))
                .style(surface_button(p, self.new_channel_kind == ChannelKind::Voice))
                .padding([5, 9]),
            ]
            .spacing(6);

            let form = container(
                column![
                    text("Create Channel").size(12).color(p.text_secondary),
                    text_input("channel-name", &self.new_channel_name)
                        .on_input(Message::NewChannelNameChanged)
                        .on_submit(Message::CreateChannelSubmit)
                        .size(13)
                        .padding(7)
                        .style(themed_input(p)),
                    kind_row,
                    button(text("Create").size(12))
                        .on_press(Message::CreateChannelSubmit)
                        .style(primary_button(p))
                        .padding([6, 12]),
                ]
                .spacing(8),
            )
            .padding(10)
            .style(panel_style(p.bg_surface, Some(p.border), p.radius));

            list = list.push(form);
        }

        // TEXT CHANNELS
        list = list.push(
            container(text("TEXT CHANNELS").size(10).color(p.text_muted)).padding([4, 6]),
        );
        for ch in self.channels.iter().filter(|c| c.kind == ChannelKind::Text) {
            let active =
                self.screen == ActiveScreen::Chat && self.active_channel_id.as_ref() == Some(&ch.id);
            let unread = self.unread_channels.contains(&ch.id);
            let icon_col = if active || unread {
                p.text_primary
            } else {
                p.text_muted
            };

            let mut ch_row = row![
                Icon::Hash.view(15.0, icon_col),
                text(&ch.name)
                    .size(14)
                    .color(if active || unread {
                        p.text_primary
                    } else {
                        p.text_secondary
                    }),
                horizontal_space(),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if unread {
                ch_row = ch_row.push(
                    container(text(""))
                        .width(Length::Fixed(7.0))
                        .height(Length::Fixed(7.0))
                        .style(pill_badge_style(p.accent)),
                );
            }

            let btn = button(ch_row)
                .width(Length::Fill)
                .padding([7, 10])
                .on_press(Message::SelectChannel(ch.id.clone()))
                .style(ghost_button(p, active));
            list = list.push(btn);
        }

        // VOICE & SCREEN SHARE CHANNELS + live nested participant list!
        list = list.push(
            container(text("VOICE CHANNELS").size(10).color(p.text_muted)).padding(Padding {
                top: 14.0,
                right: 6.0,
                bottom: 4.0,
                left: 6.0,
            }),
        );
        for ch in self.channels.iter().filter(|c| c.kind == ChannelKind::Voice) {
            let connected = self.active_voice_channel.as_ref() == Some(&ch.id);
            let viewing_stage = connected && self.screen == ActiveScreen::VoiceStage;
            let btn = button(
                row![
                    Icon::Volume.view(
                        15.0,
                        if connected {
                            p.status_online
                        } else {
                            p.text_muted
                        },
                    ),
                    text(&ch.name)
                        .size(14)
                        .color(if connected {
                            p.text_primary
                        } else {
                            p.text_secondary
                        }),
                    horizontal_space(),
                    if connected {
                        text("OPEN").size(10).color(p.status_online)
                    } else {
                        text("").size(10)
                    },
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([7, 10])
            .on_press(if connected {
                Message::OpenVoiceStage
            } else {
                Message::JoinVoiceChannel(ch.id.clone())
            })
            .style(ghost_button(p, viewing_stage));
            list = list.push(btn);

            // Render every participant currently in this voice channel right underneath it!
            if connected {
                list = list.push(self.view_sidebar_voice_member(
                    self.identity.user_id(),
                    self.self_speaking,
                    self.self_muted,
                    self.self_deafened,
                    self.is_sharing_screen,
                    p,
                ));
            }
            for part in self.voice_participants.values() {
                if part.channel_id.as_ref() == Some(&ch.id) {
                    let speaking = self.speaking_peers.contains(&part.user_id);
                    list = list.push(self.view_sidebar_voice_member(
                        part.user_id,
                        speaking,
                        part.muted,
                        part.deafened,
                        part.sharing_screen,
                        p,
                    ));
                }
            }
        }

        let mut sidebar_col = column![
            header,
            container(text(""))
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .style(divider_style(p.border)),
            scrollable(list).height(Length::Fill),
        ];

        // Connected Voice Quick Control Bar
        if self.active_voice_channel.is_some() {
            let vc_name = self
                .active_voice_channel
                .as_ref()
                .and_then(|cid| self.channels.iter().find(|c| &c.id == cid))
                .map(|c| c.name.as_str())
                .unwrap_or("Voice");

            let voice_bar = container(
                column![
                    row![
                        button(
                            column![
                                text("Voice Connected").size(12).color(p.status_online),
                                text(format!("{vc_name} • Opus QUIC"))
                                    .size(11)
                                    .color(p.text_muted),
                            ]
                            .spacing(1),
                        )
                        .on_press(Message::OpenVoiceStage)
                        .style(ghost_button(p, false))
                        .padding([2, 4]),
                        horizontal_space(),
                        button(
                            if self.is_sharing_screen {
                                Icon::MonitorOff.view(16.0, p.status_online)
                            } else {
                                Icon::Monitor.view(16.0, p.text_secondary)
                            },
                        )
                        .on_press(if self.is_sharing_screen {
                            Message::StopScreenShare
                        } else {
                            Message::OpenSharePicker
                        })
                        .style(ghost_button(p, self.is_sharing_screen))
                        .padding([6, 7]),
                        button(Icon::PhoneOff.view(16.0, p.danger))
                            .on_press(Message::LeaveVoiceChannel)
                            .style(icon_danger_toggle(p, true))
                            .padding([6, 7]),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(4),
                ],
            )
            .padding([8, 10])
            .width(Length::Fill)
            .style(panel_style(p.bg_surface, Some(p.border), 0.0));
            sidebar_col = sidebar_col.push(voice_bar);
        }

        // User Profile Dock
        let status_color = presence_color(self.profile_draft.presence, p);
        let status_subtitle = if !self.profile_draft.custom_status_text.trim().is_empty() {
            format!(
                "{} {}",
                self.profile_draft.custom_status_emoji, self.profile_draft.custom_status_text
            )
        } else {
            self.profile_draft.presence.label().to_string()
        };

        let my_avatar = self.view_avatar(
            self.identity.user_id(),
            self.profile_draft.avatar_blob.as_ref(),
            34.0,
            self.self_speaking,
            p,
        );

        let dock_name = truncate_label(&self.profile_draft.display_name, 10);
        let dock_status = truncate_label(&status_subtitle, 11);

        let dock = container(
            row![
                button(
                    row![
                        my_avatar,
                        column![
                            text(dock_name)
                                .size(13)
                                .color(p.text_primary)
                                .wrapping(text::Wrapping::None),
                            row![
                                container(text(""))
                                    .width(Length::Fixed(7.0))
                                    .height(Length::Fixed(7.0))
                                    .style(pill_badge_style(status_color)),
                                text(dock_status)
                                    .size(11)
                                    .color(p.text_muted)
                                    .wrapping(text::Wrapping::None),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        ]
                        .spacing(2),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([3, 3])
                .on_press(Message::OpenOverlay(ActiveOverlay::ProfilePopout(
                    self.identity.user_id(),
                )))
                .style(ghost_button(p, false)),
                button(if self.self_muted {
                    Icon::MicOff.view(15.0, p.danger)
                } else {
                    Icon::Mic.view(15.0, p.text_secondary)
                })
                .on_press(Message::ToggleSelfMute)
                .style(icon_danger_toggle(p, self.self_muted))
                .padding([5, 5]),
                button(if self.self_deafened {
                    Icon::HeadphonesOff.view(15.0, p.danger)
                } else {
                    Icon::Headphones.view(15.0, p.text_secondary)
                })
                .on_press(Message::ToggleSelfDeafen)
                .style(icon_danger_toggle(p, self.self_deafened))
                .padding([5, 5]),
                button(Icon::Settings.view(15.0, p.text_secondary))
                    .on_press(Message::OpenSettings(SettingsTab::Appearance))
                    .style(ghost_button(p, false))
                    .padding([5, 5]),
            ]
            .align_y(Alignment::Center)
            .spacing(2),
        )
        .padding([8, 8])
        .width(Length::Fill)
        .style(panel_style(p.bg_rail, None, 0.0));

        sidebar_col = sidebar_col.push(dock);

        container(sidebar_col)
            .width(self.active_theme.layout.sidebar_width.clamp(220.0, 310.0))
            .height(Length::Fill)
            .style(panel_style(p.bg_sidebar, None, 0.0))
            .into()
    }

    fn view_sidebar_voice_member(
        &self,
        user_id: UserId,
        speaking: bool,
        muted: bool,
        deafened: bool,
        sharing: bool,
        p: Palette,
    ) -> Element<'_, Message> {
        let avatar_blob = self
            .profiles
            .get(&user_id)
            .and_then(|pr| pr.avatar_blob.as_ref());
        let mut r = row![
            self.view_avatar(user_id, avatar_blob, 22.0, speaking, p),
            text(self.display_name_for(user_id))
                .size(12)
                .color(if speaking {
                    p.text_primary
                } else {
                    p.text_secondary
                }),
            horizontal_space(),
        ]
        .spacing(7)
        .align_y(Alignment::Center);

        if sharing {
            r = r.push(
                container(text("LIVE").size(9).color(Color::WHITE))
                    .padding([2, 5])
                    .style(pill_badge_style(p.danger)),
            );
        }
        if deafened {
            r = r.push(Icon::HeadphonesOff.view(12.0, p.danger));
        } else if muted {
            r = r.push(Icon::MicOff.view(12.0, p.danger));
        }

        container(r)
            .padding(Padding {
                top: 3.0,
                right: 8.0,
                bottom: 3.0,
                left: 26.0,
            })
            .width(Length::Fill)
            .into()
    }

    fn view_chat_area(&self, p: Palette) -> Element<'_, Message> {
        let ch_name = self
            .active_channel()
            .map(|c| c.name.as_str())
            .unwrap_or("Select a channel");
        let ch_topic = self
            .active_channel()
            .map(|c| c.topic.as_str())
            .unwrap_or("");

        let top_bar = container(
            row![
                Icon::Hash.view(18.0, p.text_muted),
                text(ch_name).size(15).color(p.text_primary),
                if !ch_topic.is_empty() {
                    text(format!("  •  {ch_topic}")).size(12).color(p.text_muted)
                } else {
                    text("").size(12)
                },
                horizontal_space(),
                container(
                    row![
                        container(text(""))
                            .width(Length::Fixed(7.0))
                            .height(Length::Fixed(7.0))
                            .style(pill_badge_style(if self.is_online {
                                p.status_online
                            } else {
                                p.status_idle
                            })),
                        text(&self.net_status).size(11).color(p.text_secondary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([5, 10])
                .style(panel_style(p.bg_surface, Some(p.border), 999.0)),
                text_input("Search (FTS5)...", &self.search_query)
                    .on_input(Message::SearchQueryChanged)
                    .width(175)
                    .size(12)
                    .padding([6, 10])
                    .style(themed_input(p)),
                button(Icon::Users.view(
                    16.0,
                    if self.config.general.show_member_list {
                        p.text_primary
                    } else {
                        p.text_muted
                    },
                ))
                .on_press(Message::ToggleMemberList)
                .style(ghost_button(p, self.config.general.show_member_list))
                .padding([6, 8]),
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        )
        .height(Length::Fixed(54.0))
        .center_y(Length::Fixed(54.0))
        .padding([0, 18])
        .width(Length::Fill)
        .style(panel_style(p.bg_chat, None, 0.0));

        let is_searching = !self.search_query.trim().is_empty();
        let display_list: &[ChatMessage] = if is_searching {
            &self.search_results
        } else {
            &self.messages
        };

        let mut feed = Column::new().spacing(2).padding([12, 18]);

        if is_searching {
            feed = feed.push(
                container(
                    row![
                        Icon::Search.view(14.0, p.accent),
                        text(format!(
                            "Search results for \"{}\" ({} match(es))",
                            self.search_query,
                            self.search_results.len()
                        ))
                        .size(12)
                        .color(p.text_primary),
                        horizontal_space(),
                        button(text("Clear").size(11))
                            .on_press(Message::ClearSearch)
                            .style(ghost_button(p, false))
                            .padding([3, 8]),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([8, 12])
                .width(Length::Fill)
                .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
            );
        }

        if display_list.is_empty() {
            feed = feed.push(
                container(
                    column![
                        text(if is_searching {
                            "No matching messages"
                        } else {
                            "Welcome to the start of the channel"
                        })
                        .size(17)
                        .color(p.text_primary),
                        text(if is_searching {
                            "Try a different keyword."
                        } else {
                            "Messages, files, and reactions sync encrypted directly between peers."
                        })
                        .size(13)
                        .color(p.text_muted),
                    ]
                    .spacing(4),
                )
                .padding([28, 8]),
            );
        } else {
            for (idx, msg) in display_list.iter().enumerate() {
                // Seamless Discord-style grouping: collapse header if same author within 5 mins & no reply!
                let grouped = if idx > 0 && msg.reply_to.is_none() && !is_searching {
                    let prev = &display_list[idx - 1];
                    prev.author_id == msg.author_id
                        && (msg.created_at_ms - prev.created_at_ms).abs() < 300_000
                } else {
                    false
                };
                feed = feed.push(self.view_message_row(msg, grouped, p));
            }
        }

        // Composer section
        let mut composer_area = Column::new().spacing(6).padding([8, 18]);

        // Live typing indicator bar
        if let Some(ref cid) = self.active_channel_id {
            let typers: Vec<String> = self
                .typing_peers
                .iter()
                .filter(|((c, _), _)| c == cid)
                .map(|((_, uid), _)| self.display_name_for(*uid))
                .collect();
            if !typers.is_empty() {
                let label = if typers.len() == 1 {
                    format!("{} is typing...", typers[0])
                } else {
                    format!("{} are typing...", typers.join(", "))
                };
                composer_area = composer_area.push(
                    text(label).size(11).color(p.text_muted),
                );
            }
        }

        // Emoji Picker Popover
        if self.emoji_picker_target.is_some() {
            let mut grid = Column::new().spacing(4);
            for chunk in QUICK_EMOJIS.chunks(8) {
                let mut r = Row::new().spacing(4);
                for &em in chunk {
                    r = r.push(
                        button(text(em).size(16))
                            .on_press(Message::InsertComposerEmoji(em.into()))
                            .style(ghost_button(p, false))
                            .padding([4, 7]),
                    );
                }
                grid = grid.push(r);
            }
            composer_area = composer_area.push(
                container(
                    column![
                        row![
                            text("Pick an Emoji").size(12).color(p.text_secondary),
                            horizontal_space(),
                            button(Icon::Close.view(13.0, p.text_muted))
                                .on_press(Message::ToggleEmojiPicker(None))
                                .style(ghost_button(p, false))
                                .padding([2, 4]),
                        ]
                        .align_y(Alignment::Center),
                        grid,
                    ]
                    .spacing(6),
                )
                .padding(10)
                .style(elevated_card_style(p.bg_surface, p.border, p.radius)),
            );
        }

        if let Some(ref reply_id) = self.replying_to {
            let preview = self
                .messages
                .iter()
                .find(|m| &m.id == reply_id)
                .map(|m| {
                    format!(
                        "Replying to {}: {}",
                        self.display_name_for(m.author_id),
                        m.content
                    )
                })
                .unwrap_or_else(|| "Replying to message...".into());
            composer_area = composer_area.push(
                container(
                    row![
                        Icon::Reply.view(13.0, p.accent),
                        text(preview).size(12).color(p.text_secondary),
                        horizontal_space(),
                        button(Icon::Close.view(13.0, p.text_muted))
                            .on_press(Message::CancelReply)
                            .style(ghost_button(p, false))
                            .padding([2, 5]),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .width(Length::Fill)
                .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
            );
        }

        if self.editing_message_id.is_some() {
            composer_area = composer_area.push(
                container(
                    row![
                        Icon::Edit.view(13.0, p.accent),
                        text("Editing message — press Enter to save or Esc to cancel")
                            .size(12)
                            .color(p.accent),
                        horizontal_space(),
                        button(text("Cancel").size(11))
                            .on_press(Message::CancelEdit)
                            .style(ghost_button(p, false))
                            .padding([2, 7]),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .width(Length::Fill)
                .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
            );
        }

        if !self.pending_attachments.is_empty() {
            let mut att_row = Row::new().spacing(8);
            for (idx, att) in self.pending_attachments.iter().enumerate() {
                att_row = att_row.push(
                    container(
                        row![
                            Icon::Paperclip.view(13.0, p.accent),
                            text(format!(
                                "{} ({:.1} KB)",
                                att.filename,
                                att.size_bytes as f64 / 1024.0
                            ))
                            .size(11)
                            .color(p.text_primary),
                            button(Icon::Close.view(12.0, p.text_muted))
                                .on_press(Message::RemovePendingAttachment(idx))
                                .style(ghost_button(p, false))
                                .padding([2, 4]),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([5, 9])
                    .style(panel_style(p.bg_surface, Some(p.border), p.radius)),
                );
            }
            composer_area = composer_area.push(att_row);
        }

        let placeholder = format!("Message #{ch_name}...");
        let composer_pill = container(
            row![
                button(Icon::Paperclip.view(17.0, p.text_secondary))
                    .on_press(Message::PickAttachment)
                    .style(ghost_button(p, false))
                    .padding([7, 9]),
                text_input(&placeholder, &self.composer_text)
                    .on_input(Message::ComposerChanged)
                    .on_submit(Message::SendMessage)
                    .size(self.active_theme.typography.base_size)
                    .padding([9, 6])
                    .width(Length::Fill)
                    .style(transparent_input(p)),
                button(Icon::Smile.view(17.0, p.text_secondary))
                    .on_press(Message::ToggleEmojiPicker(None))
                    .style(ghost_button(p, self.emoji_picker_target == Some(None)))
                    .padding([7, 9]),
                button(Icon::Send.view(16.0, Color::WHITE))
                    .on_press(Message::SendMessage)
                    .style(primary_button(p))
                    .padding([8, 12]),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 8])
        .width(Length::Fill)
        .style(panel_style(p.bg_surface, Some(p.border), p.radius + 2.0));

        composer_area = composer_area.push(composer_pill);

        container(
            column![
                top_bar,
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(1.0))
                    .style(divider_style(p.border)),
                scrollable(feed).height(Length::Fill),
                composer_area,
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(panel_style(p.bg_chat, None, 0.0))
        .into()
    }

    fn view_message_row<'a>(
        &'a self,
        msg: &'a ChatMessage,
        grouped: bool,
        p: Palette,
    ) -> Element<'a, Message> {
        let author_name = self.display_name_for(msg.author_id);
        let is_mine = msg.author_id == self.identity.user_id();
        let is_owner = self
            .active_space()
            .map_or(false, |s| s.owner_id == msg.author_id);
        let time_str = Local
            .timestamp_millis_opt(msg.created_at_ms)
            .single()
            .map(|dt| dt.format("%H:%M").to_string())
            .unwrap_or_default();
        let edited_tag = if msg.edited_at_ms.is_some() {
            " (edited)"
        } else {
            ""
        };
        let avatar_blob = self
            .profiles
            .get(&msg.author_id)
            .and_then(|pr| pr.avatar_blob.as_ref());

        let mut content_col = Column::new().spacing(4).width(Length::Fill);

        if let Some(ref reply_id) = msg.reply_to {
            let reply_snippet = self
                .messages
                .iter()
                .find(|m| &m.id == reply_id)
                .map(|m| {
                    format!(
                        "{}: {}",
                        self.display_name_for(m.author_id),
                        m.content.chars().take(72).collect::<String>()
                    )
                })
                .unwrap_or_else(|| "Replied to earlier message".into());
            content_col = content_col.push(
                row![
                    Icon::Reply.view(12.0, p.text_muted),
                    text(reply_snippet).size(11).color(p.text_muted),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            );
        }

        // Action icons row (subtle right-aligned controls)
        let mut actions = row![
            button(Icon::Smile.view(13.0, p.text_muted))
                .on_press(Message::ToggleEmojiPicker(Some(msg.id.clone())))
                .style(ghost_button(p, false))
                .padding([3, 5]),
            button(Icon::Reply.view(13.0, p.text_muted))
                .on_press(Message::StartReply(msg.id.clone()))
                .style(ghost_button(p, false))
                .padding([3, 5]),
        ]
        .spacing(2);

        if is_mine {
            actions = actions
                .push(
                    button(Icon::Edit.view(13.0, p.text_muted))
                        .on_press(Message::StartEdit(msg.id.clone(), msg.content.clone()))
                        .style(ghost_button(p, false))
                        .padding([3, 5]),
                )
                .push(
                    button(Icon::Trash.view(13.0, p.danger))
                        .on_press(Message::DeleteMessage(msg.id.clone()))
                        .style(ghost_button(p, false))
                        .padding([3, 5]),
                );
        }

        let mut actions_opt = Some(actions);

        if !grouped {
            let mut name_row = Row::new().spacing(6).align_y(Alignment::Center);
            name_row = name_row.push(
                button(text(author_name).size(14).color(user_accent_color(msg.author_id)))
                    .on_press(Message::OpenOverlay(ActiveOverlay::ProfilePopout(
                        msg.author_id,
                    )))
                    .style(ghost_button(p, false))
                    .padding([0, 2]),
            );
            if is_owner {
                name_row = name_row.push(Icon::Crown.view(12.0, p.status_idle));
            }
            name_row = name_row
                .push(
                    text(format!("{time_str}{edited_tag}"))
                        .size(11)
                        .color(p.text_muted),
                )
                .push(horizontal_space());
            if let Some(act) = actions_opt.take() {
                name_row = name_row.push(act);
            }
            content_col = content_col.push(name_row);
        }

        // Rich Markdown body scaled to theme base font size!
        if !msg.content.is_empty() {
            let body_elem: Element<'a, Message> =
                if let Some(items) = self.markdown_cache.get(&msg.id) {
                    let md_settings = markdown::Settings::with_text_size(
                        self.active_theme.typography.base_size,
                        self.theme(),
                    );
                    markdown::view(items, md_settings)
                        .map(Message::MarkdownLinkClicked)
                        .into()
                } else {
                    text(&msg.content)
                        .size(self.active_theme.typography.base_size)
                        .color(p.text_primary)
                        .into()
                };
            if grouped {
                let mut r = row![body_elem, horizontal_space()]
                    .spacing(8)
                    .align_y(Alignment::Start);
                if let Some(act) = actions_opt.take() {
                    r = r.push(act);
                }
                content_col = content_col.push(r);
            } else {
                content_col = content_col.push(body_elem);
            }
        }

        // Inline image previews + P2P file attachment cards!
        if !msg.attachments.is_empty() {
            let mut att_col = Column::new().spacing(6);
            for att in &msg.attachments {
                if att.is_image() {
                    if let Some(handle) = self.image_cache.get(&att.hash) {
                        att_col = att_col.push(
                            button(
                                container(
                                    image(handle.clone())
                                        .width(Length::Fixed(340.0))
                                        .content_fit(ContentFit::Contain),
                                )
                                .style(panel_style(p.bg_surface, Some(p.border), p.radius))
                                .clip(true),
                            )
                            .padding(0)
                            .on_press(Message::OpenOverlay(ActiveOverlay::ImageLightbox {
                                hash: att.hash.clone(),
                                filename: att.filename.clone(),
                            }))
                            .style(ghost_button(p, false)),
                        );
                        continue;
                    }
                }
                let cached = self.blobs.exists(&att.hash);
                let label = if cached {
                    format!(
                        "{} ({:.1} KB • Ready)",
                        att.filename,
                        att.size_bytes as f64 / 1024.0
                    )
                } else {
                    format!(
                        "Download P2P: {} ({:.1} KB)",
                        att.filename,
                        att.size_bytes as f64 / 1024.0
                    )
                };
                att_col = att_col.push(
                    button(
                        row![
                            if cached {
                                Icon::Paperclip.view(14.0, p.accent)
                            } else {
                                Icon::Download.view(14.0, p.accent)
                            },
                            text(label).size(12),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::FetchAttachmentBlob(att.hash.clone()))
                    .style(surface_button(p, false))
                    .padding([6, 12]),
                );
            }
            content_col = content_col.push(att_col);
        }

        // Emoji reaction pills
        if !msg.reactions.is_empty() {
            let mut react_row = Row::new().spacing(6);
            let me = self.identity.user_id();
            for (emoji, users) in &msg.reactions {
                let reacted = users.contains(&me);
                react_row = react_row.push(
                    button(text(format!("{emoji} {}", users.len())).size(12))
                        .on_press(Message::ToggleReaction(msg.id.clone(), emoji.clone()))
                        .style(reaction_pill(p, reacted))
                        .padding([3, 9]),
                );
            }
            content_col = content_col.push(react_row);
        }

        let compact = self.active_theme.layout.density == MessageDensity::Compact;
        let left_gutter: Element<'a, Message> = if compact {
            container(
                text(if grouped {
                    String::new()
                } else {
                    time_str.clone()
                })
                .size(10)
                .color(p.text_muted),
            )
            .width(Length::Fixed(42.0))
            .into()
        } else if grouped {
            container(text("")).width(Length::Fixed(40.0)).into()
        } else {
            button(self.view_avatar(msg.author_id, avatar_blob, 38.0, false, p))
                .padding(0)
                .on_press(Message::OpenOverlay(ActiveOverlay::ProfilePopout(
                    msg.author_id,
                )))
                .style(ghost_button(p, false))
                .into()
        };

        let top_pad = if grouped || compact { 2.0 } else { 10.0 };
        container(
            row![left_gutter, content_col]
                .spacing(12)
                .align_y(Alignment::Start),
        )
        .padding(Padding {
            top: top_pad,
            right: 8.0,
            bottom: 2.0,
            left: 4.0,
        })
        .width(Length::Fill)
        .into()
    }

    // -----------------------------------------------------------------------
    // VOICE & SCREEN SHARE STAGE VIEW
    // -----------------------------------------------------------------------
    fn view_voice_stage(&self, p: Palette) -> Element<'_, Message> {
        let vc_name = self
            .active_voice_channel
            .as_ref()
            .and_then(|cid| self.channels.iter().find(|c| &c.id == cid))
            .map(|c| c.name.as_str())
            .unwrap_or("Voice Stage");

        let mut peer_list: Vec<VoiceParticipantState> = self
            .voice_participants
            .values()
            .filter(|vp| vp.channel_id == self.active_voice_channel)
            .cloned()
            .collect();
        peer_list.sort_by_key(|vp| vp.user_id);

        let top_bar = container(
            row![
                Icon::Volume.view(18.0, p.status_online),
                text(vc_name).size(16).color(p.text_primary),
                container(
                    text(format!("{} in call", peer_list.len() + 1))
                        .size(11)
                        .color(p.text_secondary),
                )
                .padding([3, 9])
                .style(panel_style(p.bg_surface, Some(p.border), 999.0)),
                horizontal_space(),
                button(
                    row![
                        Icon::Hash.view(13.0, p.text_primary),
                        text("Open Text Chat").size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::CloseSettings)
                .style(surface_button(p, false))
                .padding([6, 12]),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([12, 18])
        .width(Length::Fill)
        .style(panel_style(p.bg_rail, None, 0.0));

        let mut stage_col = Column::new().spacing(16).padding(18).width(Length::Fill);

        // Active live streams bar (switch between multiple simultaneous streams!)
        let active_streams: Vec<(UserId, String)> = peer_list
            .iter()
            .filter(|vp| vp.sharing_screen)
            .map(|vp| {
                (
                    vp.user_id,
                    vp.stream_title
                        .clone()
                        .unwrap_or_else(|| format!("{}'s Screen", self.display_name_for(vp.user_id))),
                )
            })
            .collect();

        if !active_streams.is_empty() {
            let mut strip = Row::new().spacing(8).align_y(Alignment::Center);
            strip = strip.push(text("ACTIVE STREAMS:").size(11).color(p.text_muted));
            for (uid, title) in &active_streams {
                let watching = self.watching_broadcaster == Some(*uid);
                strip = strip.push(
                    button(
                        row![
                            container(text("LIVE").size(9).color(Color::WHITE))
                                .padding([2, 5])
                                .style(pill_badge_style(p.danger)),
                            text(format!("{} — {}", self.display_name_for(*uid), title)).size(12),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .on_press(if watching {
                        Message::StopWatchingStream
                    } else {
                        Message::WatchRemoteStream(*uid)
                    })
                    .style(surface_button(p, watching))
                    .padding([6, 10]),
                );
            }
            stage_col = stage_col.push(strip);
        }

        // Live Screen Share Video Theater (either watching a friend or previewing our own Go Live!)
        if self.watching_broadcaster.is_some() || self.is_sharing_screen {
            let (title, stats_text, hop_badge) = if let Some(b_uid) = self.watching_broadcaster {
                let b_name = self.display_name_for(b_uid);
                let stats = self
                    .active_video_frame
                    .as_ref()
                    .map(|(_, f)| {
                        format!(
                            "{}×{} • {:.0} FPS • {} kbps",
                            f.width, f.height, f.fps_estimate, f.bitrate_kbps
                        )
                    })
                    .unwrap_or_else(|| "Waiting for H.264 keyframe...".into());
                let hop = if self.watching_hop_count >= 2 {
                    "2-Hop Peer Relay"
                } else {
                    "Direct P2P"
                };
                (format!("Watching {b_name}"), stats, hop.to_string())
            } else {
                let title = self
                    .my_stream_title
                    .clone()
                    .unwrap_or_else(|| "Your Screen Share".into());
                let stats = self
                    .active_video_frame
                    .as_ref()
                    .map(|(_, f)| {
                        format!(
                            "{}×{} • {:.0} FPS • {} kbps",
                            f.width, f.height, f.fps_estimate, f.bitrate_kbps
                        )
                    })
                    .unwrap_or_else(|| "Encoding H.264...".into());
                let relay_info = if self.my_stream_relay_active {
                    format!("{} Viewers (2-Hop Relay Tree)", self.my_stream_viewers)
                } else {
                    format!("{} Viewer(s) (Direct P2P)", self.my_stream_viewers)
                };
                (format!("Live: {title}"), stats, relay_info)
            };

            let video_area: Element<'_, Message> = if let Some((ref handle, _)) = self.active_video_frame {
                image(handle.clone())
                    .width(Length::Fill)
                    .height(if self.stream_fullscreen {
                        Length::Fill
                    } else {
                        Length::Fixed(420.0)
                    })
                    .content_fit(ContentFit::Contain)
                    .into()
            } else {
                container(
                    column![
                        Icon::Monitor.view(36.0, p.text_muted),
                        text("Connecting H.264 P2P video stream...")
                            .size(14)
                            .color(p.text_muted),
                    ]
                    .spacing(10)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .height(Length::Fixed(360.0))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into()
            };

            let stream_controls = row![
                container(text("LIVE").size(10).color(Color::WHITE))
                    .padding([3, 7])
                    .style(pill_badge_style(p.danger)),
                text(title).size(13).color(p.text_primary),
                container(text(stats_text).size(11).color(p.text_secondary))
                    .padding([3, 8])
                    .style(panel_style(p.bg_chat, Some(p.border), 999.0)),
                container(text(hop_badge).size(11).color(p.status_online))
                    .padding([3, 8])
                    .style(panel_style(p.bg_chat, Some(p.border), 999.0)),
                horizontal_space(),
                if self.watching_broadcaster.is_some() {
                    row![
                        Icon::Volume.view(14.0, p.text_secondary),
                        slider(0.0..=1.5, self.stream_volume, Message::StreamVolumeChanged)
                            .step(0.05_f32)
                            .width(90),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                } else {
                    row![]
                },
                button(if self.stream_fullscreen {
                    Icon::Minimize.view(15.0, p.text_primary)
                } else {
                    Icon::Maximize.view(15.0, p.text_primary)
                })
                .on_press(Message::ToggleStreamFullscreen)
                .style(surface_button(p, false))
                .padding([6, 8]),
                button(
                    text(if self.watching_broadcaster.is_some() {
                        "Stop Watching"
                    } else {
                        "Stop Sharing"
                    })
                    .size(12),
                )
                .on_press(if self.watching_broadcaster.is_some() {
                    Message::StopWatchingStream
                } else {
                    Message::StopScreenShare
                })
                .style(danger_button(p))
                .padding([6, 12]),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            let theater_card = container(
                column![video_area, container(stream_controls).padding([10, 12])].spacing(0),
            )
            .width(Length::Fill)
            .height(if self.stream_fullscreen {
                Length::Fill
            } else {
                Length::Shrink
            })
            .style(elevated_card_style(Color::from_rgb(0.03, 0.03, 0.05), p.border, p.radius + 2.0));

            stage_col = stage_col.push(theater_card);
        }

        // Participant Avatar Tiles with Live Speaking Rings & Per-User Volume Controls
        if !self.stream_fullscreen {
            let mut tiles = Row::new().spacing(14);
            // Self tile
            let my_tile = container(
                column![
                    self.view_avatar(
                        self.identity.user_id(),
                        self.profile_draft.avatar_blob.as_ref(),
                        68.0,
                        self.self_speaking,
                        p,
                    ),
                    text(&self.profile_draft.display_name)
                        .size(14)
                        .color(p.text_primary),
                    row![
                        if self.self_muted {
                            container(text("Muted").size(10).color(p.danger))
                                .padding([2, 7])
                                .style(panel_style(p.bg_chat, Some(p.danger), 999.0))
                        } else if self.self_speaking {
                            container(text("Speaking").size(10).color(p.status_online))
                                .padding([2, 7])
                                .style(panel_style(p.bg_chat, Some(p.status_online), 999.0))
                        } else {
                            container(text("You • Opus 48k").size(10).color(p.text_muted))
                                .padding([2, 7])
                                .style(panel_style(p.bg_chat, Some(p.border), 999.0))
                        }
                    ]
                    .spacing(6),
                ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .width(Length::Fixed(215.0))
            .padding(18)
            .center_x(Length::Fixed(215.0))
            .style(speaking_tile_style(p, self.self_speaking));
            tiles = tiles.push(my_tile);

            // Remote peer tiles
            for vp in &peer_list {
                let peer_uid = vp.user_id;
                let speaking = self.speaking_peers.contains(&peer_uid);
                let peer_vol = self.voice_engine.get_peer_volume(peer_uid);
                let peer_muted = self.voice_engine.is_peer_muted(peer_uid);
                let avatar_blob = self
                    .profiles
                    .get(&peer_uid)
                    .and_then(|pr| pr.avatar_blob.as_ref());

                let mut tile_col = column![
                    self.view_avatar(peer_uid, avatar_blob, 68.0, speaking, p),
                    text(self.display_name_for(peer_uid))
                        .size(14)
                        .color(p.text_primary),
                    row![
                        button(if peer_muted {
                            Icon::MicOff.view(13.0, p.danger)
                        } else {
                            Icon::Volume.view(13.0, p.text_secondary)
                        })
                        .on_press(Message::TogglePeerMute(peer_uid))
                        .style(icon_danger_toggle(p, peer_muted))
                        .padding([4, 6]),
                        slider(0.0..=2.0, peer_vol, move |v| {
                            Message::SetPeerVolume(peer_uid, v)
                        })
                        .step(0.05_f32)
                        .width(105),
                        text(format!("{:.0}%", peer_vol * 100.0))
                            .size(10)
                            .color(p.text_muted),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                ]
                .spacing(10)
                .align_x(Alignment::Center);

                if vp.sharing_screen {
                    let watching = self.watching_broadcaster == Some(peer_uid);
                    tile_col = tile_col.push(
                        button(
                            row![
                                Icon::Eye.view(13.0, Color::WHITE),
                                text(if watching {
                                    "Watching"
                                } else {
                                    "Watch Stream"
                                })
                                .size(11),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        )
                        .on_press(if watching {
                            Message::StopWatchingStream
                        } else {
                            Message::WatchRemoteStream(peer_uid)
                        })
                        .style(toned_button(
                            p,
                            if watching {
                                ButtonTone::Success
                            } else {
                                ButtonTone::Primary
                            },
                        ))
                        .padding([6, 12]),
                    );
                }

                let tile = container(tile_col)
                    .width(Length::Fixed(225.0))
                    .padding(16)
                    .center_x(Length::Fixed(225.0))
                    .style(speaking_tile_style(p, speaking));
                tiles = tiles.push(tile);
            }

            stage_col = stage_col.push(scrollable(tiles).direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::default(),
            )));
        }

        // Bottom Floating Call Control Dock
        let call_dock = container(
            row![
                button(
                    row![
                        if self.self_muted {
                            Icon::MicOff.view(18.0, Color::WHITE)
                        } else {
                            Icon::Mic.view(18.0, p.text_primary)
                        },
                        text(if self.self_muted { "Unmute" } else { "Mute" }).size(13),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::ToggleSelfMute)
                .style(toned_button(
                    p,
                    if self.self_muted {
                        ButtonTone::Danger
                    } else {
                        ButtonTone::Surface
                    },
                ))
                .padding([10, 16]),
                button(
                    row![
                        if self.self_deafened {
                            Icon::HeadphonesOff.view(18.0, Color::WHITE)
                        } else {
                            Icon::Headphones.view(18.0, p.text_primary)
                        },
                        text(if self.self_deafened {
                            "Undeafen"
                        } else {
                            "Deafen"
                        })
                        .size(13),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::ToggleSelfDeafen)
                .style(toned_button(
                    p,
                    if self.self_deafened {
                        ButtonTone::Danger
                    } else {
                        ButtonTone::Surface
                    },
                ))
                .padding([10, 16]),
                button(
                    row![
                        if self.is_sharing_screen {
                            Icon::MonitorOff.view(18.0, Color::WHITE)
                        } else {
                            Icon::Monitor.view(18.0, Color::WHITE)
                        },
                        text(if self.is_sharing_screen {
                            "Stop Sharing"
                        } else {
                            "Go Live / Share Screen"
                        })
                        .size(13),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .on_press(if self.is_sharing_screen {
                    Message::StopScreenShare
                } else {
                    Message::OpenSharePicker
                })
                .style(toned_button(
                    p,
                    if self.is_sharing_screen {
                        ButtonTone::Success
                    } else {
                        ButtonTone::Primary
                    },
                ))
                .padding([10, 18]),
                button(
                    row![
                        Icon::PhoneOff.view(18.0, Color::WHITE),
                        text("Disconnect").size(13),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::LeaveVoiceChannel)
                .style(danger_button(p))
                .padding([10, 18]),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding([14, 18])
        .width(Length::Fill)
        .center_x(Length::Fill)
        .style(panel_style(p.bg_rail, None, 0.0));

        container(
            column![
                top_bar,
                scrollable(stage_col).height(Length::Fill),
                call_dock,
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(panel_style(p.bg_chat, None, 0.0))
        .into()
    }

    // -----------------------------------------------------------------------
    // RIGHT MEMBER LIST
    // -----------------------------------------------------------------------
    fn view_member_list(&self, p: Palette) -> Element<'_, Message> {
        let header = container(
            row![
                Icon::Users.view(15.0, p.text_muted),
                text(format!("Members • {}", self.members.len()))
                    .size(13)
                    .color(p.text_secondary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(54.0))
        .center_y(Length::Fixed(54.0))
        .padding([0, 14])
        .width(Length::Fill)
        .style(panel_style(p.bg_sidebar, None, 0.0));

        let mut col = Column::new().spacing(4).padding([10, 10]);

        for role_group in [Role::Owner, Role::Admin, Role::Member] {
            let group_members: Vec<_> = self
                .members
                .iter()
                .filter(|m| m.role == role_group)
                .collect();
            if group_members.is_empty() {
                continue;
            }
            col = col.push(
                container(
                    text(format!(
                        "{} — {}",
                        role_group.label().to_uppercase(),
                        group_members.len()
                    ))
                    .size(10)
                    .color(p.text_muted),
                )
                .padding(Padding {
                    top: 10.0,
                    right: 6.0,
                    bottom: 4.0,
                    left: 6.0,
                }),
            );
            for member in group_members {
                let profile = self.profiles.get(&member.user_id);
                let name = self.display_name_for(member.user_id);
                let presence = profile
                    .map(|pr| pr.presence)
                    .unwrap_or(PresenceStatus::Offline);
                let custom_status = profile
                    .map(|pr| pr.custom_status_text.as_str())
                    .unwrap_or("");
                let avatar_blob = profile.and_then(|pr| pr.avatar_blob.as_ref());
                let dot = presence_color(presence, p);

                let btn = button(
                    row![
                        self.view_avatar(member.user_id, avatar_blob, 32.0, false, p),
                        column![
                            row![
                                text(name).size(13).color(p.text_primary),
                                container(text(""))
                                    .width(Length::Fixed(7.0))
                                    .height(Length::Fixed(7.0))
                                    .style(pill_badge_style(dot)),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                            if !custom_status.is_empty() {
                                text(custom_status).size(11).color(p.text_muted)
                            } else {
                                text(presence.label()).size(11).color(p.text_muted)
                            }
                        ]
                        .spacing(1),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([6, 8])
                .on_press(Message::OpenOverlay(ActiveOverlay::ProfilePopout(
                    member.user_id,
                )))
                .style(ghost_button(p, false));

                col = col.push(btn);
            }
        }

        container(
            column![
                header,
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(1.0))
                    .style(divider_style(p.border)),
                scrollable(col).height(Length::Fill),
            ]
            .height(Length::Fill),
        )
        .width(self.active_theme.layout.member_list_width.clamp(200.0, 290.0))
        .height(Length::Fill)
        .style(panel_style(p.bg_sidebar, None, 0.0))
        .into()
    }

    // -----------------------------------------------------------------------
    // POLISHED OVERLAYS & MODALS
    // -----------------------------------------------------------------------
    fn view_overlay<'a>(&'a self, ov: &'a ActiveOverlay, p: Palette) -> Element<'a, Message> {
        let card: Element<'a, Message> = match ov {
            ActiveOverlay::SpaceModal(tab) => self.view_space_modal(*tab, p),
            ActiveOverlay::SharePicker(tab) => self.view_share_picker_modal(*tab, p),
            ActiveOverlay::SpaceSettings => self.view_space_settings_modal(p),
            ActiveOverlay::QuickSwitcher => self.view_quick_switcher_modal(p),
            ActiveOverlay::ProfilePopout(uid) => self.view_profile_popout(*uid, p),
            ActiveOverlay::ImageLightbox { hash, filename } => {
                self.view_image_lightbox(hash, filename, p)
            }
        };

        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(panel_style(Color::from_rgba(0.03, 0.03, 0.05, 0.96), None, 0.0))
            .into()
    }

    fn view_space_modal(&self, tab: SpaceModalTab, p: Palette) -> Element<'_, Message> {
        let tabs = row![
            button(text("Create Space").size(13))
                .on_press(Message::OpenOverlay(ActiveOverlay::SpaceModal(
                    SpaceModalTab::CreateSpace
                )))
                .style(surface_button(p, tab == SpaceModalTab::CreateSpace))
                .padding([8, 13]),
            button(text("Join Invite").size(13))
                .on_press(Message::OpenOverlay(ActiveOverlay::SpaceModal(
                    SpaceModalTab::JoinInvite
                )))
                .style(surface_button(p, tab == SpaceModalTab::JoinInvite))
                .padding([8, 13]),
            button(text("1:1 Direct Message").size(13))
                .on_press(Message::OpenOverlay(ActiveOverlay::SpaceModal(
                    SpaceModalTab::AddFriendDm
                )))
                .style(surface_button(p, tab == SpaceModalTab::AddFriendDm))
                .padding([8, 13]),
            horizontal_space(),
            button(Icon::Close.view(16.0, p.text_secondary))
                .on_press(Message::CloseOverlay)
                .style(ghost_button(p, false))
                .padding([6, 8]),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let content: Element<'_, Message> = match tab {
            SpaceModalTab::CreateSpace => column![
                text("Create a Serverless Space").size(20).color(p.text_primary),
                text("Zero hosted infrastructure — end-to-end encrypted P2P over Iroh QUIC.")
                    .size(13)
                    .color(p.text_secondary),
                text_input("Space name (e.g. Late Night Crew)", &self.new_space_name)
                    .on_input(Message::NewSpaceNameChanged)
                    .on_submit(Message::CreateSpaceSubmit)
                    .padding(11)
                    .style(themed_input(p)),
                text_input("Optional description...", &self.new_space_desc)
                    .on_input(Message::NewSpaceDescChanged)
                    .padding(11)
                    .style(themed_input(p)),
                button(text("Create Space").size(14))
                    .on_press(Message::CreateSpaceSubmit)
                    .style(primary_button(p))
                    .padding([10, 20]),
            ]
            .spacing(12)
            .into(),
            SpaceModalTab::JoinInvite => column![
                text("Join Space via Ticket").size(20).color(p.text_primary),
                text("Paste a chudcord://invite/... link shared by a friend.")
                    .size(13)
                    .color(p.text_secondary),
                text_input("chudcord://invite/...", &self.invite_input)
                    .on_input(Message::InviteInputChanged)
                    .on_submit(Message::JoinInviteSubmit)
                    .padding(11)
                    .style(themed_input(p)),
                button(text("Join Space & Sync History").size(14))
                    .on_press(Message::JoinInviteSubmit)
                    .style(primary_button(p))
                    .padding([10, 20]),
            ]
            .spacing(12)
            .into(),
            SpaceModalTab::AddFriendDm => column![
                text("Encrypted 1:1 Direct Message").size(20).color(p.text_primary),
                text("Exchange chudcord://user/... codes for direct X25519 encrypted chat.")
                    .size(13)
                    .color(p.text_secondary),
                button(
                    row![
                        Icon::Copy.view(14.0, p.text_primary),
                        text("Copy My Friend Code").size(13),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::CopyMyFriendCode)
                .style(surface_button(p, false))
                .padding([8, 14]),
                text_input("Paste friend's chudcord://user/...", &self.friend_ticket_input)
                    .on_input(Message::FriendTicketInputChanged)
                    .on_submit(Message::AddFriendDmSubmit)
                    .padding(11)
                    .style(themed_input(p)),
                button(text("Open Encrypted DM").size(14))
                    .on_press(Message::AddFriendDmSubmit)
                    .style(primary_button(p))
                    .padding([10, 20]),
            ]
            .spacing(12)
            .into(),
        };

        container(column![tabs, content].spacing(18))
            .padding(26)
            .width(600)
            .style(elevated_card_style(p.bg_surface, p.border, p.radius + 4.0))
            .into()
    }

    fn view_share_picker_modal(&self, tab: SharePickerTab, p: Palette) -> Element<'_, Message> {
        let filtered: Vec<&CapturedThumbnail> = self
            .share_sources
            .iter()
            .filter(|s| match tab {
                SharePickerTab::Screens => s.info.is_monitor,
                SharePickerTab::Windows => !s.info.is_monitor,
            })
            .collect();

        let mut grid = Column::new().spacing(10);
        if filtered.is_empty() {
            grid = grid.push(
                text("Capturing live previews of your screens & windows...")
                    .size(13)
                    .color(p.text_muted),
            );
        } else {
            for pair in filtered.chunks(2) {
                let mut r = Row::new().spacing(12);
                for src in pair {
                    let selected = self.selected_share_source.as_deref() == Some(&src.info.id);
                    let thumb: Element<'_, Message> =
                        if let Some(handle) = self.share_thumbnails.get(&src.info.id) {
                            image(handle.clone())
                                .width(Length::Fixed(290.0))
                                .height(Length::Fixed(162.0))
                                .content_fit(ContentFit::Cover)
                                .into()
                        } else {
                            container(text("Preview")).height(162).into()
                        };
                    let card = button(
                        column![
                            container(thumb).clip(true),
                            text(&src.info.title).size(12).color(p.text_primary),
                            text(&src.info.app_name).size(10).color(p.text_muted),
                        ]
                        .spacing(6),
                    )
                    .width(Length::Fixed(310.0))
                    .padding(10)
                    .on_press(Message::SelectShareSource(src.info.id.clone()))
                    .style(surface_button(p, selected));
                    r = r.push(card);
                }
                grid = grid.push(r);
            }
        }

        let v = &self.config.video;
        container(
            column![
                row![
                    Icon::Monitor.view(20.0, p.accent),
                    text("Go Live — Screen & Window Share").size(19).color(p.text_primary),
                    horizontal_space(),
                    button(Icon::Close.view(16.0, p.text_secondary))
                        .on_press(Message::CloseOverlay)
                        .style(ghost_button(p, false))
                        .padding([6, 8]),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                row![
                    button(text("Screens").size(13))
                        .on_press(Message::OpenOverlay(ActiveOverlay::SharePicker(
                            SharePickerTab::Screens
                        )))
                        .style(surface_button(p, tab == SharePickerTab::Screens))
                        .padding([7, 16]),
                    button(text("Application Windows").size(13))
                        .on_press(Message::OpenOverlay(ActiveOverlay::SharePicker(
                            SharePickerTab::Windows
                        )))
                        .style(surface_button(p, tab == SharePickerTab::Windows))
                        .padding([7, 16]),
                ]
                .spacing(8),
                scrollable(grid).height(Length::Fixed(320.0)),
                row![
                    button(text("720p").size(12))
                        .on_press(Message::SelectVideoHeight(720))
                        .style(surface_button(p, v.preferred_height == 720))
                        .padding([6, 12]),
                    button(text("1080p").size(12))
                        .on_press(Message::SelectVideoHeight(1080))
                        .style(surface_button(p, v.preferred_height == 1080))
                        .padding([6, 12]),
                    button(text("30 FPS").size(12))
                        .on_press(Message::SelectVideoFps(30))
                        .style(surface_button(p, v.preferred_fps == 30))
                        .padding([6, 12]),
                    button(text("60 FPS").size(12))
                        .on_press(Message::SelectVideoFps(60))
                        .style(surface_button(p, v.preferred_fps == 60))
                        .padding([6, 12]),
                    horizontal_space(),
                    toggler(v.capture_system_audio)
                        .label("Share System Audio")
                        .on_toggle(Message::ToggleCaptureSystemAudio),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row![
                    text("H.264 P2P • Auto 2-hop peer relay for 4+ viewers")
                        .size(11)
                        .color(p.text_muted),
                    horizontal_space(),
                    button(text("Cancel").size(13))
                        .on_press(Message::CloseOverlay)
                        .style(ghost_button(p, false))
                        .padding([9, 16]),
                    button(
                        row![
                            Icon::Play.view(14.0, Color::WHITE),
                            text("Go Live").size(14),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::StartScreenShare)
                    .style(primary_button(p))
                    .padding([9, 20]),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        )
        .padding(24)
        .width(700)
        .style(elevated_card_style(p.bg_surface, p.border, p.radius + 4.0))
        .into()
    }

    fn view_space_settings_modal(&self, p: Palette) -> Element<'_, Message> {
        let my_role = self.my_role_in_active_space();
        let me = self.identity.user_id();

        let mut ch_list = Column::new().spacing(6);
        for ch in &self.channels {
            ch_list = ch_list.push(
                row![
                    if ch.kind == ChannelKind::Voice {
                        Icon::Volume.view(14.0, p.text_muted)
                    } else {
                        Icon::Hash.view(14.0, p.text_muted)
                    },
                    text(&ch.name).size(13).color(p.text_primary),
                    horizontal_space(),
                    button(Icon::Trash.view(13.0, p.danger))
                        .on_press(Message::DeleteChannel(ch.id.clone()))
                        .style(ghost_button(p, false))
                        .padding([4, 6]),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        let mut mem_list = Column::new().spacing(6);
        for m in &self.members {
            let mut r = row![
                text(self.display_name_for(m.user_id))
                    .size(13)
                    .color(p.text_primary),
                container(text(m.role.label()).size(10).color(p.text_secondary))
                    .padding([2, 7])
                    .style(panel_style(p.bg_chat, Some(p.border), 999.0)),
                horizontal_space(),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if m.user_id != me && my_role == Role::Owner && m.role != Role::Owner {
                let next_role = if m.role == Role::Admin {
                    Role::Member
                } else {
                    Role::Admin
                };
                r = r.push(
                    button(
                        text(if next_role == Role::Admin {
                            "Make Admin"
                        } else {
                            "Demote"
                        })
                        .size(11),
                    )
                    .on_press(Message::SetMemberRole(m.user_id, next_role))
                    .style(surface_button(p, false))
                    .padding([4, 8]),
                );
            }
            if m.user_id != me && my_role.can_kick(m.role) {
                r = r.push(
                    button(text("Kick + Rotate Key").size(11))
                        .on_press(Message::KickMember(m.user_id))
                        .style(danger_button(p))
                        .padding([4, 8]),
                );
            }
            mem_list = mem_list.push(r);
        }

        container(
            column![
                row![
                    Icon::Sliders.view(18.0, p.accent),
                    text("Space Settings & Moderation").size(19).color(p.text_primary),
                    horizontal_space(),
                    button(Icon::Close.view(16.0, p.text_secondary))
                        .on_press(Message::CloseOverlay)
                        .style(ghost_button(p, false))
                        .padding([6, 8]),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text_input("Space Name", &self.space_edit_name)
                    .on_input(Message::SpaceEditNameChanged)
                    .padding(9)
                    .style(themed_input(p)),
                text_input("Description", &self.space_edit_desc)
                    .on_input(Message::SpaceEditDescChanged)
                    .padding(9)
                    .style(themed_input(p)),
                row![
                    button(text("Upload Space Icon").size(12))
                        .on_press(Message::PickSpaceIcon)
                        .style(surface_button(p, false))
                        .padding([7, 12]),
                    horizontal_space(),
                    button(text("Save Space Info").size(13))
                        .on_press(Message::SaveSpaceSettings)
                        .style(primary_button(p))
                        .padding([8, 16]),
                ],
                text("CHANNELS").size(11).color(p.text_muted),
                scrollable(ch_list).height(Length::Fixed(110.0)),
                text("MEMBERS & KEY ROTATION").size(11).color(p.text_muted),
                scrollable(mem_list).height(Length::Fixed(140.0)),
            ]
            .spacing(12),
        )
        .padding(24)
        .width(620)
        .style(elevated_card_style(p.bg_surface, p.border, p.radius + 4.0))
        .into()
    }

    fn view_quick_switcher_modal(&self, p: Palette) -> Element<'_, Message> {
        let q = self.quick_switcher_query.trim().to_lowercase();
        let mut results = Column::new().spacing(4);

        for sp in &self.spaces {
            if q.is_empty() || sp.name.to_lowercase().contains(&q) {
                results = results.push(
                    button(
                        row![
                            if sp.is_dm {
                                Icon::MessageSquare.view(14.0, p.accent)
                            } else {
                                Icon::Users.view(14.0, p.accent)
                            },
                            text(&sp.name).size(13).color(p.text_primary),
                            horizontal_space(),
                            text(if sp.is_dm { "DM" } else { "Space" })
                                .size(11)
                                .color(p.text_muted),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 12])
                    .on_press(Message::SelectSpace(sp.id.clone()))
                    .style(ghost_button(p, false)),
                );
            }
        }

        for ch in &self.channels {
            if q.is_empty() || ch.name.to_lowercase().contains(&q) {
                results = results.push(
                    button(
                        row![
                            if ch.kind == ChannelKind::Voice {
                                Icon::Volume.view(14.0, p.status_online)
                            } else {
                                Icon::Hash.view(14.0, p.text_secondary)
                            },
                            text(&ch.name).size(13).color(p.text_primary),
                            horizontal_space(),
                            text(if ch.kind == ChannelKind::Voice {
                                "Voice Channel"
                            } else {
                                "Text Channel"
                            })
                            .size(11)
                            .color(p.text_muted),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 12])
                    .on_press(if ch.kind == ChannelKind::Voice {
                        Message::JoinVoiceChannel(ch.id.clone())
                    } else {
                        Message::SelectChannel(ch.id.clone())
                    })
                    .style(ghost_button(p, false)),
                );
            }
        }

        container(
            column![
                row![
                    Icon::Search.view(16.0, p.accent),
                    text("Quick Switcher (Ctrl+K)").size(15).color(p.text_primary),
                    horizontal_space(),
                    button(Icon::Close.view(15.0, p.text_muted))
                        .on_press(Message::CloseOverlay)
                        .style(ghost_button(p, false))
                        .padding([4, 6]),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text_input("Jump to Space, DM, or Channel...", &self.quick_switcher_query)
                    .on_input(Message::QuickSwitcherQueryChanged)
                    .padding(10)
                    .style(themed_input(p)),
                scrollable(results).height(Length::Fixed(280.0)),
            ]
            .spacing(12),
        )
        .padding(20)
        .width(520)
        .style(elevated_card_style(p.bg_surface, p.border, p.radius + 4.0))
        .into()
    }

    fn view_profile_popout(&self, user_id: UserId, p: Palette) -> Element<'_, Message> {
        let pr = self
            .profiles
            .get(&user_id)
            .cloned()
            .unwrap_or_else(|| chudcord_core::model::UserProfile::default_for(user_id));
        let avatar_ref = self
            .profiles
            .get(&user_id)
            .and_then(|existing| existing.avatar_blob.as_ref());
        let accent = hex_color(&pr.accent_primary, p.accent);
        let banner_bg = hex_color(&pr.banner_color, accent);
        let role = self
            .members
            .iter()
            .find(|m| m.user_id == user_id)
            .map(|m| m.role)
            .unwrap_or(Role::Member);

        let banner_elem: Element<'_, Message> = if let Some(ref b_hash) = pr.banner_blob {
            if let Some(handle) = self.image_cache.get(b_hash) {
                image(handle.clone())
                    .width(Length::Fill)
                    .height(Length::Fixed(110.0))
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(95.0))
                    .style(panel_style(banner_bg, None, 0.0))
                    .into()
            }
        } else {
            container(text(""))
                .width(Length::Fill)
                .height(Length::Fixed(95.0))
                .style(panel_style(banner_bg, None, 0.0))
                .into()
        };

        let mut body = column![
            row![
                self.view_avatar(user_id, avatar_ref, 64.0, false, p),
                column![
                    row![
                        text(self.display_name_for(user_id))
                            .size(19)
                            .color(p.text_primary),
                        if !pr.pronouns.is_empty() {
                            text(format!("({})", pr.pronouns))
                                .size(12)
                                .color(p.text_muted)
                        } else {
                            text("").size(12)
                        },
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    text(format!("@{}", pr.handle)).size(12).color(accent),
                    row![
                        container(text(""))
                            .width(Length::Fixed(8.0))
                            .height(Length::Fixed(8.0))
                            .style(pill_badge_style(presence_color(pr.presence, p))),
                        text(pr.presence.label()).size(11).color(p.text_secondary),
                        container(text(role.label()).size(10).color(p.text_primary))
                            .padding([2, 7])
                            .style(panel_style(p.bg_chat, Some(accent), 999.0)),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                ]
                .spacing(3),
                horizontal_space(),
                button(Icon::Close.view(15.0, p.text_secondary))
                    .on_press(Message::CloseOverlay)
                    .style(ghost_button(p, false))
                    .padding([5, 7]),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(12)
        .padding(18);

        if !pr.custom_status_text.is_empty() {
            body = body.push(
                container(
                    text(format!(
                        "{} {}",
                        pr.custom_status_emoji, pr.custom_status_text
                    ))
                    .size(13)
                    .color(p.text_primary),
                )
                .padding([8, 12])
                .width(Length::Fill)
                .style(panel_style(p.bg_chat, Some(p.border), p.radius)),
            );
        }

        if !pr.bio.is_empty() {
            body = body.push(
                column![
                    text("ABOUT ME").size(10).color(p.text_muted),
                    text(pr.bio).size(13).color(p.text_secondary),
                ]
                .spacing(4),
            );
        }

        if user_id == self.identity.user_id() {
            body = body.push(
                button(text("Edit My Profile").size(13))
                    .on_press(Message::OpenSettings(SettingsTab::Profile))
                    .style(primary_button(p))
                    .padding([8, 16]),
            );
        }

        container(column![banner_elem, body])
            .width(430)
            .clip(true)
            .style(elevated_card_style(p.bg_surface, accent, p.radius + 4.0))
            .into()
    }

    fn view_image_lightbox<'a>(
        &'a self,
        hash: &'a BlobHash,
        filename: &'a str,
        p: Palette,
    ) -> Element<'a, Message> {
        let img_elem: Element<'a, Message> = if let Some(handle) = self.image_cache.get(hash) {
            image(handle.clone())
                .width(Length::Fixed(860.0))
                .height(Length::Fixed(560.0))
                .content_fit(ContentFit::Contain)
                .into()
        } else {
            text("Loading image...").size(14).color(p.text_muted).into()
        };

        container(
            column![
                row![
                    text(filename).size(14).color(p.text_primary),
                    horizontal_space(),
                    button(Icon::Close.view(16.0, Color::WHITE))
                        .on_press(Message::CloseOverlay)
                        .style(ghost_button(p, false))
                        .padding([5, 8]),
                ]
                .align_y(Alignment::Center),
                img_elem,
            ]
            .spacing(12),
        )
        .padding(18)
        .style(elevated_card_style(p.bg_surface, p.border, p.radius + 4.0))
        .into()
    }
}
