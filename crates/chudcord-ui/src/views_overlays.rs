use chudcord_core::{
    identity::UserId,
    model::{AttachmentRef, BlobHash, ChannelKind, PresenceStatus, Role},
};
use chudcord_media::CapturedThumbnail;
use chudcord_net::VoiceParticipantState;
use chrono::{Local, TimeZone};
use iced::{
    widget::{
        button, column, container, image, row, scrollable, slider, stack, text, text_input,
        toggler, Column, Row,
    },
    Alignment, Color, ContentFit, Element, Length, Padding,
};

use crate::{
    app::{
        ActiveOverlay, ChudCordApp, Message, SettingsTab, SharePickerTab, SpaceModalTab,
    },
    icons::Icon,
    palette::{
        avatar_cutout_ring_style, danger_button, discord_scrollable, divider_style,
        elevated_card_style, ghost_button, hex_color, icon_button, icon_danger_toggle,
        panel_style, pill_badge_style, popout_bubble_style, popout_card_style, popout_group_style,
        popout_row_button, primary_button, rail_button, speaking_tile_style,
        status_cutout_dot_style, surface_button, themed_input, toned_button, ButtonTone, Palette,
        BOLD, SEMIBOLD,
    },
    views::{horizontal_space, presence_color, truncate_label},
};

impl ChudCordApp {
    // -----------------------------------------------------------------------
    // VOICE & 60 FPS SCREEN SHARE STAGE VIEW (Discord Black Stage)
    // -----------------------------------------------------------------------
    pub fn view_voice_stage(&self, p: Palette) -> Element<'_, Message> {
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
                Icon::Volume.view(20.0, Color::WHITE),
                text(vc_name).size(16).font(SEMIBOLD).color(Color::WHITE),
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
                        Icon::Hash.view(14.0, Color::WHITE),
                        text("Open Text Chat").size(12).font(SEMIBOLD),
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
        .height(Length::Fixed(52.0))
        .center_y(Length::Fixed(52.0))
        .padding([0, 20])
        .width(Length::Fill);

        let mut stage_col = Column::new().spacing(16).padding(20).width(Length::Fill);

        // Active streams switcher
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
            strip = strip.push(text("ACTIVE STREAMS:").size(11).font(SEMIBOLD).color(p.text_muted));
            for (uid, title) in &active_streams {
                let watching = self.watching_broadcaster == Some(*uid);
                strip = strip.push(
                    button(
                        row![
                            container(text("LIVE").size(9).font(BOLD).color(Color::WHITE))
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

        // Live Screen Share Video Theater (60 FPS Tile-Delta SIMD)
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
                    .unwrap_or_else(|| "Waiting for Tile-Delta SIMD keyframe...".into());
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
                    .unwrap_or_else(|| "Encoding Tile-Delta SIMD...".into());
                let relay_info = if self.my_stream_relay_active {
                    format!("{} Viewers (2-Hop Relay Tree)", self.my_stream_viewers)
                } else {
                    format!("{} Viewer(s) (Direct P2P)", self.my_stream_viewers)
                };
                (format!("Live: {title}"), stats, relay_info)
            };

            let video_area: Element<'_, Message> =
                if let Some((ref handle, _)) = self.active_video_frame {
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
                            text("Connecting Tile-Delta SIMD P2P stream...")
                                .size(14)
                                .color(p.text_muted),
                        ]
                        .spacing(10)
                        .align_x(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .height(Length::Fixed(360.0))
                    .center(Length::Fill)
                    .into()
                };

            let stream_controls = row![
                container(text("LIVE").size(10).font(BOLD).color(Color::WHITE))
                    .padding([3, 7])
                    .style(pill_badge_style(p.danger)),
                text(title).size(13).font(SEMIBOLD).color(Color::WHITE),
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
                    Icon::Minimize.view(15.0, Color::WHITE)
                } else {
                    Icon::Maximize.view(15.0, Color::WHITE)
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
                    .size(12)
                    .font(SEMIBOLD),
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
            .style(elevated_card_style(
                Color::from_rgb8(0x11, 0x12, 0x14),
                p.border,
                8.0,
            ));

            stage_col = stage_col.push(theater_card);
        }

        // 16:9 Participant Grid (chunks of 3 per row)
        if !self.stream_fullscreen {
            let mut tile_elems: Vec<Element<'_, Message>> = Vec::new();

            // Self 16:9 tile
            let mut my_pill = Row::new().spacing(5).align_y(Alignment::Center);
            my_pill = my_pill.push(
                text(truncate_label(&self.profile_draft.display_name, 18))
                    .size(12)
                    .font(SEMIBOLD)
                    .color(Color::WHITE),
            );
            if self.self_deafened {
                my_pill = my_pill.push(Icon::HeadphonesOff.view(12.0, p.danger));
            } else if self.self_muted {
                my_pill = my_pill.push(Icon::MicOff.view(12.0, p.danger));
            }

            let my_card = container(stack![
                container(self.view_avatar(
                    self.identity.user_id(),
                    self.profile_draft.avatar_blob.as_ref(),
                    80.0,
                    self.self_speaking,
                    p,
                ))
                .width(Length::Fill)
                .height(Length::Fill)
                .center(Length::Fill),
                container(
                    container(my_pill)
                        .padding([4, 8])
                        .style(panel_style(Color::from_rgba(0.0, 0.0, 0.0, 0.60), None, 6.0)),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .align_left(Length::Fill)
                .align_bottom(Length::Fill)
                .padding(8),
            ])
            .width(Length::Fixed(280.0))
            .height(Length::Fixed(158.0))
            .style(speaking_tile_style(p, self.self_speaking));
            tile_elems.push(my_card.into());

            // Remote 16:9 tiles (+ volume slider & Watch button underneath)
            for vp in &peer_list {
                let peer_uid = vp.user_id;
                let speaking = self.speaking_peers.contains(&peer_uid);
                let peer_vol = self.voice_engine.get_peer_volume(peer_uid);
                let peer_muted = self.voice_engine.is_peer_muted(peer_uid);
                let avatar_blob = self
                    .profiles
                    .get(&peer_uid)
                    .and_then(|pr| pr.avatar_blob.as_ref());

                let mut pill_row = Row::new().spacing(5).align_y(Alignment::Center);
                pill_row = pill_row.push(
                    text(truncate_label(&self.display_name_for(peer_uid), 18))
                        .size(12)
                        .font(SEMIBOLD)
                        .color(Color::WHITE),
                );
                if vp.deafened {
                    pill_row = pill_row.push(Icon::HeadphonesOff.view(12.0, p.danger));
                } else if vp.muted {
                    pill_row = pill_row.push(Icon::MicOff.view(12.0, p.danger));
                }

                let card = container(stack![
                    container(self.view_avatar(peer_uid, avatar_blob, 80.0, speaking, p))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center(Length::Fill),
                    container(
                        container(pill_row).padding([4, 8]).style(panel_style(
                            Color::from_rgba(0.0, 0.0, 0.0, 0.60),
                            None,
                            6.0,
                        )),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_left(Length::Fill)
                    .align_bottom(Length::Fill)
                    .padding(8),
                ])
                .width(Length::Fixed(280.0))
                .height(Length::Fixed(158.0))
                .style(speaking_tile_style(p, speaking));

                let mut wrapper = column![
                    card,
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
                        .width(Length::Fill),
                        text(format!("{:.0}%", peer_vol * 100.0))
                            .size(11)
                            .color(p.text_muted),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(Length::Fixed(280.0)),
                ]
                .spacing(6);

                if vp.sharing_screen {
                    let watching = self.watching_broadcaster == Some(peer_uid);
                    wrapper = wrapper.push(
                        button(
                            row![
                                Icon::Eye.view(13.0, Color::WHITE),
                                text(if watching {
                                    "Watching Stream"
                                } else {
                                    "Watch Stream"
                                })
                                .size(12)
                                .font(SEMIBOLD),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fixed(280.0))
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

                tile_elems.push(wrapper.into());
            }

            let mut grid = Column::new().spacing(16).align_x(Alignment::Center);
            let mut iter = tile_elems.into_iter();
            loop {
                let mut r = Row::new().spacing(16).align_y(Alignment::Start);
                let mut count = 0;
                for _ in 0..3 {
                    if let Some(el) = iter.next() {
                        r = r.push(el);
                        count += 1;
                    }
                }
                if count == 0 {
                    break;
                }
                grid = grid.push(r);
            }

            stage_col = stage_col.push(
                container(grid)
                    .width(Length::Fill)
                    .center_x(Length::Fill),
            );
        }

        // Bottom Centered Round 56px Call Control Dock
        let call_dock = container(
            row![
                button(
                    container(if self.self_muted {
                        Icon::MicOff.view(22.0, Color::WHITE)
                    } else {
                        Icon::Mic.view(22.0, Color::WHITE)
                    })
                    .center(Length::Fill),
                )
                .width(56)
                .height(56)
                .padding(0)
                .on_press(Message::ToggleSelfMute)
                .style(rail_button(
                    p,
                    self.self_muted,
                    Some(if self.self_muted {
                        p.danger
                    } else {
                        p.bg_hover
                    }),
                )),
                button(
                    container(if self.self_deafened {
                        Icon::HeadphonesOff.view(22.0, Color::WHITE)
                    } else {
                        Icon::Headphones.view(22.0, Color::WHITE)
                    })
                    .center(Length::Fill),
                )
                .width(56)
                .height(56)
                .padding(0)
                .on_press(Message::ToggleSelfDeafen)
                .style(rail_button(
                    p,
                    self.self_deafened,
                    Some(if self.self_deafened {
                        p.danger
                    } else {
                        p.bg_hover
                    }),
                )),
                button(
                    container(if self.is_sharing_screen {
                        Icon::MonitorOff.view(22.0, Color::WHITE)
                    } else {
                        Icon::Monitor.view(22.0, Color::WHITE)
                    })
                    .center(Length::Fill),
                )
                .width(56)
                .height(56)
                .padding(0)
                .on_press(if self.is_sharing_screen {
                    Message::StopScreenShare
                } else {
                    Message::OpenSharePicker
                })
                .style(rail_button(
                    p,
                    self.is_sharing_screen,
                    Some(if self.is_sharing_screen {
                        p.success
                    } else {
                        p.accent
                    }),
                )),
                button(
                    container(Icon::PhoneOff.view(22.0, Color::WHITE)).center(Length::Fill),
                )
                .width(56)
                .height(56)
                .padding(0)
                .on_press(Message::LeaveVoiceChannel)
                .style(rail_button(p, true, Some(p.danger))),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
        )
        .padding([16, 20])
        .width(Length::Fill)
        .center_x(Length::Fill);

        container(
            column![
                top_bar,
                scrollable(stage_col)
                    .height(Length::Fill)
                    .style(discord_scrollable(p)),
                call_dock,
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(panel_style(Color::BLACK, None, 0.0))
        .into()
    }

    // -----------------------------------------------------------------------
    // OVERLAY CARD DISPATCHER (Backdrop is rendered by view() in views.rs)
    // -----------------------------------------------------------------------
    pub fn view_overlay_card<'a>(
        &'a self,
        ov: &'a ActiveOverlay,
        p: Palette,
    ) -> Element<'a, Message> {
        match ov {
            ActiveOverlay::SpaceModal(tab) => self.view_space_modal(*tab, p),
            ActiveOverlay::SharePicker(tab) => self.view_share_picker_modal(*tab, p),
            ActiveOverlay::SpaceSettings => self.view_space_settings_modal(p),
            ActiveOverlay::QuickSwitcher => self.view_quick_switcher_modal(p),
            ActiveOverlay::ProfilePopout { user_id, .. } => self.view_profile_popout(*user_id, p),
            ActiveOverlay::ImageLightbox { hash, filename } => {
                self.view_image_lightbox(hash, filename, p)
            }
        }
    }

    fn view_space_modal(&self, tab: SpaceModalTab, p: Palette) -> Element<'_, Message> {
        let tabs = row![
            button(text("Create Server").size(13).font(SEMIBOLD))
                .on_press(Message::OpenOverlay(ActiveOverlay::SpaceModal(
                    SpaceModalTab::CreateSpace
                )))
                .style(surface_button(p, tab == SpaceModalTab::CreateSpace))
                .padding([7, 12]),
            button(text("Join Server").size(13).font(SEMIBOLD))
                .on_press(Message::OpenOverlay(ActiveOverlay::SpaceModal(
                    SpaceModalTab::JoinInvite
                )))
                .style(surface_button(p, tab == SpaceModalTab::JoinInvite))
                .padding([7, 12]),
            button(text("Direct Message").size(13).font(SEMIBOLD))
                .on_press(Message::OpenOverlay(ActiveOverlay::SpaceModal(
                    SpaceModalTab::AddFriendDm
                )))
                .style(surface_button(p, tab == SpaceModalTab::AddFriendDm))
                .padding([7, 12]),
            horizontal_space(),
            button(Icon::Close.view(16.0, p.text_muted))
                .on_press(Message::CloseOverlay)
                .style(icon_button(p))
                .padding([4, 6]),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let (title, subtitle, body, primary_label, primary_msg): (
            &str,
            &str,
            Element<'_, Message>,
            &str,
            Message,
        ) = match tab {
            SpaceModalTab::CreateSpace => (
                "Create Your Server",
                "Give your new serverless P2P server a personality with a name and description.",
                column![
                    text("SERVER NAME")
                        .size(12)
                        .font(SEMIBOLD)
                        .color(p.text_muted),
                    text_input("Late Night Crew", &self.new_space_name)
                        .on_input(Message::NewSpaceNameChanged)
                        .on_submit(Message::CreateSpaceSubmit)
                        .padding(10)
                        .style(themed_input(p)),
                    text("DESCRIPTION (OPTIONAL)")
                        .size(12)
                        .font(SEMIBOLD)
                        .color(p.text_muted),
                    text_input("What's this server about?", &self.new_space_desc)
                        .on_input(Message::NewSpaceDescChanged)
                        .padding(10)
                        .style(themed_input(p)),
                ]
                .spacing(8)
                .into(),
                "Create",
                Message::CreateSpaceSubmit,
            ),
            SpaceModalTab::JoinInvite => (
                "Join a Server",
                "Enter an invite link below to join an existing P2P server.",
                column![
                    text("INVITE LINK")
                        .size(12)
                        .font(SEMIBOLD)
                        .color(p.text_muted),
                    text_input("chudcord://invite/...", &self.invite_input)
                        .on_input(Message::InviteInputChanged)
                        .on_submit(Message::JoinInviteSubmit)
                        .padding(10)
                        .style(themed_input(p)),
                ]
                .spacing(8)
                .into(),
                "Join Server",
                Message::JoinInviteSubmit,
            ),
            SpaceModalTab::AddFriendDm => (
                "Start a Direct Message",
                "Paste a friend's chudcord://user/... code to open an E2EE 1:1 DM.",
                column![
                    button(
                        row![
                            Icon::Copy.view(14.0, p.text_primary),
                            text("Copy My Friend Code").size(13).font(SEMIBOLD),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::CopyMyFriendCode)
                    .style(surface_button(p, false))
                    .padding([8, 14]),
                    text("FRIEND CODE")
                        .size(12)
                        .font(SEMIBOLD)
                        .color(p.text_muted),
                    text_input("chudcord://user/...", &self.friend_ticket_input)
                        .on_input(Message::FriendTicketInputChanged)
                        .on_submit(Message::AddFriendDmSubmit)
                        .padding(10)
                        .style(themed_input(p)),
                ]
                .spacing(8)
                .into(),
                "Open DM",
                Message::AddFriendDmSubmit,
            ),
        };

        let footer = container(
            row![
                button(text("Cancel").size(13))
                    .on_press(Message::CloseOverlay)
                    .style(ghost_button(p, false))
                    .padding([9, 16]),
                horizontal_space(),
                button(text(primary_label).size(14).font(SEMIBOLD))
                    .on_press(primary_msg)
                    .style(primary_button(p))
                    .padding([9, 22]),
            ]
            .align_y(Alignment::Center),
        )
        .padding([14, 20])
        .width(Length::Fill)
        .style(panel_style(p.bg_sidebar, None, 0.0));

        container(
            column![
                container(
                    column![
                        tabs,
                        column![
                            text(title).size(24).font(BOLD).color(p.text_primary),
                            text(subtitle).size(14).color(p.text_muted),
                        ]
                        .spacing(6)
                        .align_x(Alignment::Center)
                        .width(Length::Fill),
                        body,
                    ]
                    .spacing(16),
                )
                .padding(24),
                footer,
            ],
        )
        .width(480)
        .clip(true)
        .style(elevated_card_style(p.bg_chat, p.border, 12.0))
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
                            text(truncate_label(&src.info.title, 34))
                                .size(12)
                                .font(SEMIBOLD)
                                .color(p.text_primary),
                            text(truncate_label(&src.info.app_name, 34))
                                .size(10)
                                .color(p.text_muted),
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
        let footer = container(
            row![
                text("Tile-Delta SIMD 60 FPS • Auto 2-hop peer relay")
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
                        text("Go Live").size(14).font(SEMIBOLD),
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
        )
        .padding([14, 24])
        .width(Length::Fill)
        .style(panel_style(p.bg_sidebar, None, 0.0));

        container(
            column![
                container(
                    column![
                        row![
                            Icon::Monitor.view(20.0, p.accent),
                            text("Screen Share")
                                .size(20)
                                .font(BOLD)
                                .color(p.text_primary),
                            horizontal_space(),
                            button(Icon::Close.view(16.0, p.text_muted))
                                .on_press(Message::CloseOverlay)
                                .style(icon_button(p))
                                .padding([5, 7]),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                        row![
                            button(text("Screens").size(13).font(SEMIBOLD))
                                .on_press(Message::OpenOverlay(ActiveOverlay::SharePicker(
                                    SharePickerTab::Screens
                                )))
                                .style(surface_button(p, tab == SharePickerTab::Screens))
                                .padding([7, 16]),
                            button(text("Applications").size(13).font(SEMIBOLD))
                                .on_press(Message::OpenOverlay(ActiveOverlay::SharePicker(
                                    SharePickerTab::Windows
                                )))
                                .style(surface_button(p, tab == SharePickerTab::Windows))
                                .padding([7, 16]),
                        ]
                        .spacing(8),
                        scrollable(grid)
                            .height(Length::Fixed(320.0))
                            .style(discord_scrollable(p)),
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
                    ]
                    .spacing(14),
                )
                .padding(24),
                footer,
            ],
        )
        .width(700)
        .clip(true)
        .style(elevated_card_style(p.bg_chat, p.border, 12.0))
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
                        .style(icon_button(p))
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
                    .style(panel_style(p.bg_surface, Some(p.border), 999.0)),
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

        let footer = container(
            row![
                button(text("Upload Server Icon").size(12))
                    .on_press(Message::PickSpaceIcon)
                    .style(surface_button(p, false))
                    .padding([8, 12]),
                horizontal_space(),
                button(text("Cancel").size(13))
                    .on_press(Message::CloseOverlay)
                    .style(ghost_button(p, false))
                    .padding([8, 14]),
                button(text("Save Changes").size(13).font(SEMIBOLD))
                    .on_press(Message::SaveSpaceSettings)
                    .style(primary_button(p))
                    .padding([8, 18]),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([14, 24])
        .width(Length::Fill)
        .style(panel_style(p.bg_sidebar, None, 0.0));

        container(
            column![
                container(
                    column![
                        row![
                            Icon::Sliders.view(18.0, p.accent),
                            text("Server Settings")
                                .size(20)
                                .font(BOLD)
                                .color(p.text_primary),
                            horizontal_space(),
                            button(Icon::Close.view(16.0, p.text_muted))
                                .on_press(Message::CloseOverlay)
                                .style(icon_button(p))
                                .padding([5, 7]),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        text_input("Server Name", &self.space_edit_name)
                            .on_input(Message::SpaceEditNameChanged)
                            .padding(9)
                            .style(themed_input(p)),
                        text_input("Description", &self.space_edit_desc)
                            .on_input(Message::SpaceEditDescChanged)
                            .padding(9)
                            .style(themed_input(p)),
                        text("CHANNELS")
                            .size(11)
                            .font(SEMIBOLD)
                            .color(p.text_muted),
                        scrollable(ch_list)
                            .height(Length::Fixed(110.0))
                            .style(discord_scrollable(p)),
                        text("MEMBERS & KEY ROTATION")
                            .size(11)
                            .font(SEMIBOLD)
                            .color(p.text_muted),
                        scrollable(mem_list)
                            .height(Length::Fixed(140.0))
                            .style(discord_scrollable(p)),
                    ]
                    .spacing(12),
                )
                .padding(24),
                footer,
            ],
        )
        .width(620)
        .clip(true)
        .style(elevated_card_style(p.bg_chat, p.border, 12.0))
        .into()
    }

    fn view_quick_switcher_modal(&self, p: Palette) -> Element<'_, Message> {
        let q = self.quick_switcher_query.trim().to_lowercase();
        let mut results = Column::new().spacing(4);

        for sp in &self.spaces {
            let label = if sp.is_dm {
                self.dm_title(sp)
            } else {
                sp.name.clone()
            };
            if q.is_empty() || label.to_lowercase().contains(&q) {
                results = results.push(
                    button(
                        row![
                            if sp.is_dm {
                                Icon::AtSign.view(14.0, p.accent)
                            } else {
                                Icon::Users.view(14.0, p.accent)
                            },
                            text(label).size(14).color(p.text_primary),
                            horizontal_space(),
                            text(if sp.is_dm { "DM" } else { "Server" })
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
                            text(&ch.name).size(14).color(p.text_primary),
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
                text_input("Where would you like to go?", &self.quick_switcher_query)
                    .on_input(Message::QuickSwitcherQueryChanged)
                    .size(18)
                    .padding(12)
                    .style(themed_input(p)),
                scrollable(results)
                    .height(Length::Fixed(280.0))
                    .style(discord_scrollable(p)),
                text("PROTIP: Press Ctrl+K anytime to jump to any server, DM, or channel.")
                    .size(11)
                    .color(p.text_muted),
            ]
            .spacing(12),
        )
        .padding(20)
        .width(540)
        .style(elevated_card_style(p.bg_chat, p.border, 12.0))
        .into()
    }

    // -----------------------------------------------------------------------
    // 1-TO-1 CURRENT DISCORD PROFILE POPOUT (300px, #222327, thought-bubble,
    // ringed 80px avatar, clean banner, grouped #2B2C32 action cards)
    // -----------------------------------------------------------------------
    fn view_profile_popout(&self, user_id: UserId, p: Palette) -> Element<'_, Message> {
        let is_self = user_id == self.identity.user_id();
        let is_dm = self.active_space().map_or(false, |s| s.is_dm);
        let pr = if is_self {
            self.profile_draft.clone()
        } else {
            self.profiles
                .get(&user_id)
                .cloned()
                .unwrap_or_else(|| chudcord_core::model::UserProfile::default_for(user_id))
        };
        let avatar_ref = if is_self {
            self.profile_draft.avatar_blob.as_ref()
        } else {
            self.profiles
                .get(&user_id)
                .and_then(|existing| existing.avatar_blob.as_ref())
        };
        let card_bg = p.bg_input;
        let accent = hex_color(&pr.accent_primary, p.accent);
        let banner_bg = hex_color(&pr.banner_color, accent);
        let member = self.members.iter().find(|m| m.user_id == user_id);
        let role = member.map(|m| m.role);

        // Clean 105px banner with crisp rounded top corners (NO close X button, exact Discord popout!)
        let banner_elem: Element<'_, Message> = if let Some(ref b_hash) = pr.banner_blob {
            if let Some(handle) = self.image_cache.get(b_hash) {
                image(handle.clone())
                    .width(Length::Fill)
                    .height(Length::Fixed(105.0))
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(text(""))
                    .width(Length::Fill)
                    .height(Length::Fixed(105.0))
                    .style(move |_| iced::widget::container::Style {
                        background: Some(iced::Background::Color(banner_bg)),
                        border: iced::Border {
                            radius: iced::border::Radius {
                                top_left: 10.0,
                                top_right: 10.0,
                                bottom_right: 0.0,
                                bottom_left: 0.0,
                            },
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                    .into()
            }
        } else {
            container(text(""))
                .width(Length::Fill)
                .height(Length::Fixed(105.0))
                .style(move |_| iced::widget::container::Style {
                    background: Some(iced::Background::Color(banner_bg)),
                    border: iced::Border {
                        radius: iced::border::Radius {
                            top_left: 10.0,
                            top_right: 10.0,
                            bottom_right: 0.0,
                            bottom_left: 0.0,
                        },
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
        };

        // 80px circular avatar wrapped in thick 5px card-colored cutout ring + 24px status dot
        let pres_color = presence_color(self.presence_of(user_id), p);
        let status_dot = container(text(""))
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .style(status_cutout_dot_style(pres_color, card_bg, 4.0));

        let ringed_avatar = stack![
            container(self.view_avatar(user_id, avatar_ref, 80.0, false, p))
                .width(Length::Fixed(90.0))
                .height(Length::Fixed(90.0))
                .padding(5)
                .center(Length::Fixed(90.0))
                .style(avatar_cutout_ring_style(card_bg)),
            container(status_dot)
                .width(Length::Fixed(90.0))
                .height(Length::Fixed(90.0))
                .align_right(Length::Fixed(90.0))
                .align_bottom(Length::Fixed(90.0))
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
                container(text("")).height(Length::Fixed(46.0)),
            ]
            .width(Length::Fixed(300.0)),
            container(ringed_avatar).padding(Padding {
                top: 56.0,
                right: 0.0,
                bottom: 0.0,
                left: 12.0,
            }),
        ];

        // Thought-bubble custom status pill (or "+ Add Status" on own popout)
        let has_status = !pr.custom_status_text.trim().is_empty();
        if has_status || is_self {
            let dot_small = container(text(""))
                .width(Length::Fixed(9.0))
                .height(Length::Fixed(9.0))
                .style(popout_bubble_style(p));
            let dot_med = container(text(""))
                .width(Length::Fixed(14.0))
                .height(Length::Fixed(14.0))
                .style(popout_bubble_style(p));

            let bubble_elem: Element<'_, Message> = if has_status {
                let status_line = truncate_label(
                    &format!("{} {}", pr.custom_status_emoji, pr.custom_status_text)
                        .trim()
                        .to_string(),
                    24,
                );
                container(
                    text(status_line)
                        .size(12)
                        .font(SEMIBOLD)
                        .color(p.text_primary),
                )
                .padding([6, 11])
                .style(popout_bubble_style(p))
                .into()
            } else {
                button(
                    text("+ Add Status")
                        .size(12)
                        .color(p.text_muted),
                )
                .padding([6, 11])
                .on_press(Message::OpenSettings(SettingsTab::ProfileEditor))
                .style(popout_row_button(p))
                .into()
            };

            let bubble_wrap = if has_status {
                container(bubble_elem)
            } else {
                container(bubble_elem).style(popout_bubble_style(p))
            };

            header_stack = header_stack
                .push(container(dot_small).padding(Padding {
                    top: 76.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 102.0,
                }))
                .push(container(dot_med).padding(Padding {
                    top: 84.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 112.0,
                }))
                .push(
                    container(bubble_wrap)
                        .width(Length::Fixed(300.0))
                        .padding(Padding {
                            top: 92.0,
                            right: 12.0,
                            bottom: 0.0,
                            left: 104.0,
                        }),
                );
        }

        // Identity & Bio directly on card_bg (NO inner black box!)
        let mut identity_col = Column::new().spacing(6).width(Length::Fill);

        identity_col = identity_col.push(
            text(self.display_name_for(user_id))
                .size(20)
                .font(BOLD)
                .color(p.text_primary),
        );

        let mut meta_row = Row::new().spacing(6).align_y(Alignment::Center);
        meta_row = meta_row.push(text(pr.handle.clone()).size(13).color(p.text_secondary));
        if !pr.pronouns.trim().is_empty() {
            meta_row = meta_row.push(
                text(format!("• {}", pr.pronouns.trim()))
                    .size(13)
                    .color(p.text_secondary),
            );
        }
        if let Some(r) = role {
            if !is_dm {
                let role_icon: Element<'_, Message> = match r {
                    Role::Owner => Icon::Crown.view(11.0, p.status_idle).into(),
                    Role::Admin => Icon::Shield.view(11.0, p.accent).into(),
                    Role::Member => Icon::Users.view(11.0, p.text_muted).into(),
                };
                meta_row = meta_row.push(
                    container(
                        row![
                            role_icon,
                            text(r.label())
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
            }
        }
        identity_col = identity_col.push(meta_row);

        // Compact badges pill
        let mut badges = Row::new().spacing(6).align_y(Alignment::Center);
        badges = badges
            .push(Icon::Shield.view(13.0, p.accent))
            .push(Icon::Signal.view(13.0, p.status_online));
        if role == Some(Role::Owner) {
            badges = badges.push(Icon::Crown.view(13.0, p.status_idle));
        }
        identity_col = identity_col.push(
            container(badges)
                .padding([4, 8])
                .style(popout_group_style(p)),
        );

        // Bio (with expandable "View Full Bio" for long bios)
        if !pr.bio.trim().is_empty() {
            let is_long = pr.bio.chars().count() > 110;
            if is_long && !self.profile_bio_expanded {
                identity_col = identity_col
                    .push(
                        text(truncate_label(pr.bio.trim(), 110))
                            .size(13.5)
                            .color(p.text_secondary),
                    )
                    .push(
                        button(
                            text("View Full Bio")
                                .size(12.5)
                                .font(SEMIBOLD)
                                .color(p.text_primary),
                        )
                        .padding([2, 0])
                        .on_press(Message::ToggleProfileBioExpanded)
                        .style(ghost_button(p, false)),
                    );
            } else {
                identity_col = identity_col.push(
                    text(pr.bio.trim().to_string())
                        .size(13.5)
                        .color(p.text_secondary),
                );
                if is_long {
                    identity_col = identity_col.push(
                        button(
                            text("Show Less")
                                .size(12.5)
                                .font(SEMIBOLD)
                                .color(p.text_primary),
                        )
                        .padding([2, 0])
                        .on_press(Message::ToggleProfileBioExpanded)
                        .style(ghost_button(p, false)),
                    );
                }
            }
        }

        // Stacked grouped action menu cards
        let mut actions_col = Column::new().spacing(10).width(Length::Fill);

        if is_self {
            let mut status_group = Column::new().spacing(2);
            status_group = status_group
                .push(
                    button(
                        row![
                            Icon::Edit.view(15.0, p.text_secondary),
                            text("Edit Profile").size(14),
                            horizontal_space(),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::OpenSettings(SettingsTab::ProfileEditor))
                    .style(popout_row_button(p)),
                )
                .push(popout_divider(p))
                .push(
                    button(
                        row![
                            container(text(""))
                                .width(Length::Fixed(12.0))
                                .height(Length::Fixed(12.0))
                                .style(pill_badge_style(pres_color)),
                            text(self.profile_draft.presence.label()).size(14),
                            horizontal_space(),
                            if self.profile_status_menu_open {
                                Icon::ChevronDown.view(14.0, p.text_muted)
                            } else {
                                Icon::ChevronRight.view(14.0, p.text_muted)
                            },
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::ToggleProfileStatusMenu)
                    .style(popout_row_button(p)),
                );

            if self.profile_status_menu_open {
                let mut sub = Column::new().spacing(2).padding(Padding {
                    top: 2.0,
                    right: 4.0,
                    bottom: 4.0,
                    left: 14.0,
                });
                for status in PresenceStatus::all_selectable() {
                    let active = self.profile_draft.presence == *status;
                    sub = sub.push(
                        button(
                            row![
                                container(text(""))
                                    .width(Length::Fixed(10.0))
                                    .height(Length::Fixed(10.0))
                                    .style(pill_badge_style(presence_color(*status, p))),
                                text(status.label())
                                    .size(13)
                                    .font(if active {
                                        SEMIBOLD
                                    } else {
                                        iced::Font::DEFAULT
                                    })
                                    .color(if active {
                                        p.text_primary
                                    } else {
                                        p.text_secondary
                                    }),
                                horizontal_space(),
                            ]
                            .spacing(9)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([6, 8])
                        .on_press(Message::ProfilePresenceSelected(*status))
                        .style(popout_row_button(p)),
                    );
                }
                status_group = status_group.push(sub);
            }

            status_group = status_group
                .push(popout_divider(p))
                .push(
                    button(
                        row![
                            Icon::UserPlus.view(15.0, p.text_secondary),
                            text("Copy Friend Code").size(14),
                            horizontal_space(),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::CopyMyFriendCode)
                    .style(popout_row_button(p)),
                )
                .push(popout_divider(p))
                .push(
                    button(
                        row![
                            Icon::Key.view(15.0, p.text_secondary),
                            text("Identity & Backup").size(14),
                            horizontal_space(),
                            Icon::ChevronRight.view(14.0, p.text_muted),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::OpenSettingsSub(SettingsTab::Account, 1))
                    .style(popout_row_button(p)),
                );

            let group1 = container(status_group)
                .padding(4)
                .width(Length::Fill)
                .style(popout_group_style(p));

            let group2 = container(
                column![
                    button(
                        row![
                            Icon::Settings.view(15.0, p.text_secondary),
                            text("App Settings").size(14),
                            horizontal_space(),
                            Icon::ChevronRight.view(14.0, p.text_muted),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::OpenSettings(SettingsTab::Appearance))
                    .style(popout_row_button(p)),
                    popout_divider(p),
                    button(
                        row![
                            Icon::IdBadge.view(15.0, p.text_secondary),
                            text("Copy User ID").size(14),
                            horizontal_space(),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::CopyText(user_id.to_hex()))
                    .style(popout_row_button(p)),
                ]
                .spacing(2),
            )
            .padding(4)
            .width(Length::Fill)
            .style(popout_group_style(p));

            actions_col = actions_col.push(group1).push(group2);
        } else {
            let vol = self.voice_engine.get_peer_volume(user_id);
            let mut info_group = Column::new().spacing(8);
            if let Some(m) = member {
                if let Some(dt) = Local.timestamp_millis_opt(m.joined_at_ms).single() {
                    info_group = info_group.push(
                        column![
                            text("MEMBER SINCE")
                                .size(11)
                                .font(SEMIBOLD)
                                .color(p.text_muted),
                            text(dt.format("%b %-d, %Y").to_string())
                                .size(13)
                                .color(p.text_primary),
                        ]
                        .spacing(2),
                    );
                }
            }
            info_group = info_group.push(
                column![
                    row![
                        text("USER VOLUME")
                            .size(11)
                            .font(SEMIBOLD)
                            .color(p.text_muted),
                        horizontal_space(),
                        text(format!("{:.0}%", vol * 100.0))
                            .size(11)
                            .color(p.text_muted),
                    ],
                    slider(0.0..=2.0, vol, move |v| Message::SetPeerVolume(user_id, v))
                        .step(0.05_f32),
                ]
                .spacing(4),
            );

            let group1 = container(info_group)
                .padding(10)
                .width(Length::Fill)
                .style(popout_group_style(p));

            let group2 = container(
                column![
                    button(
                        row![
                            Icon::MessageSquare.view(15.0, p.text_secondary),
                            text("Direct Message").size(14),
                            horizontal_space(),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::StartDmWith(user_id))
                    .style(popout_row_button(p)),
                    popout_divider(p),
                    button(
                        row![
                            Icon::Phone.view(15.0, p.text_secondary),
                            text("Start Voice Call").size(14),
                            horizontal_space(),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::CallUser(user_id))
                    .style(popout_row_button(p)),
                    popout_divider(p),
                    button(
                        row![
                            Icon::IdBadge.view(15.0, p.text_secondary),
                            text("Copy User ID").size(14),
                            horizontal_space(),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 10])
                    .on_press(Message::CopyText(user_id.to_hex()))
                    .style(popout_row_button(p)),
                ]
                .spacing(2),
            )
            .padding(4)
            .width(Length::Fill)
            .style(popout_group_style(p));

            let placeholder = format!("Message @{}", self.display_name_for(user_id));
            let quick_dm = text_input(&placeholder, &self.popout_dm_draft)
                .on_input(Message::PopoutDmChanged)
                .on_submit(Message::PopoutDmSubmit(user_id))
                .size(13)
                .padding([9, 12])
                .width(Length::Fill)
                .style(themed_input(p));

            actions_col = actions_col.push(group1).push(group2).push(quick_dm);
        }

        container(column![
            header_stack,
            container(identity_col).padding(Padding {
                top: 2.0,
                right: 16.0,
                bottom: 12.0,
                left: 16.0,
            }),
            container(actions_col).padding(Padding {
                top: 0.0,
                right: 14.0,
                bottom: 14.0,
                left: 14.0,
            }),
        ])
        .width(Length::Fixed(300.0))
        .clip(true)
        .style(popout_card_style(p))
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

        let att = AttachmentRef {
            hash: hash.clone(),
            filename: filename.to_string(),
            mime: "image/png".into(),
            size_bytes: 0,
        };

        container(
            column![
                row![
                    text(filename).size(14).font(SEMIBOLD).color(Color::WHITE),
                    horizontal_space(),
                    button(
                        row![
                            Icon::Download.view(14.0, p.text_primary),
                            text("Save Image As...").size(12).font(SEMIBOLD),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::SaveAttachment(att))
                    .style(surface_button(p, false))
                    .padding([5, 10]),
                    button(Icon::Close.view(16.0, Color::WHITE))
                        .on_press(Message::CloseOverlay)
                        .style(icon_button(p))
                        .padding([5, 8]),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                img_elem,
            ]
            .spacing(12),
        )
        .padding(18)
        .style(elevated_card_style(p.bg_surface, p.border, 12.0))
        .into()
    }
}

fn popout_divider<'a>(p: Palette) -> Element<'a, Message> {
    container(
        container(text(""))
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(divider_style(Color {
                a: 0.12,
                ..p.text_primary
            })),
    )
    .padding([2, 8])
    .into()
}
