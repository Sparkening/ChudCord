use chudcord_core::{
    model::{ChatMessage, Role},
    theme::MessageDensity,
};
use chrono::{Local, TimeZone};
use iced::{
    alignment,
    widget::{
        button, column, container, image, markdown, mouse_area, opaque, row, scrollable, stack,
        text, text_input, Column, Row,
    },
    Alignment, Color, ContentFit, Element, Length, Padding,
};

use crate::{
    app::{ActiveOverlay, ChudCordApp, Message, ProfilePopoutAnchor, CHAT_SCROLL_ID},
    icons::Icon,
    palette::{
        circle_badge_style, composer_box_style, discord_message_row_style, discord_scrollable,
        divider_style, elevated_card_style, floating_toolbar_style, ghost_button, icon_button,
        panel_style, pill_badge_style, primary_button, reaction_pill, themed_input,
        transparent_input, user_accent_color, Palette, BOLD, SEMIBOLD,
    },
    views::{horizontal_space, presence_color, truncate_label},
};

const QUICK_EMOJIS: &[&str] = &[
    "👍", "🔥", "😂", "❤️", "💀", "🚀", "👀", "🎉", "🫡", "💯", "🤝", "😤", "🧠", "⚡", "🎮", "🎧",
    "🖥️", "🦀", "✨", "😎", "🤔", "😢", "👏", "🙌",
];

impl ChudCordApp {
    pub fn view_chat_area(&self, p: Palette) -> Element<'_, Message> {
        let is_dm = self.active_space().map_or(false, |s| s.is_dm);
        let dm_peer = self.active_space().and_then(|s| self.dm_peer(s));
        let dm_name = self
            .active_space()
            .map(|s| self.dm_title(s))
            .unwrap_or_else(|| "Direct Message".into());
        let ch_name = self
            .active_channel()
            .map(|c| c.name.as_str())
            .unwrap_or("channel");
        let ch_topic = self
            .active_channel()
            .map(|c| c.topic.as_str())
            .unwrap_or("");

        // -------------------------------------------------------------------
        // 48px TOP HEADER
        // -------------------------------------------------------------------
        let mut left_header = Row::new().spacing(8).align_y(Alignment::Center);
        if is_dm {
            left_header = left_header
                .push(Icon::AtSign.view(20.0, p.text_muted))
                .push(
                    text(dm_name.clone())
                        .size(16)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                );
            if let Some(peer) = dm_peer {
                let pres = self.presence_of(peer);
                left_header = left_header.push(
                    container(text(""))
                        .width(Length::Fixed(10.0))
                        .height(Length::Fixed(10.0))
                        .style(pill_badge_style(presence_color(pres, p))),
                );
            }
        } else {
            left_header = left_header
                .push(Icon::Hash.view(24.0, p.text_muted))
                .push(
                    text(ch_name)
                        .size(16)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                )
                .push(
                    container(text(""))
                        .width(Length::Fixed(1.0))
                        .height(Length::Fixed(24.0))
                        .style(divider_style(Color::from_rgb8(0x3F, 0x41, 0x47))),
                );

            if self.editing_topic {
                left_header = left_header
                    .push(
                        text_input("Set channel topic...", &self.topic_draft)
                            .on_input(Message::TopicDraftChanged)
                            .on_submit(Message::SaveTopic)
                            .size(13)
                            .padding([4, 8])
                            .width(Length::Fixed(260.0))
                            .style(themed_input(p)),
                    )
                    .push(
                        button(text("Save").size(12).font(SEMIBOLD))
                            .padding([4, 10])
                            .on_press(Message::SaveTopic)
                            .style(primary_button(p)),
                    )
                    .push(
                        button(Icon::Close.view(14.0, p.text_muted))
                            .padding([4, 6])
                            .on_press(Message::CancelEditTopic)
                            .style(icon_button(p)),
                    );
            } else {
                let topic_display = if ch_topic.is_empty() {
                    "Add a topic".to_string()
                } else {
                    truncate_label(ch_topic, 80)
                };
                left_header = left_header.push(
                    button(
                        text(topic_display)
                            .size(14)
                            .color(p.text_muted)
                            .wrapping(text::Wrapping::None),
                    )
                    .padding([4, 6])
                    .on_press(Message::StartEditTopic)
                    .style(ghost_button(p, false)),
                );
            }
        }

        let mut right_header = Row::new().spacing(8).align_y(Alignment::Center);

        if is_dm {
            if let Some(peer) = dm_peer {
                right_header = right_header.push(
                    button(Icon::Phone.view(18.0, p.text_secondary))
                        .padding([5, 7])
                        .on_press(Message::CallUser(peer))
                        .style(icon_button(p)),
                );
            }
        } else {
            right_header = right_header.push(
                button(Icon::Users.view(
                    18.0,
                    if self.config.general.show_member_list {
                        p.text_primary
                    } else {
                        p.text_muted
                    },
                ))
                .padding([5, 7])
                .on_press(Message::ToggleMemberList)
                .style(ghost_button(p, self.config.general.show_member_list)),
            );
        }

        right_header = right_header.push(
            text_input("Search", &self.search_query)
                .on_input(Message::SearchQueryChanged)
                .width(Length::Fixed(144.0))
                .size(13)
                .padding([4, 8])
                .style(themed_input(p)),
        );

        let top_bar = container(
            row![left_header, horizontal_space(), right_header]
                .align_y(Alignment::Center)
                .spacing(10),
        )
        .height(Length::Fixed(48.0))
        .center_y(Length::Fixed(48.0))
        .padding([0, 16])
        .width(Length::Fill)
        .style(panel_style(p.bg_chat, None, 0.0));

        // -------------------------------------------------------------------
        // GUARD: No active channel yet (e.g. DM syncing)
        // -------------------------------------------------------------------
        let main_chat_col: Element<'_, Message> = if self.active_channel_id.is_none() {
            container(
                column![
                    text("Waiting for this conversation to sync from your peer...")
                        .size(15)
                        .color(p.text_muted),
                    button(
                        row![
                            Icon::Sync.view(14.0, Color::WHITE),
                            text("Sync Now").size(13).font(SEMIBOLD),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([8, 16])
                    .on_press(Message::TriggerManualSync)
                    .style(primary_button(p)),
                ]
                .spacing(12)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center(Length::Fill)
            .into()
        } else {
            let is_searching = !self.search_query.trim().is_empty();
            let display_list: &[ChatMessage] = if is_searching {
                &self.search_results
            } else {
                &self.messages
            };

            let top_glide = if self.config.general.reduced_motion {
                0.0
            } else {
                self.tab_anim
                    .interpolate_with(|t| (1.0 - t) * 10.0, self.anim_now)
            };

            let mut feed = Column::new()
                .spacing(0)
                .padding(Padding {
                    top: 16.0 + top_glide,
                    right: 0.0,
                    bottom: 16.0,
                    left: 0.0,
                })
                .width(Length::Fill);

            if is_searching {
                feed = feed.push(
                    container(
                        container(
                            row![
                                Icon::Search.view(14.0, p.accent),
                                text(format!(
                                    "Search results for \"{}\" ({} match(es))",
                                    self.search_query,
                                    self.search_results.len()
                                ))
                                .size(13)
                                .color(p.text_primary),
                                horizontal_space(),
                                button(text("Clear").size(12))
                                    .on_press(Message::ClearSearch)
                                    .style(ghost_button(p, false))
                                    .padding([3, 8]),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        )
                        .padding([8, 12])
                        .width(Length::Fill)
                        .style(panel_style(p.bg_sidebar, Some(p.border), 6.0)),
                    )
                    .padding([0, 16]),
                );
            } else {
                // Discord Channel / DM Welcome Hero at top of history
                let hero: Element<'_, Message> = if is_dm {
                    let av: Element<'_, Message> = if let Some(peer) = dm_peer {
                        let blob = self
                            .profiles
                            .get(&peer)
                            .and_then(|pr| pr.avatar_blob.as_ref());
                        self.view_avatar(peer, blob, 80.0, false, p)
                    } else {
                        container(Icon::AtSign.view(40.0, Color::WHITE))
                            .width(Length::Fixed(80.0))
                            .height(Length::Fixed(80.0))
                            .center(Length::Fixed(80.0))
                            .style(circle_badge_style(Color::from_rgb8(0x41, 0x43, 0x4A), None))
                            .into()
                    };
                    column![
                        av,
                        text(dm_name.clone())
                            .size(32)
                            .font(BOLD)
                            .color(p.text_primary),
                        text(format!(
                            "This is the beginning of your direct message history with @{dm_name}."
                        ))
                        .size(16)
                        .color(p.text_muted),
                    ]
                    .spacing(8)
                    .into()
                } else {
                    column![
                        container(Icon::Hash.view(40.0, Color::WHITE))
                            .width(Length::Fixed(68.0))
                            .height(Length::Fixed(68.0))
                            .center(Length::Fixed(68.0))
                            .style(circle_badge_style(Color::from_rgb8(0x41, 0x43, 0x4A), None)),
                        text(format!("Welcome to #{ch_name}!"))
                            .size(32)
                            .font(BOLD)
                            .color(p.text_primary),
                        text(format!("This is the start of the #{ch_name} channel."))
                            .size(16)
                            .color(p.text_muted),
                    ]
                    .spacing(8)
                    .into()
                };

                feed = feed.push(
                    container(hero)
                        .padding(Padding {
                            top: 16.0,
                            right: 16.0,
                            bottom: 16.0,
                            left: 16.0,
                        })
                        .width(Length::Fill),
                );
            }

            if display_list.is_empty() && is_searching {
                feed = feed.push(
                    container(
                        text("No matching messages found.")
                            .size(14)
                            .color(p.text_muted),
                    )
                    .padding([24, 16]),
                );
            } else {
                let mut prev_date: Option<chrono::NaiveDate> = None;
                for (idx, msg) in display_list.iter().enumerate() {
                    let msg_date = Local
                        .timestamp_millis_opt(msg.created_at_ms)
                        .single()
                        .map(|dt| dt.date_naive());

                    let date_changed = msg_date != prev_date;
                    if date_changed {
                        if let Some(d) = msg_date {
                            let label = d.format("%B %-d, %Y").to_string();
                            feed = feed.push(
                                container(
                                    row![
                                        container(text(""))
                                            .width(Length::Fill)
                                            .height(Length::Fixed(1.0))
                                            .style(divider_style(Color::from_rgb8(
                                                0x3F, 0x41, 0x47
                                            ))),
                                        text(label)
                                            .size(12)
                                            .font(SEMIBOLD)
                                            .color(p.text_muted),
                                        container(text(""))
                                            .width(Length::Fill)
                                            .height(Length::Fixed(1.0))
                                            .style(divider_style(Color::from_rgb8(
                                                0x3F, 0x41, 0x47
                                            ))),
                                    ]
                                    .spacing(8)
                                    .align_y(Alignment::Center),
                                )
                                .padding(Padding {
                                    top: 16.0,
                                    right: 16.0,
                                    bottom: 8.0,
                                    left: 16.0,
                                })
                                .width(Length::Fill),
                            );
                        }
                        prev_date = msg_date;
                    }

                    let grouped = if idx > 0
                        && !date_changed
                        && msg.reply_to.is_none()
                        && !is_searching
                    {
                        let prev = &display_list[idx - 1];
                        prev.author_id == msg.author_id
                            && (msg.created_at_ms - prev.created_at_ms).abs() < 420_000
                    } else {
                        false
                    };
                    feed = feed.push(self.view_message_row(msg, grouped, p));
                }
            }

            // ---------------------------------------------------------------
            // COMPOSER (#383A40 bar, no send button, typing bar underneath)
            // ---------------------------------------------------------------
            let mut composer_area = Column::new()
                .spacing(6)
                .padding(Padding {
                    top: 0.0,
                    right: 16.0,
                    bottom: 0.0,
                    left: 16.0,
                })
                .width(Length::Fill);

            // Emoji picker popover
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
                                text("Pick an Emoji")
                                    .size(12)
                                    .font(SEMIBOLD)
                                    .color(p.text_secondary),
                                horizontal_space(),
                                button(Icon::Close.view(13.0, p.text_muted))
                                    .on_press(Message::ToggleEmojiPicker(None))
                                    .style(icon_button(p))
                                    .padding([2, 4]),
                            ]
                            .align_y(Alignment::Center),
                            grid,
                        ]
                        .spacing(6),
                    )
                    .padding(10)
                    .style(elevated_card_style(p.bg_sidebar, p.border, 8.0)),
                );
            }

            if let Some(ref reply_id) = self.replying_to {
                let preview = self
                    .messages
                    .iter()
                    .find(|m| &m.id == reply_id)
                    .map(|m| format!("Replying to {}", self.display_name_for(m.author_id)))
                    .unwrap_or_else(|| "Replying to message".into());
                composer_area = composer_area.push(
                    container(
                        row![
                            Icon::Reply.view(13.0, p.accent),
                            text(preview).size(13).color(p.text_secondary),
                            horizontal_space(),
                            button(Icon::Close.view(13.0, p.text_muted))
                                .on_press(Message::CancelReply)
                                .style(icon_button(p))
                                .padding([2, 5]),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([6, 12])
                    .width(Length::Fill)
                    .style(panel_style(p.bg_sidebar, None, 8.0)),
                );
            }

            if self.editing_message_id.is_some() {
                composer_area = composer_area.push(
                    container(
                        row![
                            Icon::Edit.view(13.0, p.accent),
                            text("Editing message — Enter to save, Esc to cancel")
                                .size(13)
                                .color(p.accent),
                            horizontal_space(),
                            button(text("Cancel").size(12))
                                .on_press(Message::CancelEdit)
                                .style(ghost_button(p, false))
                                .padding([2, 7]),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([6, 12])
                    .width(Length::Fill)
                    .style(panel_style(p.bg_sidebar, None, 8.0)),
                );
            }

            if !self.pending_attachments.is_empty() {
                let mut att_row = Row::new().spacing(8);
                for (idx, att) in self.pending_attachments.iter().enumerate() {
                    att_row = att_row.push(
                        container(
                            row![
                                Icon::Folder.view(14.0, p.accent),
                                text(format!(
                                    "{} ({:.1} KB)",
                                    truncate_label(&att.filename, 22),
                                    att.size_bytes as f64 / 1024.0
                                ))
                                .size(12)
                                .color(p.text_primary),
                                button(Icon::Close.view(12.0, p.text_muted))
                                    .on_press(Message::RemovePendingAttachment(idx))
                                    .style(icon_button(p))
                                    .padding([2, 4]),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .padding([6, 10])
                        .style(panel_style(p.bg_sidebar, Some(p.border), 8.0)),
                    );
                }
                composer_area = composer_area.push(att_row);
            }

            let placeholder = if is_dm {
                format!("Message @{dm_name}")
            } else {
                format!("Message #{ch_name}")
            };

            let plus_btn = button(
                container(Icon::Plus.view(14.0, p.bg_input))
                    .width(Length::Fixed(24.0))
                    .height(Length::Fixed(24.0))
                    .center(Length::Fixed(24.0))
                    .style(circle_badge_style(p.text_muted, None)),
            )
            .padding(0)
            .on_press(Message::PickAttachment)
            .style(ghost_button(p, false));

            let composer_bar = container(
                row![
                    plus_btn,
                    text_input(&placeholder, &self.composer_text)
                        .on_input(Message::ComposerChanged)
                        .on_submit(Message::SendMessage)
                        .size(self.active_theme.typography.base_size)
                        .padding([11, 8])
                        .width(Length::Fill)
                        .style(transparent_input(p)),
                    button(Icon::Smile.view(20.0, p.text_muted))
                        .on_press(Message::ToggleEmojiPicker(None))
                        .style(ghost_button(p, self.emoji_picker_target == Some(None)))
                        .padding([6, 8]),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([0, 12])
            .width(Length::Fill)
            .style(composer_box_style(p));

            composer_area = composer_area.push(composer_bar);

            // 24px typing indicator bar under the composer
            let typing_label = self
                .active_channel_id
                .as_ref()
                .map(|cid| {
                    let typers: Vec<String> = self
                        .typing_peers
                        .iter()
                        .filter(|((c, _), _)| c == cid)
                        .map(|((_, uid), _)| self.display_name_for(*uid))
                        .collect();
                    if typers.is_empty() {
                        String::new()
                    } else if typers.len() == 1 {
                        format!("{} is typing...", typers[0])
                    } else {
                        format!("{} are typing...", typers.join(", "))
                    }
                })
                .unwrap_or_default();

            composer_area = composer_area.push(
                container(
                    text(typing_label)
                        .size(12)
                        .font(SEMIBOLD)
                        .color(p.text_secondary),
                )
                .height(Length::Fixed(24.0))
                .center_y(Length::Fixed(24.0))
                .padding([0, 4]),
            );

            column![
                scrollable(feed)
                    .id(CHAT_SCROLL_ID)
                    .anchor_bottom()
                    .height(Length::Fill)
                    .style(discord_scrollable(p)),
                composer_area,
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        };

        let mut body_row = row![main_chat_col].width(Length::Fill).height(Length::Fill);
        let ml_w = if is_dm {
            0.0
        } else {
            self.member_list_anim
                .interpolate(0.0_f32, 240.0_f32, self.anim_now)
        };
        if ml_w >= 2.0 {
            body_row = body_row.push(self.view_member_list(ml_w, p));
        }

        container(
            column![
                top_bar,
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(1.0))
                    .style(divider_style(p.border)),
                body_row,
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
        let hovered = self.hovered_message.as_ref() == Some(&msg.id);
        let highlighted = self.replying_to.as_ref() == Some(&msg.id);
        let author_name = self.display_name_for(msg.author_id);
        let is_mine = msg.author_id == self.identity.user_id();
        let member_role = self
            .members
            .iter()
            .find(|m| m.user_id == msg.author_id)
            .map(|m| m.role);
        let is_owner = self
            .active_space()
            .map_or(false, |s| !s.is_dm && s.owner_id == msg.author_id)
            || member_role == Some(Role::Owner);

        let (full_ts, short_ts) = format_discord_timestamps(msg.created_at_ms);
        let edited_tag = if msg.edited_at_ms.is_some() {
            " (edited)"
        } else {
            ""
        };
        let avatar_blob = self
            .profiles
            .get(&msg.author_id)
            .and_then(|pr| pr.avatar_blob.as_ref());

        let mut content_col = Column::new().spacing(3).width(Length::Fill);

        // Reply snippet
        if let Some(ref reply_id) = msg.reply_to {
            let reply_snippet = self
                .messages
                .iter()
                .find(|m| &m.id == reply_id)
                .map(|m| {
                    format!(
                        "{}: {}",
                        self.display_name_for(m.author_id),
                        truncate_label(&m.content, 72)
                    )
                })
                .unwrap_or_else(|| "Original message was deleted".into());
            content_col = content_col.push(
                row![
                    Icon::Reply.view(12.0, p.text_muted),
                    text(reply_snippet).size(12).color(p.text_muted),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }

        // Author header (only on ungrouped messages)
        if !grouped {
            let name_color = if is_owner {
                p.status_idle
            } else {
                user_accent_color(msg.author_id)
            };
            let mut name_row = Row::new().spacing(6).align_y(Alignment::Center);
            name_row = name_row.push(
                button(
                    text(author_name)
                        .size(16)
                        .font(SEMIBOLD)
                        .color(name_color),
                )
                .on_press(Message::OpenOverlay(ActiveOverlay::ProfilePopout {
                    user_id: msg.author_id,
                    anchor: ProfilePopoutAnchor::Center,
                }))
                .style(ghost_button(p, false))
                .padding([0, 2]),
            );
            if is_owner {
                name_row = name_row.push(Icon::Crown.view(13.0, p.status_idle));
            }
            name_row = name_row.push(
                text(format!("{full_ts}{edited_tag}"))
                    .size(12)
                    .color(p.text_muted),
            );
            content_col = content_col.push(name_row);
        }

        // Markdown body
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
            content_col = content_col.push(body_elem);
        }

        // Inline images + Discord file attachment cards
        if !msg.attachments.is_empty() {
            let mut att_col = Column::new().spacing(6);
            for att in &msg.attachments {
                if att.is_image() {
                    if let Some(handle) = self.image_cache.get(&att.hash) {
                        att_col = att_col.push(
                            button(
                                container(
                                    image(handle.clone())
                                        .width(Length::Fixed(360.0))
                                        .content_fit(ContentFit::Contain),
                                )
                                .style(panel_style(p.bg_surface, Some(p.border), 8.0))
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
                let size_str = format_bytes(att.size_bytes);
                let sub = if cached {
                    format!("{size_str} • Ready")
                } else {
                    format!("{size_str} • Click to fetch P2P")
                };
                att_col = att_col.push(
                    container(
                        row![
                            Icon::Folder.view(24.0, p.accent),
                            column![
                                text(truncate_label(&att.filename, 36))
                                    .size(14)
                                    .font(SEMIBOLD)
                                    .color(Color::from_rgb8(0x00, 0xA8, 0xFC)),
                                text(sub).size(12).color(p.text_muted),
                            ]
                            .spacing(2),
                            horizontal_space(),
                            button(Icon::Download.view(16.0, p.text_secondary))
                                .padding([6, 8])
                                .on_press(Message::SaveAttachment(att.clone()))
                                .style(icon_button(p)),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fixed(400.0))
                    .padding([10, 14])
                    .style(panel_style(p.bg_sidebar, Some(p.border), 8.0)),
                );
            }
            content_col = content_col.push(att_col);
        }

        // Reaction pills (+ small add-reaction button when hovered)
        if !msg.reactions.is_empty() {
            let mut react_row = Row::new().spacing(6).align_y(Alignment::Center);
            let me = self.identity.user_id();
            for (emoji, users) in &msg.reactions {
                let reacted = users.contains(&me);
                react_row = react_row.push(
                    button(text(format!("{emoji} {}", users.len())).size(12))
                        .on_press(Message::ToggleReaction(msg.id.clone(), emoji.clone()))
                        .style(reaction_pill(p, reacted))
                        .padding([3, 8]),
                );
            }
            if hovered {
                react_row = react_row.push(
                    button(Icon::Smile.view(13.0, p.text_muted))
                        .on_press(Message::ToggleEmojiPicker(Some(msg.id.clone())))
                        .style(reaction_pill(p, false))
                        .padding([4, 7]),
                );
            }
            content_col = content_col.push(react_row);
        }

        // 72px left gutter
        let compact = self.active_theme.layout.density == MessageDensity::Compact;
        let left_gutter: Element<'a, Message> = if compact {
            container(
                text(if grouped && !hovered {
                    String::new()
                } else {
                    short_ts.clone()
                })
                .size(11)
                .color(p.text_muted),
            )
            .width(Length::Fixed(72.0))
            .center_x(Length::Fixed(72.0))
            .into()
        } else if grouped {
            container(
                text(if hovered { short_ts } else { String::new() })
                    .size(11)
                    .color(p.text_muted),
            )
            .width(Length::Fixed(72.0))
            .center_x(Length::Fixed(72.0))
            .padding(Padding {
                top: 3.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            })
            .into()
        } else {
            container(
                button(self.view_avatar(msg.author_id, avatar_blob, 40.0, false, p))
                    .padding(0)
                    .on_press(Message::OpenOverlay(ActiveOverlay::ProfilePopout {
                        user_id: msg.author_id,
                        anchor: ProfilePopoutAnchor::Center,
                    }))
                    .style(ghost_button(p, false)),
            )
            .width(Length::Fixed(72.0))
            .padding(Padding {
                top: 2.0,
                right: 0.0,
                bottom: 0.0,
                left: 16.0,
            })
            .into()
        };

        let top_pad = if grouped || compact { 2.0 } else { 16.0 };
        let base_row = container(row![left_gutter, content_col].align_y(Alignment::Start))
            .padding(Padding {
                top: top_pad,
                right: 48.0,
                bottom: 2.0,
                left: 0.0,
            })
            .width(Length::Fill)
            .style(discord_message_row_style(p, hovered, highlighted));

        let interactive_row: Element<'a, Message> = if hovered {
            let mut tb = Row::new().spacing(0).align_y(Alignment::Center);
            for &em in &["👍", "😂", "🔥"] {
                tb = tb.push(
                    button(container(text(em).size(15)).center(Length::Fill))
                        .width(32)
                        .height(32)
                        .padding(0)
                        .on_press(Message::ToggleReaction(msg.id.clone(), em.to_string()))
                        .style(icon_button(p)),
                );
            }
            tb = tb
                .push(
                    button(
                        container(Icon::Smile.view(16.0, p.text_secondary)).center(Length::Fill),
                    )
                    .width(32)
                    .height(32)
                    .padding(0)
                    .on_press(Message::ToggleEmojiPicker(Some(msg.id.clone())))
                    .style(icon_button(p)),
                )
                .push(
                    button(
                        container(Icon::Reply.view(16.0, p.text_secondary)).center(Length::Fill),
                    )
                    .width(32)
                    .height(32)
                    .padding(0)
                    .on_press(Message::StartReply(msg.id.clone()))
                    .style(icon_button(p)),
                )
                .push(
                    button(
                        container(Icon::Copy.view(16.0, p.text_secondary)).center(Length::Fill),
                    )
                    .width(32)
                    .height(32)
                    .padding(0)
                    .on_press(Message::CopyText(msg.content.clone()))
                    .style(icon_button(p)),
                );
            if is_mine {
                tb = tb
                    .push(
                        button(
                            container(Icon::Edit.view(16.0, p.text_secondary))
                                .center(Length::Fill),
                        )
                        .width(32)
                        .height(32)
                        .padding(0)
                        .on_press(Message::StartEdit(msg.id.clone(), msg.content.clone()))
                        .style(icon_button(p)),
                    )
                    .push(
                        button(
                            container(Icon::Trash.view(16.0, p.danger)).center(Length::Fill),
                        )
                        .width(32)
                        .height(32)
                        .padding(0)
                        .on_press(Message::DeleteMessage(msg.id.clone()))
                        .style(icon_button(p)),
                    );
            }

            let toolbar = opaque(
                container(tb)
                    .padding(2)
                    .style(floating_toolbar_style(p)),
            );

            stack![
                base_row,
                container(toolbar)
                    .width(Length::Fill)
                    .align_x(alignment::Horizontal::Right)
                    .padding(Padding {
                        top: 0.0,
                        right: 16.0,
                        bottom: 0.0,
                        left: 0.0,
                    }),
            ]
            .into()
        } else {
            base_row.into()
        };

        mouse_area(interactive_row)
            .on_enter(Message::HoverMessage(Some(msg.id.clone())))
            .on_exit(Message::UnhoverMessage(msg.id.clone()))
            .into()
    }
}

fn format_discord_timestamps(ms: i64) -> (String, String) {
    let Some(dt) = Local.timestamp_millis_opt(ms).single() else {
        return (String::new(), String::new());
    };
    let short = dt.format("%H:%M").to_string();
    let today = Local::now().date_naive();
    let msg_date = dt.date_naive();
    let full = if msg_date == today {
        format!("Today at {short}")
    } else if Some(msg_date) == today.pred_opt() {
        format!("Yesterday at {short}")
    } else {
        dt.format("%d/%m/%Y %H:%M").to_string()
    };
    (full, short)
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}
