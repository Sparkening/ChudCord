#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod desktop;
mod icons;
mod palette;
mod views;
mod views_chat;
mod views_overlays;
mod views_profile_editor;
mod views_settings;

use app::ChudCordApp;
use iced::{window, Size};
use tracing_subscriber::EnvFilter;

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("chudcord=info,warn")),
        )
        .init();

    let (icon_rgba, icon_w, icon_h) = desktop::build_app_icon_rgba();
    let app_icon = window::icon::from_rgba(icon_rgba, icon_w, icon_h).ok();

    iced::application(ChudCordApp::new, ChudCordApp::update, ChudCordApp::view)
        .title(ChudCordApp::title)
        .theme(ChudCordApp::theme)
        .subscription(ChudCordApp::subscription)
        .window(window::Settings {
            size: Size::new(1340.0, 860.0),
            min_size: Some(Size::new(960.0, 640.0)),
            icon: app_icon,
            ..Default::default()
        })
        .run()
}
