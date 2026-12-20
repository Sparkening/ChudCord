use chudcord_core::model::Role;
use iced::{
    widget::{
        button, column, container, image, row, scrollable, stack, text, text_input, Column, Row,
    },
    Alignment, Color, ContentFit, Element, Length, Padding,
};

use crate::{
    app::{ChudCordApp, Message, ProfileEditorTab, SettingsTab},
    icons::Icon,
    palette::{
        avatar_cutout_ring_style, discord_scrollable, divider_style, ghost_button, hex_color,
        icon_button, panel_style, pill_badge_style, popout_bubble_style, popout_group_style,
        primary_button, settings_edit_button, settings_modal_style, settings_section_card_style,
        settings_sidebar_style, status_cutout_dot_style, themed_input, top_rounded_style,
        widget_tag_chip_style, Palette, BOLD, SEMIBOLD,
    },
    views::{horizontal_space, presence_color, truncate_label},
};

const BANNER_PRESETS: &[&str] = &[
    "#5865F2", "#EB459E", "#23A55A", "#F0B232", "#ED4245", "#F2F3F5",
];

impl ChudCordApp {
    /// 3-column Discord 2026 Full Profile Editor (1-to-1 with Screenshot 3).
    pub fn view_profile_editor(&self, p: Palette) -> Element<'_, Message> {
        let pr = &self.profile_draft;
        let accent = hex_color(&pr.accent_primary, p.accent);
        let banner_bg = hex_color(&pr.banner_color, accent);
        let card_bg = p.bg_input;

        // -------------------------------------------------------------------
        // COLUMN 1: LEFT CUSTOMIZER SIDEBAR (252px)
        // -------------------------------------------------------------------
        let left_header = container(
            row![
                button(
                    row![
                        text(if self.profile_editor_server_mode {
                            "Server Profile"
                        } else {
                            "Main Profile"
                        })
                        .size(14)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                        Icon::ChevronDown.view(13.0, p.text_muted),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([5, 8])
                .on_press(Message::ToggleProfileEditorServerMode)
                .style(ghost_button(p, false)),
                horizontal_space(),
                button(Icon::ChevronRight.view(15.0, p.text_muted))
                    .padding([5, 7])
                    .on_press(Message::OpenSettings(SettingsTab::Account))
                    .style(icon_button(p)),
            ]
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(48.0))
        .center_y(Length::Fixed(48.0))
        .padding([0, 12])
        .width(Length::Fill);

        let mut customizer = Column::new().spacing(14).padding(16);

        // Nameplate / Custom Status
        customizer = customizer.push(
            column![
                text("Custom Status")
                    .size(13)
                    .font(SEMIBOLD)
                    .color(p.text_primary),
                row![
                    text_input("😀", &pr.custom_status_emoji)
                        .on_input(Message::ProfileStatusEmojiChanged)
                        .width(46)
                        .padding([7, 8])
                        .size(13)
                        .style(themed_input(p)),
                    text_input("Nothing ever happens...", &pr.custom_status_text)
                        .on_input(Message::ProfileStatusTextChanged)
                        .padding([7, 10])
                        .size(13)
                        .width(Length::Fill)
                        .style(themed_input(p)),
                ]
                .spacing(6),
            ]
            .spacing(6),
        );

        // Avatar & Banner twin tiles (matching Screenshot 3)
        let avatar_tile = button(
            container(self.view_avatar(
                self.identity.user_id(),
                pr.avatar_blob.as_ref(),
                48.0,
                false,
                p,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .center(Length::Fill),
        )
        .width(Length::Fixed(102.0))
        .height(Length::Fixed(86.0))
        .padding(0)
        .on_press(Message::PickAvatarFile)
        .style(settings_edit_button(p));

        let banner_tile = button(
            container(
                container(Icon::Plus.view(18.0, p.text_primary))
                    .width(Length::Fixed(36.0))
                    .height(Length::Fixed(36.0))
                    .center(Length::Fixed(36.0))
                    .style(pill_badge_style(p.bg_surface)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center(Length::Fill),
        )
        .width(Length::Fixed(102.0))
        .height(Length::Fixed(86.0))
        .padding(0)
        .on_press(Message::PickBannerFile)
        .style(settings_edit_button(p));

        customizer = customizer.push(
            column![
                text("Avatar & Banner")
                    .size(13)
                    .font(SEMIBOLD)
                    .color(p.text_primary),
                row![avatar_tile, banner_tile].spacing(10),
            ]
            .spacing(6),
        );

        // Banner colour swatch + quick picks + hex
        let mut swatch_row = Row::new().spacing(8);
        for &hex in BANNER_PRESETS {
            let c = hex_color(hex, p.accent);
            swatch_row = swatch_row.push(
                button(
                    container(text(""))
                        .width(Length::Fixed(22.0))
                        .height(Length::Fixed(22.0))
                        .style(pill_badge_style(c)),
                )
                .padding(0)
                .on_press(Message::SelectBannerPreset(hex.to_string()))
                .style(ghost_button(p, false)),
            );
        }

        customizer = customizer.push(
            column![
                text("Banner colour")
                    .size(13)
                    .font(SEMIBOLD)
                    .color(p.text_primary),
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(34.0))
                    .style(panel_style(banner_bg, Some(p.border), 8.0)),
                swatch_row,
                text_input("#5865F2", &pr.banner_color)
                    .on_input(Message::ProfileBannerColorChanged)
                    .padding([6, 10])
                    .size(12)
                    .style(themed_input(p)),
            ]
            .spacing(8),
        );

        // Main Profile vs Per-Server Nickname inputs
        if self.profile_editor_server_mode {
            customizer = customizer.push(
                column![
                    text("Server Nickname")
                        .size(13)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                    text_input("Leave empty for global name", &self.space_nickname_draft)
                        .on_input(Message::SpaceNicknameChanged)
                        .padding([7, 10])
                        .size(13)
                        .style(themed_input(p)),
                ]
                .spacing(6),
            );
        } else {
            customizer = customizer.push(
                column![
                    text("Display Name")
                        .size(13)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                    text_input("Display Name", &pr.display_name)
                        .on_input(Message::ProfileDisplayNameChanged)
                        .padding([7, 10])
                        .size(13)
                        .style(themed_input(p)),
                    text("Handle")
                        .size(13)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                    text_input("handle", &pr.handle)
                        .on_input(Message::ProfileHandleChanged)
                        .padding([7, 10])
                        .size(13)
                        .style(themed_input(p)),
                    text("Pronouns")
                        .size(13)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                    text_input("e.g. he/him", &pr.pronouns)
                        .on_input(Message::ProfilePronounsChanged)
                        .padding([7, 10])
                        .size(13)
                        .style(themed_input(p)),
                    text("Bio")
                        .size(13)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                    text_input("About me...", &pr.bio)
                        .on_input(Message::ProfileBioChanged)
                        .padding([7, 10])
                        .size(13)
                        .style(themed_input(p)),
                    text("Card Accent Hex")
                        .size(13)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                    text_input("#5865F2", &pr.accent_primary)
                        .on_input(Message::ProfileAccentPrimaryChanged)
                        .padding([6, 10])
                        .size(12)
                        .style(themed_input(p)),
                ]
                .spacing(7),
            );
        }

        let left_footer = container(
            button(
                container(text("Save & Sync P2P").size(13).font(SEMIBOLD))
                    .width(Length::Fill)
                    .center_x(Length::Fill),
            )
            .width(Length::Fill)
            .padding([9, 14])
            .on_press(Message::SaveProfile)
            .style(primary_button(p)),
        )
        .padding([12, 16]);

        let left_pane = container(
            column![
                left_header,
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(1.0))
                    .style(divider_style(p.border)),
                scrollable(customizer)
                    .height(Length::Fill)
                    .style(discord_scrollable(p)),
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(1.0))
                    .style(divider_style(p.border)),
                left_footer,
            ]
            .height(Length::Fill),
        )
        .width(Length::Fixed(252.0))
        .height(Length::Fill)
        .style(settings_sidebar_style(p));

        // -------------------------------------------------------------------
        // COLUMN 2: CENTER LIVE FULL PROFILE CARD (352px)
        // -------------------------------------------------------------------
        let banner_elem: Element<'_, Message> = if let Some(ref b_hash) = pr.banner_blob {
            if let Some(handle) = self.image_cache.get(b_hash) {
                image(handle.clone())
                    .width(Length::Fill)
                    .height(Length::Fixed(115.0))
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(115.0))
                    .style(top_rounded_style(banner_bg, 12.0))
                    .into()
            }
        } else {
            container(text(""))
                .width(Length::Fill)
                .height(Length::Fixed(115.0))
                .style(top_rounded_style(banner_bg, 12.0))
                .into()
        };

        let pres_color = presence_color(pr.presence, p);
        let status_dot = container(text(""))
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .style(status_cutout_dot_style(pres_color, card_bg, 4.0));

        let ringed_avatar = stack![
            container(self.view_avatar(
                self.identity.user_id(),
                pr.avatar_blob.as_ref(),
                84.0,
                false,
                p,
            ))
            .width(Length::Fixed(94.0))
            .height(Length::Fixed(94.0))
            .padding(5)
            .center(Length::Fixed(94.0))
            .style(avatar_cutout_ring_style(card_bg)),
            container(status_dot)
                .width(Length::Fixed(94.0))
                .height(Length::Fixed(94.0))
                .align_right(Length::Fixed(94.0))
                .align_bottom(Length::Fixed(94.0))
                .padding(Padding {
                    top: 0.0,
                    right: 4.0,
                    bottom: 4.0,
                    left: 0.0,
                }),
        ];

        let mut header_stack = stack![
            column![
                banner_elem,
                container(text("")).height(Length::Fixed(48.0)),
            ]
            .width(Length::Fixed(316.0)),
            container(ringed_avatar).padding(Padding {
                top: 62.0,
                right: 0.0,
                bottom: 0.0,
                left: 14.0,
            }),
        ];

        if !pr.custom_status_text.trim().is_empty() {
            let status_line = truncate_label(
                &format!("{} {}", pr.custom_status_emoji, pr.custom_status_text)
                    .trim()
                    .to_string(),
                24,
            );
            header_stack = header_stack
                .push(
                    container(
                        container(text(""))
                            .width(Length::Fixed(9.0))
                            .height(Length::Fixed(9.0))
                            .style(popout_bubble_style(p)),
                    )
                    .padding(Padding {
                        top: 84.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: 108.0,
                    }),
                )
                .push(
                    container(
                        container(text(""))
                            .width(Length::Fixed(14.0))
                            .height(Length::Fixed(14.0))
                            .style(popout_bubble_style(p)),
                    )
                    .padding(Padding {
                        top: 94.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: 118.0,
                    }),
                )
                .push(
                    container(
                        container(
                            text(status_line)
                                .size(12)
                                .font(SEMIBOLD)
                                .color(p.text_primary),
                        )
                        .padding([6, 11])
                        .style(popout_bubble_style(p)),
                    )
                    .width(Length::Fixed(316.0))
                    .padding(Padding {
                        top: 102.0,
                        right: 12.0,
                        bottom: 0.0,
                        left: 112.0,
                    }),
                );
        }

        let shown_name = if self.profile_editor_server_mode
            && !self.space_nickname_draft.trim().is_empty()
        {
            self.space_nickname_draft.clone()
        } else {
            pr.display_name.clone()
        };

        let my_role = self.my_role_in_active_space();
        let role_icon = match my_role {
            Role::Owner => Icon::Crown.view(11.0, p.status_idle),
            Role::Admin => Icon::Shield.view(11.0, p.accent),
            Role::Member => Icon::Users.view(11.0, p.text_muted),
        };

        let mut meta = Row::new().spacing(6).align_y(Alignment::Center);
        meta = meta.push(text(&pr.handle).size(13).color(p.text_secondary));
        if !pr.pronouns.trim().is_empty() {
            meta = meta.push(text(format!("• {}", pr.pronouns.trim())).size(13).color(p.text_secondary));
        }
        meta = meta.push(
            container(
                row![
                    role_icon,
                    text(my_role.label())
                        .size(11)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding([2, 6])
            .style(popout_group_style(p)),
        );

        let mut card_body = Column::new().spacing(10).padding(Padding {
            top: 4.0,
            right: 16.0,
            bottom: 18.0,
            left: 16.0,
        });

        card_body = card_body
            .push(text(shown_name).size(22).font(BOLD).color(p.text_primary))
            .push(meta)
            .push(
                container(
                    row![
                        Icon::Shield.view(13.0, p.accent),
                        Icon::Signal.view(13.0, p.status_online),
                        Icon::Crown.view(13.0, p.status_idle),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([4, 8])
                .style(popout_group_style(p)),
            )
            .push(
                row![
                    button(
                        row![
                            Icon::MessageSquare.view(13.0, Color::WHITE),
                            text("Message").size(13).font(SEMIBOLD),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([7, 16])
                    .style(primary_button(p)),
                    button(Icon::UserPlus.view(14.0, p.text_primary))
                        .padding([7, 9])
                        .on_press(Message::CopyMyFriendCode)
                        .style(settings_edit_button(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );

        if !pr.bio.trim().is_empty() {
            card_body = card_body.push(
                column![
                    text("Bio").size(12).font(SEMIBOLD).color(p.text_muted),
                    text(pr.bio.trim().to_string())
                        .size(13)
                        .color(p.text_secondary),
                ]
                .spacing(3),
            );
        }

        card_body = card_body.push(
            column![
                text("Member Since")
                    .size(12)
                    .font(SEMIBOLD)
                    .color(p.text_muted),
                text(format!("ID {}", self.identity.user_id().short_id()))
                    .size(13)
                    .color(p.text_secondary),
            ]
            .spacing(2),
        );

        // Connections section
        let mut conn_col = Column::new().spacing(6);
        conn_col = conn_col.push(
            row![
                text("Connections")
                    .size(12)
                    .font(SEMIBOLD)
                    .color(p.text_muted),
                horizontal_space(),
                button(text("+ Add").size(11).color(p.accent))
                    .padding([2, 4])
                    .on_press(Message::ToggleAddConnForm)
                    .style(ghost_button(p, false)),
            ]
            .align_y(Alignment::Center),
        );
        for (idx, conn) in self.config.profile_widgets.connections.iter().enumerate() {
            conn_col = conn_col.push(
                row![
                    container(text(conn.service.chars().next().unwrap_or('L').to_string()).size(10).font(BOLD).color(Color::WHITE))
                        .width(Length::Fixed(18.0))
                        .height(Length::Fixed(18.0))
                        .center(Length::Fixed(18.0))
                        .style(pill_badge_style(p.accent)),
                    text(truncate_label(&conn.label, 22))
                        .size(13)
                        .color(p.text_primary),
                    Icon::ExternalLink.view(12.0, p.text_muted),
                    horizontal_space(),
                    button(Icon::Close.view(11.0, p.text_muted))
                        .padding([2, 3])
                        .on_press(Message::RemoveConnection(idx))
                        .style(icon_button(p)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
        if self.adding_conn_open {
            conn_col = conn_col.push(
                column![
                    row![
                        text_input("Service (GitHub)", &self.new_conn_service)
                            .on_input(Message::NewConnServiceChanged)
                            .width(110)
                            .padding([5, 8])
                            .size(12)
                            .style(themed_input(p)),
                        text_input("Handle / link", &self.new_conn_label)
                            .on_input(Message::NewConnLabelChanged)
                            .on_submit(Message::AddConnectionSubmit)
                            .width(Length::Fill)
                            .padding([5, 8])
                            .size(12)
                            .style(themed_input(p)),
                    ]
                    .spacing(6),
                    button(text("Add Connection").size(12).font(SEMIBOLD))
                        .padding([5, 10])
                        .on_press(Message::AddConnectionSubmit)
                        .style(primary_button(p)),
                ]
                .spacing(6),
            );
        }
        card_body = card_body.push(conn_col);

        let full_card = container(column![header_stack, card_body])
            .width(Length::Fixed(316.0))
            .clip(true)
            .style(panel_style(card_bg, Some(p.border), 12.0));

        let center_pane = container(
            scrollable(
                container(full_card)
                    .padding([18, 16])
                    .center_x(Length::Fill),
            )
            .height(Length::Fill)
            .style(discord_scrollable(p)),
        )
        .width(Length::Fixed(348.0))
        .height(Length::Fill)
        .style(panel_style(p.bg_chat, None, 0.0));

        // -------------------------------------------------------------------
        // COLUMN 3: RIGHT WIDGETS BOARD (Board | Activity | Wishlist)
        // -------------------------------------------------------------------
        let tab_bar = container(
            row![
                editor_tab_btn("Board", self.profile_editor_tab == ProfileEditorTab::Board, ProfileEditorTab::Board, p),
                editor_tab_btn("Activity", self.profile_editor_tab == ProfileEditorTab::Activity, ProfileEditorTab::Activity, p),
                editor_tab_btn("Wishlist", self.profile_editor_tab == ProfileEditorTab::Wishlist, ProfileEditorTab::Wishlist, p),
                horizontal_space(),
                button(container(Icon::Close.view(18.0, p.text_muted)).center(Length::Fill))
                    .width(30)
                    .height(30)
                    .padding(0)
                    .on_press(Message::CloseSettings)
                    .style(icon_button(p)),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(48.0))
        .center_y(Length::Fixed(48.0))
        .padding([0, 20])
        .width(Length::Fill);

        let right_body: Element<'_, Message> = match self.profile_editor_tab {
            ProfileEditorTab::Board => self.view_editor_board_tab(p),
            ProfileEditorTab::Activity => self.view_editor_activity_tab(p),
            ProfileEditorTab::Wishlist => self.view_editor_wishlist_tab(p),
        };

        let right_pane = container(
            column![
                tab_bar,
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(1.0))
                    .style(divider_style(p.border)),
                scrollable(container(right_body).padding(20).width(Length::Fill))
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
                center_pane,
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

    fn view_editor_board_tab(&self, p: Palette) -> Element<'_, Message> {
        let widgets = &self.config.profile_widgets;
        let mut col = Column::new().spacing(16).width(Length::Fill);

        col = col.push(
            row![
                text("Your Widgets")
                    .size(15)
                    .font(SEMIBOLD)
                    .color(p.text_primary),
                horizontal_space(),
                button(text("+ Add Widget").size(12).font(SEMIBOLD))
                    .padding([6, 12])
                    .on_press(Message::ToggleAddWidgetGameForm)
                    .style(settings_edit_button(p)),
            ]
            .align_y(Alignment::Center),
        );

        if self.adding_widget_game_open {
            col = col.push(
                container(
                    row![
                        text_input("Add game to board...", &self.new_widget_game_input)
                            .on_input(Message::NewWidgetGameInputChanged)
                            .on_submit(Message::AddLikedOrWishlistGameSubmit)
                            .padding([7, 10])
                            .size(13)
                            .width(Length::Fill)
                            .style(themed_input(p)),
                        button(text("Add").size(13).font(SEMIBOLD))
                            .padding([7, 14])
                            .on_press(Message::AddLikedOrWishlistGameSubmit)
                            .style(primary_button(p)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding(12)
                .width(Length::Fill)
                .style(settings_section_card_style(p)),
            );
        }

        // Games I Like card
        let mut liked_grid = Row::new().spacing(8).align_y(Alignment::Center);
        if widgets.liked_games.is_empty() {
            liked_grid = liked_grid.push(
                text("Click + to add games you like.")
                    .size(13)
                    .color(p.text_muted),
            );
        } else {
            for (idx, g) in widgets.liked_games.iter().take(4).enumerate() {
                let tile_color = game_tile_color(g);
                liked_grid = liked_grid.push(
                    container(
                        column![
                            container(text(g.chars().take(2).collect::<String>().to_uppercase()).size(16).font(BOLD).color(Color::WHITE))
                                .width(Length::Fixed(86.0))
                                .height(Length::Fixed(64.0))
                                .center(Length::Fixed(86.0))
                                .style(top_rounded_style(tile_color, 8.0)),
                            row![
                                text(truncate_label(g, 9)).size(11).color(p.text_primary),
                                horizontal_space(),
                                button(Icon::Close.view(10.0, p.text_muted))
                                    .padding([1, 2])
                                    .on_press(Message::RemoveLikedGame(idx))
                                    .style(icon_button(p)),
                            ]
                            .padding([4, 6])
                            .align_y(Alignment::Center),
                        ],
                    )
                    .width(Length::Fixed(86.0))
                    .style(widget_tag_chip_style(p)),
                );
            }
        }

        col = col.push(
            container(
                column![
                    row![
                        column![
                            text("Games I Like")
                                .size(14)
                                .font(SEMIBOLD)
                                .color(p.text_primary),
                            text("Add up to 20 games").size(12).color(p.text_muted),
                        ]
                        .spacing(1),
                        horizontal_space(),
                        button(Icon::Plus.view(15.0, p.text_muted))
                            .padding([4, 6])
                            .on_press(Message::ToggleAddWidgetGameForm)
                            .style(icon_button(p)),
                    ]
                    .align_y(Alignment::Center),
                    liked_grid,
                ]
                .spacing(12),
            )
            .padding(16)
            .width(Length::Fill)
            .style(settings_section_card_style(p)),
        );

        // Favourite Game card with interactive tag chips
        let fav_name = widgets
            .favourite_game
            .as_deref()
            .or_else(|| self.config.registered_games.first().map(|g| g.name.as_str()));

        let mut tags_row = Row::new().spacing(6).align_y(Alignment::Center);
        for (idx, tag) in widgets.favourite_tags.iter().take(4).enumerate() {
            tags_row = tags_row.push(
                container(
                    row![
                        text(truncate_label(tag, 14))
                            .size(11)
                            .color(p.text_secondary),
                        button(Icon::Close.view(10.0, p.text_muted))
                            .padding([0, 2])
                            .on_press(Message::RemoveFavouriteTag(idx))
                            .style(icon_button(p)),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([3, 8])
                .style(widget_tag_chip_style(p)),
            );
        }
        tags_row = tags_row.push(
            button(text("+ Tags").size(11).color(p.text_muted))
                .padding([3, 8])
                .on_press(Message::ToggleAddTagForm)
                .style(settings_edit_button(p)),
        );

        let mut fav_col = Column::new().spacing(10);
        fav_col = fav_col.push(
            row![
                column![
                    text("Favourite Game")
                        .size(14)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                    text("Choose 1 game").size(12).color(p.text_muted),
                ]
                .spacing(1),
                horizontal_space(),
                button(text("Manage Games").size(11))
                    .padding([4, 9])
                    .on_press(Message::OpenSettings(SettingsTab::RegisteredGames))
                    .style(settings_edit_button(p)),
            ]
            .align_y(Alignment::Center),
        );

        let fav_tile_color = fav_name.map(game_tile_color).unwrap_or(p.accent);
        let fav_initials = fav_name
            .map(|n| n.chars().take(2).collect::<String>().to_uppercase())
            .unwrap_or_else(|| "GG".into());

        fav_col = fav_col.push(
            row![
                container(
                    text(fav_initials)
                        .size(20)
                        .font(BOLD)
                        .color(Color::WHITE),
                )
                .width(Length::Fixed(64.0))
                .height(Length::Fixed(76.0))
                .center(Length::Fixed(64.0))
                .style(panel_style(fav_tile_color, None, 8.0)),
                column![
                    text(fav_name.unwrap_or("Pick a favourite game"))
                        .size(15)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                    text("Let friends know why this is your favourite")
                        .size(12)
                        .color(p.text_muted),
                    tags_row,
                ]
                .spacing(5),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );

        if self.adding_tag_open {
            fav_col = fav_col.push(
                row![
                    text_input("New tag (e.g. Better than you)", &self.new_tag_input)
                        .on_input(Message::NewTagInputChanged)
                        .on_submit(Message::AddFavouriteTagSubmit)
                        .padding([6, 10])
                        .size(12)
                        .width(Length::Fill)
                        .style(themed_input(p)),
                    button(text("Add Tag").size(12).font(SEMIBOLD))
                        .padding([6, 12])
                        .on_press(Message::AddFavouriteTagSubmit)
                        .style(primary_button(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        if !self.config.registered_games.is_empty() && widgets.favourite_game.is_none() {
            let mut pick_row = Row::new().spacing(6);
            for g in self.config.registered_games.iter().take(4) {
                pick_row = pick_row.push(
                    button(text(format!("Pin {}", truncate_label(&g.name, 12))).size(11))
                        .padding([4, 8])
                        .on_press(Message::SetFavouriteGame(g.name.clone()))
                        .style(settings_edit_button(p)),
                );
            }
            fav_col = fav_col.push(pick_row);
        }

        col = col.push(
            container(fav_col)
                .padding(16)
                .width(Length::Fill)
                .style(settings_section_card_style(p)),
        );

        col.into()
    }

    fn view_editor_activity_tab(&self, p: Palette) -> Element<'_, Message> {
        let online_peers = self.live_presences.len();
        let spaces_count = self.spaces.len();
        column![
            text("Live P2P Activity")
                .size(15)
                .font(SEMIBOLD)
                .color(p.text_primary),
            container(
                column![
                    row![
                        text("Detected Game").size(13).color(p.text_muted),
                        horizontal_space(),
                        text(self.detected_game.as_deref().unwrap_or("None"))
                            .size(13)
                            .font(SEMIBOLD)
                            .color(p.text_primary),
                    ],
                    row![
                        text("Joined Spaces / DMs").size(13).color(p.text_muted),
                        horizontal_space(),
                        text(format!("{spaces_count}")).size(13).color(p.text_primary),
                    ],
                    row![
                        text("Online Peers (5s Heartbeat)").size(13).color(p.text_muted),
                        horizontal_space(),
                        text(format!("{online_peers}")).size(13).color(p.status_online),
                    ],
                    row![
                        text("Network Status").size(13).color(p.text_muted),
                        horizontal_space(),
                        text(&self.net_status).size(13).color(p.text_secondary),
                    ],
                ]
                .spacing(10),
            )
            .padding(16)
            .width(Length::Fill)
            .style(settings_section_card_style(p)),
            button(text("Open Registered Games").size(13).font(SEMIBOLD))
                .padding([8, 14])
                .on_press(Message::OpenSettings(SettingsTab::RegisteredGames))
                .style(settings_edit_button(p)),
        ]
        .spacing(14)
        .into()
    }

    fn view_editor_wishlist_tab(&self, p: Palette) -> Element<'_, Message> {
        let list = &self.config.profile_widgets.wishlist_games;
        let mut col = Column::new().spacing(14).width(Length::Fill);

        col = col.push(
            row![
                text("Want to Play")
                    .size(15)
                    .font(SEMIBOLD)
                    .color(p.text_primary),
                horizontal_space(),
                button(text("+ Add Game").size(12).font(SEMIBOLD))
                    .padding([6, 12])
                    .on_press(Message::ToggleAddWidgetGameForm)
                    .style(settings_edit_button(p)),
            ]
            .align_y(Alignment::Center),
        );

        if self.adding_widget_game_open {
            col = col.push(
                container(
                    row![
                        text_input("Game you want to play...", &self.new_widget_game_input)
                            .on_input(Message::NewWidgetGameInputChanged)
                            .on_submit(Message::AddLikedOrWishlistGameSubmit)
                            .padding([7, 10])
                            .size(13)
                            .width(Length::Fill)
                            .style(themed_input(p)),
                        button(text("Add").size(13).font(SEMIBOLD))
                            .padding([7, 14])
                            .on_press(Message::AddLikedOrWishlistGameSubmit)
                            .style(primary_button(p)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding(12)
                .width(Length::Fill)
                .style(settings_section_card_style(p)),
            );
        }

        if list.is_empty() {
            col = col.push(
                container(
                    text("Your wishlist is empty. Add games you want to play with friends!")
                        .size(13)
                        .color(p.text_muted),
                )
                .padding(18)
                .width(Length::Fill)
                .style(settings_section_card_style(p)),
            );
        } else {
            for (idx, g) in list.iter().enumerate() {
                col = col.push(
                    container(
                        row![
                            container(
                                text(g.chars().take(2).collect::<String>().to_uppercase())
                                    .size(12)
                                    .font(BOLD)
                                    .color(Color::WHITE),
                            )
                            .width(Length::Fixed(34.0))
                            .height(Length::Fixed(34.0))
                            .center(Length::Fixed(34.0))
                            .style(panel_style(game_tile_color(g), None, 6.0)),
                            text(g).size(14).font(SEMIBOLD).color(p.text_primary),
                            horizontal_space(),
                            button(Icon::Trash.view(14.0, p.text_muted))
                                .padding([4, 6])
                                .on_press(Message::RemoveWishlistGame(idx))
                                .style(icon_button(p)),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .padding(12)
                    .width(Length::Fill)
                    .style(settings_section_card_style(p)),
                );
            }
        }

        col.into()
    }
}

fn editor_tab_btn<'a>(
    label: &'static str,
    active: bool,
    tab: ProfileEditorTab,
    p: Palette,
) -> Element<'a, Message> {
    button(
        column![
            text(label)
                .size(14)
                .font(if active { SEMIBOLD } else { iced::Font::DEFAULT })
                .color(if active { Color::WHITE } else { p.text_muted }),
            container(text(""))
                .width(Length::Fixed(42.0))
                .height(Length::Fixed(2.0))
                .style(divider_style(if active {
                    Color::WHITE
                } else {
                    Color::TRANSPARENT
                })),
        ]
        .spacing(4)
        .align_x(Alignment::Center),
    )
    .padding([4, 2])
    .on_press(Message::SelectProfileEditorTab(tab))
    .style(ghost_button(p, false))
    .into()
}

fn game_tile_color(name: &str) -> Color {
    const COLORS: &[(u8, u8, u8)] = &[
        (0x58, 0x65, 0xF2),
        (0x23, 0xA5, 0x5A),
        (0xEB, 0x45, 0x9E),
        (0xF0, 0xB2, 0x32),
        (0xED, 0x42, 0x45),
        (0x00, 0xA8, 0xFC),
    ];
    let hash = name.bytes().fold(2166136261u32, |acc, b| {
        acc.wrapping_mul(16777619) ^ (b as u32)
    });
    let (r, g, b) = COLORS[(hash as usize) % COLORS.len()];
    Color::from_rgb8(r, g, b)
}
