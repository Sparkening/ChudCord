use chudcord_core::{
    identity::UserId,
    model::{BlobHash, ChannelKind, PresenceStatus, Role},
};
use iced::{
    alignment,
    widget::{
        button, column, container, image, mouse_area, opaque, row, scrollable, stack, text,
        text_input, Column, Row,
    },
    Alignment, Color, ContentFit, Element, Length, Padding,
};

use crate::{
    app::{
        ActiveOverlay, ActiveScreen, ChudCordApp, FriendsTab, Message, ProfilePopoutAnchor,
        SettingsTab, SpaceModalTab,
    },
    icons::Icon,
    palette::{
        add_friend_button, alpha_color, channel_row_button, circle_badge_style, discord_scrollable,
        divider_style, elevated_card_style, floating_dock_style, friends_tab_button, ghost_button,
        icon_button, icon_danger_toggle, menu_item_button, panel_style, pill_badge_style,
        primary_button, rail_button, rounded_top_left_panel, search_box_style,
        status_cutout_dot_style, surface_button, themed_input, transparent_input,
        user_accent_color, Palette, BOLD, SEMIBOLD,
    },
};

pub fn horizontal_space<'a>() -> Element<'a, Message> {
    container(text("")).width(Length::Fill).into()
}

pub fn truncate_label(s: &str, max_chars: usize) -> String {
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

        let base: Element<'_, Message> =
            if self.screen == ActiveScreen::VoiceStage && self.stream_fullscreen {
                self.view_voice_stage(p)
            } else {
                self.view_workspace(p)
            };

        let mut layers = stack![base];

        if let ActiveScreen::Settings(tab) = self.screen {
            let backdrop_a = self
                .overlay_anim
                .interpolate(0.0_f32, 0.72_f32, self.anim_now);
            let glide_y = if self.config.general.reduced_motion {
                0.0
            } else {
                self.overlay_anim
                    .interpolate(18.0_f32, 0.0_f32, self.anim_now)
            };
            let modal = opaque(self.view_settings(tab, p));
            let backdrop = opaque(
                mouse_area(
                    container(modal)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .padding(Padding {
                            top: 24.0 + glide_y,
                            right: 24.0,
                            bottom: 24.0,
                            left: 24.0,
                        })
                        .center(Length::Fill)
                        .style(panel_style(
                            Color::from_rgba(0.0, 0.0, 0.0, backdrop_a),
                            None,
                            0.0,
                        )),
                )
                .on_press(Message::CloseSettings),
            );
            layers = layers.push(backdrop);
        } else if let Some(ref ov) = self.overlay {
            let backdrop_a = self
                .overlay_anim
                .interpolate(0.0_f32, 0.70_f32, self.anim_now);
            let glide_y = if self.config.general.reduced_motion {
                0.0
            } else {
                self.overlay_anim
                    .interpolate(16.0_f32, 0.0_f32, self.anim_now)
            };
            let card = opaque(self.view_overlay_card(ov, p));
            let positioned: Element<'_, Message> = match ov {
                ActiveOverlay::ProfilePopout {
                    anchor: ProfilePopoutAnchor::BottomLeft,
                    ..
                } => container(card)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(alignment::Horizontal::Left)
                    .align_y(alignment::Vertical::Bottom)
                    .padding(Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: (72.0 - glide_y).max(58.0),
                        left: 10.0,
                    })
                    .style(panel_style(Color::TRANSPARENT, None, 0.0))
                    .into(),
                ActiveOverlay::ProfilePopout {
                    anchor: ProfilePopoutAnchor::MemberList,
                    ..
                } => container(card)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(alignment::Horizontal::Right)
                    .align_y(alignment::Vertical::Top)
                    .padding(Padding {
                        top: 88.0 + glide_y,
                        right: 252.0,
                        bottom: 0.0,
                        left: 0.0,
                    })
                    .style(panel_style(Color::TRANSPARENT, None, 0.0))
                    .into(),
                ActiveOverlay::ProfilePopout {
                    anchor: ProfilePopoutAnchor::Center,
                    ..
                } => container(card)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding(Padding {
                        top: glide_y,
                        right: 0.0,
                        bottom: 0.0,
                        left: 0.0,
                    })
                    .center(Length::Fill)
                    .style(panel_style(
                        Color::from_rgba(0.0, 0.0, 0.0, backdrop_a * 0.45),
                        None,
                        0.0,
                    ))
                    .into(),
                _ => container(card)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding(Padding {
                        top: glide_y,
                        right: 0.0,
                        bottom: 0.0,
                        left: 0.0,
                    })
                    .center(Length::Fill)
                    .style(panel_style(
                        Color::from_rgba(0.0, 0.0, 0.0, backdrop_a),
                        None,
                        0.0,
                    ))
                    .into(),
            };
            let backdrop = opaque(mouse_area(positioned).on_press(Message::CloseOverlay));
            layers = layers.push(backdrop);
        }

        if let Some(ref toast) = self.toast {
            let t_bottom = if self.config.general.reduced_motion {
                24.0
            } else {
                self.toast_anim
                    .interpolate(4.0_f32, 24.0_f32, self.anim_now)
            };
            let pill = opaque(
                container(
                    row![
                        text(toast).size(13).color(p.text_primary),
                        button(Icon::Close.view(14.0, p.text_muted))
                            .on_press(Message::DismissToast)
                            .style(icon_button(p))
                            .padding([3, 5]),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(12),
                )
                .padding([10, 16])
                .style(elevated_card_style(p.bg_surface, p.border, 10.0)),
            );

            layers = layers.push(
                container(pill)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(alignment::Horizontal::Center)
                    .align_y(alignment::Vertical::Bottom)
                    .padding(Padding {
                        top: 0.0,
                        right: 24.0,
                        bottom: t_bottom,
                        left: 24.0,
                    }),
            );
        }

        layers.into()
    }

    fn view_top_app_bar(&self, p: Palette) -> Element<'_, Message> {
        let (ctx_icon, ctx_title): (Element<'_, Message>, String) = if self.showing_friends() {
            (Icon::Users.view(14.0, p.text_secondary).into(), "Friends".into())
        } else if let Some(sp) = self.active_space() {
            if sp.is_dm {
                (
                    Icon::AtSign.view(14.0, p.text_secondary).into(),
                    format!("Direct Messages • {}", self.dm_title(sp)),
                )
            } else {
                (
                    container(
                        text(self.initials_for(&sp.name))
                            .size(9)
                            .font(BOLD)
                            .color(Color::WHITE),
                    )
                    .width(Length::Fixed(18.0))
                    .height(Length::Fixed(18.0))
                    .center(Length::Fixed(18.0))
                    .style(panel_style(p.accent, None, 5.0))
                    .into(),
                    sp.name.clone(),
                )
            }
        } else {
            (
                Icon::DiscordHome.view(15.0, p.text_secondary).into(),
                "ChudCord".into(),
            )
        };

        let center_badge = row![
            ctx_icon,
            text(truncate_label(&ctx_title, 34))
                .size(12)
                .font(SEMIBOLD)
                .color(p.text_secondary)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(7)
        .align_y(Alignment::Center);

        let right_controls = row![
            container(
                row![
                    container(text(""))
                        .width(Length::Fixed(6.0))
                        .height(Length::Fixed(6.0))
                        .style(pill_badge_style(if self.is_online {
                            p.status_online
                        } else {
                            p.status_idle
                        })),
                    text(&self.net_status)
                        .size(11)
                        .color(p.text_muted)
                        .wrapping(text::Wrapping::None),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([2, 8])
            .style(panel_style(p.bg_surface, Some(p.border), 999.0)),
            button(Icon::Sync.view(13.0, p.text_muted))
                .padding([3, 5])
                .on_press(Message::TriggerManualSync)
                .style(icon_button(p)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        container(
            row![
                container(text("")).width(Length::Fill),
                center_badge,
                container(right_controls)
                    .width(Length::Fill)
                    .align_right(Length::Fill),
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .height(Length::Fixed(32.0))
        .center_y(Length::Fixed(32.0))
        .padding([0, 12])
        .width(Length::Fill)
        .style(panel_style(p.bg_rail, None, 0.0))
        .into()
    }

    fn view_workspace(&self, p: Palette) -> Element<'_, Message> {
        let top_bar = self.view_top_app_bar(p);
        let rail = self.view_space_rail(p);
        let sidebar = self.view_sidebar_shell(p);
        let floating_dock = container(self.view_floating_dock(p))
            .padding(Padding {
                top: 6.0,
                right: 8.0,
                bottom: 8.0,
                left: 8.0,
            })
            .width(Length::Fixed(312.0));

        let left_column = container(
            column![
                row![rail, sidebar]
                    .width(Length::Fill)
                    .height(Length::Fill),
                floating_dock,
            ]
            .width(Length::Fixed(312.0))
            .height(Length::Fill),
        )
        .width(Length::Fixed(312.0))
        .height(Length::Fill)
        .style(panel_style(p.bg_rail, None, 0.0));

        let center_content: Element<'_, Message> = if self.showing_friends() {
            self.view_friends(p)
        } else if self.screen == ActiveScreen::VoiceStage {
            self.view_voice_stage(p)
        } else {
            self.view_chat_area(p)
        };

        let center = column![
            container(text(""))
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .style(divider_style(p.border)),
            center_content,
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        column![
            top_bar,
            row![left_column, center]
                .width(Length::Fill)
                .height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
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
        container(
            text(initials)
                .size((size * 0.38).max(10.0))
                .font(SEMIBOLD)
                .color(Color::WHITE),
        )
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .center_x(Length::Fixed(size))
        .center_y(Length::Fixed(size))
        .style(circle_badge_style(bg, ring))
        .into()
    }

    pub fn view_avatar_status<'a>(
        &'a self,
        user_id: UserId,
        blob: Option<&'a BlobHash>,
        size: f32,
        cutout_bg: Color,
        p: Palette,
    ) -> Element<'a, Message> {
        let dot_size = (size * 0.40).max(11.0);
        let border_w = (size * 0.09).max(2.5);
        let dot_color = presence_color(self.presence_of(user_id), p);

        let dot = container(text(""))
            .width(Length::Fixed(dot_size))
            .height(Length::Fixed(dot_size))
            .style(status_cutout_dot_style(dot_color, cutout_bg, border_w));

        stack![
            self.view_avatar(user_id, blob, size, false, p),
            container(dot)
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .align_right(Length::Fixed(size))
                .align_bottom(Length::Fixed(size)),
        ]
        .into()
    }

    // -----------------------------------------------------------------------
    // 72px SERVER RAIL (#1E1F22)
    // -----------------------------------------------------------------------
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

        let unread_dm_count = self
            .spaces
            .iter()
            .filter(|s| s.is_dm && self.unread_spaces.contains(&s.id))
            .count();

        // 1. Discord Home (Friends & DMs) squircle
        let home_active = self.nav_home;
        let active_pill_h = self
            .rail_pill_anim
            .interpolate_with(|t| 10.0 + 30.0 * t, self.anim_now);
        let home_pill_h = if home_active {
            active_pill_h
        } else if unread_dm_count > 0 {
            8.0
        } else {
            0.0
        };
        let home_btn = button(
            container(Icon::DiscordHome.view(
                28.0,
                if home_active {
                    Color::WHITE
                } else {
                    p.text_primary
                },
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .center(Length::Fill),
        )
        .width(48)
        .height(48)
        .padding(0)
        .on_press(Message::OpenHome)
        .style(rail_button(p, home_active, None));

        let home_widget: Element<'_, Message> = if unread_dm_count > 0 {
            let badge = container(
                text(format!("{unread_dm_count}"))
                    .size(10)
                    .font(BOLD)
                    .color(Color::WHITE),
            )
            .padding([1, 5])
            .style(status_cutout_dot_style(p.danger, p.bg_rail, 2.5));
            stack![
                home_btn,
                container(badge)
                    .width(Length::Fixed(48.0))
                    .height(Length::Fixed(48.0))
                    .align_right(Length::Fixed(48.0))
                    .align_bottom(Length::Fixed(48.0)),
            ]
            .into()
        } else {
            home_btn.into()
        };

        items = items.push(rail_item_row(home_pill_h, home_widget));

        // 2. Popped-out unread DM avatars
        for dm in self
            .spaces
            .iter()
            .filter(|s| s.is_dm && self.unread_spaces.contains(&s.id))
        {
            let active = self.active_space_id.as_ref() == Some(&dm.id);
            let pill_h = if active { 40.0 } else { 8.0 };
            let icon_content: Element<'_, Message> = if let Some(peer) = self.dm_peer(dm) {
                let blob = self
                    .profiles
                    .get(&peer)
                    .and_then(|pr| pr.avatar_blob.as_ref());
                self.view_avatar(peer, blob, 48.0, false, p)
            } else {
                container(Icon::MessageSquare.view(20.0, Color::WHITE))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center(Length::Fill)
                    .into()
            };
            let btn = button(icon_content)
                .width(48)
                .height(48)
                .padding(0)
                .on_press(Message::SelectSpace(dm.id.clone()))
                .style(rail_button(p, active, None));
            items = items.push(rail_item_row(pill_h, btn.into()));
        }

        // 3. 32x2 divider
        items = items.push(
            container(text(""))
                .width(Length::Fixed(32.0))
                .height(Length::Fixed(2.0))
                .style(divider_style(Color::from_rgb8(0x35, 0x36, 0x3C))),
        );

        // 4. Server squircles (non-DM spaces)
        for space in self.spaces.iter().filter(|s| !s.is_dm) {
            let active = !self.nav_home && self.active_space_id.as_ref() == Some(&space.id);
            let unread = self.unread_spaces.contains(&space.id);
            let pill_h = if active {
                active_pill_h
            } else if unread {
                8.0
            } else {
                0.0
            };

            let icon_content: Element<'_, Message> = if let Some(ref hash) = space.icon_blob {
                if let Some(handle) = self.image_cache.get(hash) {
                    image(handle.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Cover)
                        .into()
                } else {
                    text(self.initials_for(&space.name))
                        .size(16)
                        .font(SEMIBOLD)
                        .into()
                }
            } else {
                text(self.initials_for(&space.name))
                    .size(16)
                    .font(SEMIBOLD)
                    .into()
            };

            let btn = button(
                container(icon_content)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center(Length::Fill)
                    .clip(true),
            )
            .width(48)
            .height(48)
            .padding(0)
            .on_press(Message::SelectSpace(space.id.clone()))
            .style(rail_button(p, active, None));

            items = items.push(rail_item_row(pill_h, btn.into()));
        }

        // 5. Add Server (+) button
        let add_btn = button(
            container(Icon::Plus.view(22.0, p.success))
                .width(Length::Fill)
                .height(Length::Fill)
                .center(Length::Fill),
        )
        .width(48)
        .height(48)
        .padding(0)
        .on_press(Message::OpenOverlay(ActiveOverlay::SpaceModal(
            SpaceModalTab::CreateSpace,
        )))
        .style(rail_button(p, false, Some(p.success)));
        items = items.push(rail_item_row(0.0, add_btn.into()));

        // 6. Join Server button
        let join_btn = button(
            container(Icon::Download.view(20.0, p.success))
                .width(Length::Fill)
                .height(Length::Fill)
                .center(Length::Fill),
        )
        .width(48)
        .height(48)
        .padding(0)
        .on_press(Message::OpenOverlay(ActiveOverlay::SpaceModal(
            SpaceModalTab::JoinInvite,
        )))
        .style(rail_button(p, false, Some(p.success)));
        items = items.push(rail_item_row(0.0, join_btn.into()));

        container(
            scrollable(items)
                .height(Length::Fill)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::hidden(),
                )),
        )
        .width(72)
        .height(Length::Fill)
        .style(panel_style(p.bg_rail, None, 0.0))
        .into()
    }

    // -----------------------------------------------------------------------
    // 240px SIDEBAR SHELL (rounded top-left corner, Home DM OR Server Channels)
    // -----------------------------------------------------------------------
    fn view_sidebar_shell(&self, p: Palette) -> Element<'_, Message> {
        let top_and_body: Element<'_, Message> = if self.nav_home {
            self.view_sidebar_home(p)
        } else {
            self.view_sidebar_server(p)
        };

        container(top_and_body)
            .width(240)
            .height(Length::Fill)
            .clip(true)
            .style(rounded_top_left_panel(p.bg_sidebar, Some(p.border), 12.0))
            .into()
    }

    fn view_sidebar_home(&self, p: Palette) -> Element<'_, Message> {
        let top_bar = container(
            button(
                container(
                    text("Find or start a conversation")
                        .size(13)
                        .color(p.text_muted)
                        .wrapping(text::Wrapping::None),
                )
                .width(Length::Fill)
                .height(Length::Fixed(28.0))
                .padding([0, 8])
                .center_y(Length::Fixed(28.0))
                .style(search_box_style(p)),
            )
            .width(Length::Fill)
            .padding(0)
            .on_press(Message::OpenOverlay(ActiveOverlay::QuickSwitcher))
            .style(ghost_button(p, false)),
        )
        .height(Length::Fixed(48.0))
        .center_y(Length::Fixed(48.0))
        .padding([0, 10])
        .width(Length::Fill);

        let mut list = Column::new().spacing(2).padding(8);

        let friends_active = self.showing_friends();
        list = list.push(
            button(
                row![
                    Icon::Users.view(
                        20.0,
                        if friends_active {
                            Color::WHITE
                        } else {
                            p.text_muted
                        },
                    ),
                    text("Friends")
                        .size(15)
                        .font(if friends_active { SEMIBOLD } else { iced::Font::DEFAULT })
                        .color(if friends_active {
                            Color::WHITE
                        } else {
                            p.text_secondary
                        }),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([8, 10])
            .on_press(Message::OpenHome)
            .style(channel_row_button(p, friends_active)),
        );

        list = list.push(
            container(
                row![
                    text("DIRECT MESSAGES")
                        .size(12)
                        .font(SEMIBOLD)
                        .color(p.text_muted),
                    horizontal_space(),
                    button(Icon::Plus.view(14.0, p.text_muted))
                        .on_press(Message::SelectFriendsTab(FriendsTab::AddFriend))
                        .style(icon_button(p))
                        .padding([2, 4]),
                ]
                .align_y(Alignment::Center),
            )
            .padding(Padding {
                top: 14.0,
                right: 4.0,
                bottom: 4.0,
                left: 8.0,
            }),
        );

        let dms: Vec<_> = self.spaces.iter().filter(|s| s.is_dm).collect();
        if dms.is_empty() {
            list = list.push(
                container(
                    text("No direct messages yet.\nClick + or message any server member.")
                        .size(12)
                        .color(p.text_muted),
                )
                .padding([12, 8]),
            );
        } else {
            for dm in dms {
                let active = self.active_space_id.as_ref() == Some(&dm.id);
                let unread = self.unread_spaces.contains(&dm.id);
                let title = truncate_label(&self.dm_title(dm), 16);
                let peer_opt = self.dm_peer(dm);

                let (avatar_elem, subtitle): (Element<'_, Message>, String) =
                    if let Some(peer) = peer_opt {
                        let pr = self.profiles.get(&peer);
                        let blob = pr.and_then(|x| x.avatar_blob.as_ref());
                        let sub = pr
                            .filter(|x| !x.custom_status_text.trim().is_empty())
                            .map(|x| {
                                truncate_label(
                                    &format!("{} {}", x.custom_status_emoji, x.custom_status_text)
                                        .trim(),
                                    18,
                                )
                            })
                            .unwrap_or_default();
                        (self.view_avatar_status(peer, blob, 32.0, p.bg_sidebar, p), sub)
                    } else {
                        (
                            container(Icon::MessageSquare.view(16.0, p.text_secondary))
                                .width(Length::Fixed(32.0))
                                .height(Length::Fixed(32.0))
                                .center(Length::Fixed(32.0))
                                .style(circle_badge_style(p.bg_surface, None))
                                .into(),
                            String::new(),
                        )
                    };

                let mut name_col = Column::new().spacing(1);
                name_col = name_col.push(
                    text(title)
                        .size(15)
                        .font(if active || unread {
                            SEMIBOLD
                        } else {
                            iced::Font::DEFAULT
                        })
                        .color(if active || unread {
                            Color::WHITE
                        } else {
                            p.text_secondary
                        })
                        .wrapping(text::Wrapping::None),
                );
                if !subtitle.is_empty() {
                    name_col = name_col.push(
                        text(subtitle)
                            .size(12)
                            .color(p.text_muted)
                            .wrapping(text::Wrapping::None),
                    );
                }

                let mut dm_row = row![avatar_elem, name_col, horizontal_space()]
                    .spacing(10)
                    .align_y(Alignment::Center);

                if active {
                    dm_row = dm_row.push(
                        button(Icon::Close.view(13.0, p.text_muted))
                            .on_press(Message::LeaveSpace(dm.id.clone()))
                            .style(icon_button(p))
                            .padding([2, 3]),
                    );
                }

                list = list.push(
                    button(dm_row)
                        .width(Length::Fill)
                        .padding([6, 8])
                        .on_press(Message::SelectSpace(dm.id.clone()))
                        .style(channel_row_button(p, active)),
                );
            }
        }

        column![
            top_bar,
            container(text(""))
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .style(divider_style(p.border)),
            scrollable(list)
                .height(Length::Fill)
                .style(discord_scrollable(p)),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_sidebar_server(&self, p: Palette) -> Element<'_, Message> {
        let space_name = self
            .active_space()
            .map(|s| truncate_label(&s.name, 20))
            .unwrap_or_else(|| "ChudCord".into());
        let can_manage = self.my_role_in_active_space().can_manage_channels();

        let header = button(
            container(
                row![
                    text(space_name)
                        .size(16)
                        .font(SEMIBOLD)
                        .color(p.text_primary)
                        .wrapping(text::Wrapping::None),
                    horizontal_space(),
                    if self.server_menu_open {
                        Icon::Close.view(16.0, p.text_primary)
                    } else {
                        Icon::ChevronDown.view(16.0, p.text_primary)
                    },
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_y(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fixed(48.0))
        .padding([0, 16])
        .on_press(Message::ToggleServerMenu)
        .style(ghost_button(p, self.server_menu_open));

        let mut list = Column::new().spacing(2).padding([8, 8]);

        if self.show_new_channel_form {
            let kind_row = row![
                button(
                    row![Icon::Hash.view(12.0, Color::WHITE), text("Text").size(11)]
                        .spacing(4)
                        .align_y(Alignment::Center),
                )
                .on_press(Message::NewChannelKindSelected(ChannelKind::Text))
                .style(surface_button(
                    p,
                    self.new_channel_kind == ChannelKind::Text
                ))
                .padding([5, 9]),
                button(
                    row![Icon::Volume.view(12.0, Color::WHITE), text("Voice").size(11)]
                        .spacing(4)
                        .align_y(Alignment::Center),
                )
                .on_press(Message::NewChannelKindSelected(ChannelKind::Voice))
                .style(surface_button(
                    p,
                    self.new_channel_kind == ChannelKind::Voice
                ))
                .padding([5, 9]),
            ]
            .spacing(6);

            let form = container(
                column![
                    row![
                        text("Create Channel")
                            .size(12)
                            .font(SEMIBOLD)
                            .color(p.text_primary),
                        horizontal_space(),
                        button(Icon::Close.view(12.0, p.text_muted))
                            .on_press(Message::ToggleNewChannelForm)
                            .style(icon_button(p))
                            .padding([2, 3]),
                    ]
                    .align_y(Alignment::Center),
                    text_input("new-channel", &self.new_channel_name)
                        .on_input(Message::NewChannelNameChanged)
                        .on_submit(Message::CreateChannelSubmit)
                        .size(13)
                        .padding(7)
                        .style(themed_input(p)),
                    kind_row,
                    button(text("Create Channel").size(12))
                        .on_press(Message::CreateChannelSubmit)
                        .style(primary_button(p))
                        .padding([6, 12]),
                ]
                .spacing(8),
            )
            .padding(10)
            .style(panel_style(p.bg_surface, Some(p.border), 6.0));
            list = list.push(form);
        }

        // TEXT CHANNELS category
        let mut text_cat = Row::new().spacing(4).align_y(Alignment::Center);
        text_cat = text_cat.push(
            button(
                row![
                    if self.collapse_text {
                        Icon::ChevronRight.view(12.0, p.text_muted)
                    } else {
                        Icon::ChevronDown.view(12.0, p.text_muted)
                    },
                    text("TEXT CHANNELS")
                        .size(12)
                        .font(SEMIBOLD)
                        .color(p.text_muted),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([4, 2])
            .on_press(Message::ToggleCollapseText)
            .style(ghost_button(p, false)),
        );
        if can_manage {
            text_cat = text_cat.push(
                button(Icon::Plus.view(14.0, p.text_muted))
                    .on_press(Message::OpenNewChannel(ChannelKind::Text))
                    .style(icon_button(p))
                    .padding([3, 4]),
            );
        }
        list = list.push(container(text_cat).padding(Padding {
            top: 8.0,
            right: 2.0,
            bottom: 2.0,
            left: 2.0,
        }));

        for ch in self.channels.iter().filter(|c| c.kind == ChannelKind::Text) {
            let active = self.screen == ActiveScreen::Chat
                && self.active_channel_id.as_ref() == Some(&ch.id);
            let unread = self.unread_channels.contains(&ch.id);
            if self.collapse_text && !active && !unread {
                continue;
            }
            let mut ch_row = Row::new().spacing(8).align_y(Alignment::Center);
            if unread && !active {
                ch_row = ch_row.push(
                    container(text(""))
                        .width(Length::Fixed(4.0))
                        .height(Length::Fixed(8.0))
                        .style(pill_badge_style(Color::WHITE)),
                );
            }
            ch_row = ch_row
                .push(Icon::Hash.view(
                    20.0,
                    if active || unread {
                        p.text_primary
                    } else {
                        p.text_muted
                    },
                ))
                .push(
                    text(truncate_label(&ch.name, 20))
                        .size(15)
                        .font(if unread && !active {
                            SEMIBOLD
                        } else {
                            iced::Font::DEFAULT
                        })
                        .color(if active || unread {
                            Color::WHITE
                        } else {
                            p.text_muted
                        })
                        .wrapping(text::Wrapping::None),
                );

            list = list.push(
                button(ch_row)
                    .width(Length::Fill)
                    .padding([6, 8])
                    .on_press(Message::SelectChannel(ch.id.clone()))
                    .style(channel_row_button(p, active)),
            );
        }

        // VOICE CHANNELS category
        let mut voice_cat = Row::new().spacing(4).align_y(Alignment::Center);
        voice_cat = voice_cat.push(
            button(
                row![
                    if self.collapse_voice {
                        Icon::ChevronRight.view(12.0, p.text_muted)
                    } else {
                        Icon::ChevronDown.view(12.0, p.text_muted)
                    },
                    text("VOICE CHANNELS")
                        .size(12)
                        .font(SEMIBOLD)
                        .color(p.text_muted),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([4, 2])
            .on_press(Message::ToggleCollapseVoice)
            .style(ghost_button(p, false)),
        );
        if can_manage {
            voice_cat = voice_cat.push(
                button(Icon::Plus.view(14.0, p.text_muted))
                    .on_press(Message::OpenNewChannel(ChannelKind::Voice))
                    .style(icon_button(p))
                    .padding([3, 4]),
            );
        }
        list = list.push(container(voice_cat).padding(Padding {
            top: 14.0,
            right: 2.0,
            bottom: 2.0,
            left: 2.0,
        }));

        for ch in self.channels.iter().filter(|c| c.kind == ChannelKind::Voice) {
            let connected = self.active_voice_channel.as_ref() == Some(&ch.id);
            let viewing_stage = connected && self.screen == ActiveScreen::VoiceStage;
            if self.collapse_voice && !connected {
                continue;
            }
            list = list.push(
                button(
                    row![
                        Icon::Volume.view(
                            20.0,
                            if connected {
                                p.status_online
                            } else {
                                p.text_muted
                            },
                        ),
                        text(truncate_label(&ch.name, 20))
                            .size(15)
                            .color(if connected {
                                Color::WHITE
                            } else {
                                p.text_muted
                            })
                            .wrapping(text::Wrapping::None),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([6, 8])
                .on_press(if connected {
                    Message::OpenVoiceStage
                } else {
                    Message::JoinVoiceChannel(ch.id.clone())
                })
                .style(channel_row_button(p, viewing_stage)),
            );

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

        let mut body_stack = stack![scrollable(list)
            .height(Length::Fill)
            .style(discord_scrollable(p))];

        let menu_open_t = self
            .server_menu_anim
            .interpolate(0.0_f32, 1.0_f32, self.anim_now);
        if self.server_menu_open || menu_open_t > 0.02 {
            if let Some(sp) = self.active_space() {
                let top_pad = if self.config.general.reduced_motion {
                    8.0
                } else {
                    menu_open_t * 8.0
                };
                let mut menu_col = Column::new().spacing(2);
                menu_col = menu_col.push(
                    button(
                        row![
                            text("Invite People")
                                .size(14)
                                .font(SEMIBOLD)
                                .color(p.accent),
                            horizontal_space(),
                            Icon::UserPlus.view(16.0, p.accent),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::CopyActiveInvite)
                    .style(menu_item_button(p, false)),
                );
                if can_manage {
                    menu_col = menu_col.push(
                        button(
                            row![
                                text("Server Settings").size(14),
                                horizontal_space(),
                                Icon::Settings.view(16.0, p.text_secondary),
                            ]
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([8, 10])
                        .on_press(Message::OpenOverlay(ActiveOverlay::SpaceSettings))
                        .style(menu_item_button(p, false)),
                    );
                    menu_col = menu_col.push(
                        button(
                            row![
                                text("Create Channel").size(14),
                                horizontal_space(),
                                Icon::Plus.view(16.0, p.text_secondary),
                            ]
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([8, 10])
                        .on_press(Message::OpenNewChannel(ChannelKind::Text))
                        .style(menu_item_button(p, false)),
                    );
                }
                menu_col = menu_col.push(
                    button(
                        row![
                            text("Force P2P Sync").size(14),
                            horizontal_space(),
                            Icon::Sync.view(16.0, p.text_secondary),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::TriggerManualSync)
                    .style(menu_item_button(p, false)),
                );
                menu_col = menu_col.push(
                    container(text(""))
                        .width(Length::Fill)
                        .height(Length::Fixed(1.0))
                        .style(divider_style(p.border)),
                );
                menu_col = menu_col.push(
                    button(
                        row![
                            text("Leave Server").size(14),
                            horizontal_space(),
                            Icon::LogOut.view(16.0, p.danger),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::LeaveSpace(sp.id.clone()))
                    .style(menu_item_button(p, true)),
                );

                let menu_card = opaque(
                    container(menu_col)
                        .width(Length::Fill)
                        .padding(6)
                        .style(crate::palette::server_dropdown_style(p)),
                );
                body_stack = body_stack.push(
                    container(menu_card)
                        .padding(Padding {
                            top: top_pad,
                            right: 10.0,
                            bottom: 8.0,
                            left: 10.0,
                        })
                        .width(Length::Fill),
                );
            }
        }

        column![
            header,
            container(text(""))
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .style(divider_style(p.border)),
            container(body_stack)
                .width(Length::Fill)
                .height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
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
            self.view_avatar(user_id, avatar_blob, 24.0, speaking, p),
            text(truncate_label(&self.display_name_for(user_id), 14))
                .size(13)
                .color(if speaking {
                    Color::WHITE
                } else {
                    p.text_secondary
                })
                .wrapping(text::Wrapping::None),
            horizontal_space(),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if sharing {
            r = r.push(
                container(text("LIVE").size(9).font(BOLD).color(Color::WHITE))
                    .padding([1, 5])
                    .style(pill_badge_style(p.danger)),
            );
        }
        if deafened {
            r = r.push(Icon::HeadphonesOff.view(13.0, p.danger));
        } else if muted {
            r = r.push(Icon::MicOff.view(13.0, p.danger));
        }

        container(r)
            .padding(Padding {
                top: 3.0,
                right: 8.0,
                bottom: 3.0,
                left: 36.0,
            })
            .width(Length::Fill)
            .into()
    }

    // -----------------------------------------------------------------------
    // FLOATING BOTTOM-LEFT DOCK (spans rail + sidebar, 2025/2026 Discord Refresh)
    // -----------------------------------------------------------------------
    fn view_floating_dock(&self, p: Palette) -> Element<'_, Message> {
        let mut col = Column::new().width(Length::Fill);

        if let Some(ref vc_id) = self.active_voice_channel {
            let vc_name = self
                .channels
                .iter()
                .find(|c| &c.id == vc_id)
                .map(|c| c.name.as_str())
                .unwrap_or("Voice");
            let sp_name = self
                .active_voice_space
                .as_ref()
                .and_then(|sid| self.spaces.iter().find(|s| &s.id == sid))
                .map(|s| s.name.as_str())
                .unwrap_or("ChudCord");

            let voice_panel = container(
                column![
                    row![
                        Icon::Signal.view(18.0, p.status_online),
                        button(
                            column![
                                text("Voice Connected")
                                    .size(14)
                                    .font(SEMIBOLD)
                                    .color(p.status_online)
                                    .wrapping(text::Wrapping::None),
                                text(truncate_label(&format!("{vc_name} / {sp_name}"), 26))
                                    .size(12)
                                    .color(p.text_muted)
                                    .wrapping(text::Wrapping::None),
                            ]
                            .spacing(1),
                        )
                        .width(Length::Fill)
                        .padding([2, 4])
                        .on_press(Message::OpenVoiceStage)
                        .style(ghost_button(p, false)),
                        button(Icon::PhoneOff.view(17.0, p.danger))
                            .width(32)
                            .height(32)
                            .padding(0)
                            .on_press(Message::LeaveVoiceChannel)
                            .style(icon_danger_toggle(p, true)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    row![
                        button(
                            row![
                                Icon::Monitor.view(
                                    15.0,
                                    if self.is_sharing_screen {
                                        Color::WHITE
                                    } else {
                                        p.text_primary
                                    },
                                ),
                                text("Screen").size(12).font(SEMIBOLD),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([6, 8])
                        .on_press(if self.is_sharing_screen {
                            Message::StopScreenShare
                        } else {
                            Message::OpenSharePicker
                        })
                        .style(surface_button(p, self.is_sharing_screen)),
                        button(
                            row![
                                Icon::Volume.view(15.0, p.text_primary),
                                text("Stage").size(12).font(SEMIBOLD),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([6, 8])
                        .on_press(Message::OpenVoiceStage)
                        .style(surface_button(p, self.screen == ActiveScreen::VoiceStage)),
                    ]
                    .spacing(6),
                ]
                .spacing(8),
            )
            .padding([10, 10])
            .width(Length::Fill);

            col = col.push(voice_panel);
            col = col.push(
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(1.0))
                    .style(divider_style(p.border)),
            );
        }

        let status_subtitle = if !self.profile_draft.custom_status_text.trim().is_empty() {
            format!(
                "{} {}",
                self.profile_draft.custom_status_emoji, self.profile_draft.custom_status_text
            )
            .trim()
            .to_string()
        } else {
            self.profile_draft.presence.label().to_string()
        };

        let my_avatar = self.view_avatar_status(
            self.identity.user_id(),
            self.profile_draft.avatar_blob.as_ref(),
            36.0,
            p.bg_surface,
            p,
        );

        let user_bar = container(
            row![
                button(
                    row![
                        my_avatar,
                        column![
                            text(truncate_label(&self.profile_draft.display_name, 16))
                                .size(14)
                                .font(SEMIBOLD)
                                .color(p.text_primary)
                                .wrapping(text::Wrapping::None),
                            text(truncate_label(&status_subtitle, 18))
                                .size(12)
                                .color(p.text_muted)
                                .wrapping(text::Wrapping::None),
                        ]
                        .spacing(0),
                    ]
                    .spacing(9)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([4, 4])
                .on_press(Message::OpenOverlay(ActiveOverlay::ProfilePopout {
                    user_id: self.identity.user_id(),
                    anchor: ProfilePopoutAnchor::BottomLeft,
                }))
                .style(ghost_button(p, false)),
                button(
                    container(if self.self_muted {
                        Icon::MicOff.view(17.0, p.danger)
                    } else {
                        Icon::Mic.view(17.0, p.text_secondary)
                    })
                    .center(Length::Fill),
                )
                .width(32)
                .height(32)
                .padding(0)
                .on_press(Message::ToggleSelfMute)
                .style(icon_danger_toggle(p, self.self_muted)),
                button(
                    container(if self.self_deafened {
                        Icon::HeadphonesOff.view(17.0, p.danger)
                    } else {
                        Icon::Headphones.view(17.0, p.text_secondary)
                    })
                    .center(Length::Fill),
                )
                .width(32)
                .height(32)
                .padding(0)
                .on_press(Message::ToggleSelfDeafen)
                .style(icon_danger_toggle(p, self.self_deafened)),
                button(
                    container(Icon::Settings.view(17.0, p.text_secondary)).center(Length::Fill),
                )
                .width(32)
                .height(32)
                .padding(0)
                .on_press(Message::OpenSettings(SettingsTab::Account))
                .style(icon_button(p)),
            ]
            .align_y(Alignment::Center)
            .spacing(2),
        )
        .height(Length::Fixed(54.0))
        .center_y(Length::Fixed(54.0))
        .padding([0, 8])
        .width(Length::Fill);

        container(col.push(user_bar))
            .width(Length::Fill)
            .clip(true)
            .style(floating_dock_style(p))
            .into()
    }

    // -----------------------------------------------------------------------
    // HOME -> FRIENDS VIEW
    // -----------------------------------------------------------------------
    fn view_friends(&self, p: Palette) -> Element<'_, Message> {
        let header = container(
            row![
                Icon::Users.view(20.0, p.text_muted),
                text("Friends")
                    .size(16)
                    .font(SEMIBOLD)
                    .color(p.text_primary),
                container(text(""))
                    .width(Length::Fixed(1.0))
                    .height(Length::Fixed(24.0))
                    .style(divider_style(Color::from_rgb8(0x3F, 0x41, 0x47))),
                button(
                    column![
                        text("Online").size(14).font(SEMIBOLD),
                        container(text(""))
                            .width(Length::Fixed(34.0))
                            .height(Length::Fixed(2.0))
                            .style(divider_style(if self.friends_tab == FriendsTab::Online {
                                p.accent
                            } else {
                                Color::TRANSPARENT
                            })),
                    ]
                    .spacing(2)
                    .align_x(Alignment::Center),
                )
                .padding([4, 10])
                .on_press(Message::SelectFriendsTab(FriendsTab::Online))
                .style(friends_tab_button(p, self.friends_tab == FriendsTab::Online)),
                button(
                    column![
                        text("All").size(14).font(SEMIBOLD),
                        container(text(""))
                            .width(Length::Fixed(20.0))
                            .height(Length::Fixed(2.0))
                            .style(divider_style(if self.friends_tab == FriendsTab::All {
                                p.accent
                            } else {
                                Color::TRANSPARENT
                            })),
                    ]
                    .spacing(2)
                    .align_x(Alignment::Center),
                )
                .padding([4, 10])
                .on_press(Message::SelectFriendsTab(FriendsTab::All))
                .style(friends_tab_button(p, self.friends_tab == FriendsTab::All)),
                button(text("Add Friend").size(14).font(SEMIBOLD))
                    .padding([4, 10])
                    .on_press(Message::SelectFriendsTab(FriendsTab::AddFriend))
                    .style(add_friend_button(
                        p,
                        self.friends_tab == FriendsTab::AddFriend
                    )),
                horizontal_space(),
                button(
                    row![
                        Icon::Copy.view(14.0, p.text_primary),
                        text("Copy My Friend ID").size(12).font(SEMIBOLD),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 12])
                .on_press(Message::CopyMyFriendCode)
                .style(surface_button(p, false)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(48.0))
        .center_y(Length::Fixed(48.0))
        .padding([0, 16])
        .width(Length::Fill);

        let tab_glide = if self.config.general.reduced_motion {
            0.0
        } else {
            self.tab_anim
                .interpolate_with(|t| (1.0 - t) * 10.0, self.anim_now)
        };

        let main_pane: Element<'_, Message> = match self.friends_tab {
            FriendsTab::AddFriend => {
                let input_box = container(
                    row![
                        text_input(
                            "Paste a friend's chudcord://user/... code",
                            &self.friend_ticket_input
                        )
                        .on_input(Message::FriendTicketInputChanged)
                        .on_submit(Message::AddFriendDmSubmit)
                        .size(15)
                        .padding([10, 8])
                        .width(Length::Fill)
                        .style(transparent_input(p)),
                        button(text("Send Friend Request").size(13).font(SEMIBOLD))
                            .padding([8, 16])
                            .on_press(Message::AddFriendDmSubmit)
                            .style(primary_button(p)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([6, 12])
                .width(Length::Fill)
                .style(panel_style(
                    Color::from_rgb8(0x1E, 0x1F, 0x22),
                    Some(p.border),
                    8.0,
                ));

                container(
                    column![
                        text("ADD FRIEND")
                            .size(16)
                            .font(SEMIBOLD)
                            .color(p.text_primary),
                        text("You can add friends with their ChudCord friend code (chudcord://user/...).")
                            .size(14)
                            .color(p.text_muted),
                        input_box,
                        container(text(""))
                            .width(Length::Fill)
                            .height(Length::Fixed(1.0))
                            .style(divider_style(Color::from_rgb8(0x3F, 0x41, 0x47))),
                        row![
                            column![
                                text("Your Friend Code")
                                    .size(14)
                                    .font(SEMIBOLD)
                                    .color(p.text_primary),
                                text("Share this code with friends so they can start an E2EE 1:1 DM with you.")
                                    .size(13)
                                    .color(p.text_muted),
                            ]
                            .spacing(2),
                            horizontal_space(),
                            button(
                                row![
                                    Icon::Copy.view(14.0, Color::WHITE),
                                    text("Copy Code").size(13).font(SEMIBOLD),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .padding([8, 16])
                            .on_press(Message::CopyMyFriendCode)
                            .style(primary_button(p)),
                        ]
                        .align_y(Alignment::Center),
                    ]
                    .spacing(16),
                )
                .padding(Padding {
                    top: 20.0 + tab_glide,
                    right: 30.0,
                    bottom: 20.0,
                    left: 30.0,
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            }
            FriendsTab::Online | FriendsTab::All => {
                let only_online = self.friends_tab == FriendsTab::Online;
                let list: Vec<_> = self
                    .contacts
                    .iter()
                    .filter(|m| !only_online || self.presence_of(m.user_id) != PresenceStatus::Offline)
                    .collect();

                let heading = if only_online {
                    format!("ONLINE — {}", list.len())
                } else {
                    format!("ALL FRIENDS — {}", list.len())
                };

                let mut col = Column::new()
                    .spacing(0)
                    .padding(Padding {
                        top: 16.0 + tab_glide,
                        right: 24.0,
                        bottom: 16.0,
                        left: 24.0,
                    })
                    .width(Length::Fill);
                col = col.push(
                    container(
                        text(heading)
                            .size(12)
                            .font(SEMIBOLD)
                            .color(p.text_muted),
                    )
                    .padding(Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: 12.0,
                        left: 0.0,
                    }),
                );

                if list.is_empty() {
                    col = col.push(
                        container(
                            column![
                                text(if only_online {
                                    "No one's around to play with Wumpus."
                                } else {
                                    "Wumpus is waiting on friends."
                                })
                                .size(16)
                                .font(SEMIBOLD)
                                .color(p.text_secondary),
                                text("Join a server or add a friend to see people here.")
                                    .size(14)
                                    .color(p.text_muted),
                            ]
                            .spacing(6)
                            .align_x(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([80, 20])
                        .center_x(Length::Fill),
                    );
                } else {
                    for m in list {
                        let uid = m.user_id;
                        let pr = self.profiles.get(&uid);
                        let blob = pr.and_then(|x| x.avatar_blob.as_ref());
                        let pres = self.presence_of(uid);
                        let sub = pr
                            .filter(|x| !x.custom_status_text.trim().is_empty())
                            .map(|x| {
                                format!("{} {}", x.custom_status_emoji, x.custom_status_text)
                                    .trim()
                                    .to_string()
                            })
                            .unwrap_or_else(|| pres.label().to_string());

                        col = col.push(
                            container(text(""))
                                .width(Length::Fill)
                                .height(Length::Fixed(1.0))
                                .style(divider_style(Color::from_rgb8(0x3F, 0x41, 0x47))),
                        );
                        col = col.push(
                            container(
                                row![
                                    self.view_avatar_status(uid, blob, 32.0, p.bg_chat, p),
                                    column![
                                        text(self.display_name_for(uid))
                                            .size(16)
                                            .font(SEMIBOLD)
                                            .color(p.text_primary),
                                        text(sub).size(13).color(p.text_muted),
                                    ]
                                    .spacing(1),
                                    horizontal_space(),
                                    button(
                                        container(Icon::MessageSquare.view(17.0, p.text_secondary))
                                            .center(Length::Fill),
                                    )
                                    .width(36)
                                    .height(36)
                                    .padding(0)
                                    .on_press(Message::StartDmWith(uid))
                                    .style(rail_button(p, false, Some(p.bg_hover))),
                                    button(
                                        container(Icon::Phone.view(17.0, p.text_secondary))
                                            .center(Length::Fill),
                                    )
                                    .width(36)
                                    .height(36)
                                    .padding(0)
                                    .on_press(Message::CallUser(uid))
                                    .style(rail_button(p, false, Some(p.bg_hover))),
                                ]
                                .spacing(12)
                                .align_y(Alignment::Center),
                            )
                            .padding([12, 4])
                            .width(Length::Fill),
                        );
                    }
                }

                scrollable(col)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(discord_scrollable(p))
                    .into()
            }
        };

        // Right "Active Now" column (360px)
        let mut active_col = Column::new().spacing(12).padding(16).width(Length::Fill);
        active_col = active_col.push(
            text("Active Now")
                .size(20)
                .font(BOLD)
                .color(p.text_primary),
        );

        let active_voice: Vec<_> = self.voice_participants.values().collect();
        let active_online: Vec<_> = self
            .contacts
            .iter()
            .filter(|m| {
                self.presence_of(m.user_id) != PresenceStatus::Offline
                    && !self.voice_participants.contains_key(&m.user_id)
            })
            .collect();

        if active_voice.is_empty() && active_online.is_empty() {
            active_col = active_col.push(
                container(
                    column![
                        text("It's quiet for now...")
                            .size(15)
                            .font(SEMIBOLD)
                            .color(p.text_primary),
                        text("When a friend starts an activity—like joining voice or sharing their screen—we'll show it here!")
                            .size(13)
                            .color(p.text_muted),
                    ]
                    .spacing(6)
                    .align_x(Alignment::Center),
                )
                .padding([24, 16])
                .width(Length::Fill),
            );
        } else {
            for vp in active_voice {
                let uid = vp.user_id;
                let blob = self
                    .profiles
                    .get(&uid)
                    .and_then(|pr| pr.avatar_blob.as_ref());
                let activity = if vp.sharing_screen {
                    format!(
                        "Live: {}",
                        vp.stream_title.as_deref().unwrap_or("Screen Share")
                    )
                } else {
                    "In a Voice Channel".into()
                };
                active_col = active_col.push(
                    container(
                        row![
                            self.view_avatar_status(uid, blob, 36.0, p.bg_sidebar, p),
                            column![
                                text(self.display_name_for(uid))
                                    .size(15)
                                    .font(SEMIBOLD)
                                    .color(p.text_primary),
                                text(activity).size(12).color(p.status_online),
                            ]
                            .spacing(2),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .padding(12)
                    .width(Length::Fill)
                    .style(panel_style(p.bg_sidebar, Some(p.border), 8.0)),
                );
            }
            for m in active_online {
                let uid = m.user_id;
                let blob = self
                    .profiles
                    .get(&uid)
                    .and_then(|pr| pr.avatar_blob.as_ref());
                active_col = active_col.push(
                    button(
                        row![
                            self.view_avatar_status(uid, blob, 36.0, p.bg_sidebar, p),
                            column![
                                text(self.display_name_for(uid))
                                    .size(15)
                                    .font(SEMIBOLD)
                                    .color(p.text_primary),
                                text(self.presence_of(uid).label())
                                    .size(12)
                                    .color(p.text_muted),
                            ]
                            .spacing(2),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .padding(12)
                    .width(Length::Fill)
                    .on_press(Message::StartDmWith(uid))
                    .style(surface_button(p, false)),
                );
            }
        }

        let active_now = row![
            container(text(""))
                .width(Length::Fixed(1.0))
                .height(Length::Fill)
                .style(divider_style(Color::from_rgb8(0x3F, 0x41, 0x47))),
            container(
                scrollable(active_col)
                    .height(Length::Fill)
                    .style(discord_scrollable(p)),
            )
            .width(360)
            .height(Length::Fill)
            .style(panel_style(p.bg_chat, None, 0.0)),
        ];

        container(
            column![
                header,
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(1.0))
                    .style(divider_style(p.border)),
                row![main_pane, active_now]
                    .width(Length::Fill)
                    .height(Length::Fill),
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
    // 240px RIGHT MEMBER LIST (OWNER / ADMIN / ONLINE / OFFLINE)
    // -----------------------------------------------------------------------
    pub fn view_member_list(&self, width: f32, p: Palette) -> Element<'_, Message> {
        let mut col = Column::new().spacing(2).padding([16, 8]).width(Length::Fixed(240.0));

        let mut owners = Vec::new();
        let mut admins = Vec::new();
        let mut online_members = Vec::new();
        let mut offline_all = Vec::new();

        for m in &self.members {
            let pres = self.presence_of(m.user_id);
            if pres == PresenceStatus::Offline {
                offline_all.push(m);
            } else {
                match m.role {
                    Role::Owner => owners.push(m),
                    Role::Admin => admins.push(m),
                    Role::Member => online_members.push(m),
                }
            }
        }

        let groups: [(&str, Vec<&chudcord_core::model::Member>, bool); 4] = [
            ("OWNER", owners, false),
            ("ADMIN", admins, false),
            ("ONLINE", online_members, false),
            ("OFFLINE", offline_all, true),
        ];

        for (label, members, is_offline) in groups {
            if members.is_empty() {
                continue;
            }
            col = col.push(
                container(
                    text(format!("{label} — {}", members.len()))
                        .size(12)
                        .font(SEMIBOLD)
                        .color(p.text_muted),
                )
                .padding(Padding {
                    top: 12.0,
                    right: 8.0,
                    bottom: 4.0,
                    left: 8.0,
                }),
            );

            for m in members {
                let uid = m.user_id;
                let pr = self.profiles.get(&uid);
                let blob = pr.and_then(|x| x.avatar_blob.as_ref());
                let custom_status = pr
                    .filter(|x| !x.custom_status_text.trim().is_empty())
                    .map(|x| {
                        truncate_label(
                            &format!("{} {}", x.custom_status_emoji, x.custom_status_text).trim(),
                            18,
                        )
                    })
                    .unwrap_or_default();
                let is_sharing = (uid == self.identity.user_id() && self.is_sharing_screen)
                    || self
                        .voice_participants
                        .get(&uid)
                        .map_or(false, |vp| vp.sharing_screen);

                let name_color = if is_offline {
                    p.text_muted
                } else if m.role == Role::Owner {
                    p.status_idle
                } else {
                    p.text_primary
                };

                let mut name_row = row![
                    text(truncate_label(&self.display_name_for(uid), 15))
                        .size(15)
                        .color(name_color)
                        .wrapping(text::Wrapping::None),
                ]
                .spacing(5)
                .align_y(Alignment::Center);

                if m.role == Role::Owner {
                    name_row = name_row.push(Icon::Crown.view(13.0, p.status_idle));
                }

                let mut info_col = Column::new().spacing(0).push(name_row);
                if !custom_status.is_empty() && !is_offline {
                    info_col = info_col.push(
                        text(custom_status)
                            .size(12)
                            .color(p.text_muted)
                            .wrapping(text::Wrapping::None),
                    );
                }

                let mut row_content = row![
                    self.view_avatar_status(uid, blob, 32.0, p.bg_sidebar, p),
                    info_col,
                    horizontal_space(),
                ]
                .spacing(10)
                .align_y(Alignment::Center);

                if is_sharing {
                    row_content = row_content.push(
                        container(text("LIVE").size(9).font(BOLD).color(Color::WHITE))
                            .padding([1, 5])
                            .style(pill_badge_style(p.danger)),
                    );
                }

                col = col.push(
                    button(row_content)
                        .width(Length::Fill)
                        .padding([5, 8])
                        .on_press(Message::OpenOverlay(ActiveOverlay::ProfilePopout {
                            user_id: uid,
                            anchor: ProfilePopoutAnchor::MemberList,
                        }))
                        .style(channel_row_button(p, false)),
                );
            }
        }

        let member_list_inner = container(
            scrollable(col)
                .height(Length::Fill)
                .style(discord_scrollable(p)),
        )
        .width(Length::Fixed(width.max(0.0)))
        .height(Length::Fill)
        .clip(true)
        .style(panel_style(p.bg_sidebar, None, 0.0));

        row![
            container(text(""))
                .width(Length::Fixed(1.0))
                .height(Length::Fill)
                .style(divider_style(alpha_color(p.border, 0.9))),
            member_list_inner,
        ]
        .height(Length::Fill)
        .into()
    }
}

fn rail_item_row<'a>(pill_h: f32, content: Element<'a, Message>) -> Element<'a, Message> {
    let pill = container(text(""))
        .width(Length::Fixed(4.0))
        .height(Length::Fixed(pill_h))
        .style(pill_badge_style(Color::WHITE));

    row![
        container(pill)
            .width(Length::Fixed(12.0))
            .height(Length::Fixed(48.0))
            .align_left(Length::Fixed(12.0))
            .center_y(Length::Fixed(48.0)),
        content,
        container(text("")).width(Length::Fixed(12.0)),
    ]
    .align_y(Alignment::Center)
    .into()
}
