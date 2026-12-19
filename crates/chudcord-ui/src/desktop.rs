//! Native Windows desktop integrations for ChudCord:
//! - Global hotkeys (including Mouse4/Mouse5 Push-to-Talk while gaming!)
//! - System Tray icon & menu (`tray-icon`)
//! - Native Windows 10/11 Toast notifications (`winrt-toast-reborn`)
//! - Optional Start-on-Boot registry helper (`HKCU\...\Run`)

use std::sync::{Arc, RwLock};
use std::time::Duration;

use chudcord_core::config::KeybindConfig;
use tokio::sync::broadcast;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon as TrayIconImg, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopEvent {
    ToggleMuteHotkey,
    ToggleDeafenHotkey,
    PttStateChanged(bool),
    TrayShowWindow,
    TrayQuit,
}

/// Manages global hotkeys, Windows system tray, and native desktop notifications.
pub struct DesktopBridge {
    keybinds: Arc<RwLock<KeybindConfig>>,
    events_tx: broadcast::Sender<DesktopEvent>,
    _tray: Option<TrayIcon>,
}

impl DesktopBridge {
    pub fn start(initial_keybinds: KeybindConfig) -> Self {
        let keybinds = Arc::new(RwLock::new(initial_keybinds));
        let (events_tx, _) = broadcast::channel(64);

        // Spawn global hotkey & Push-to-Talk polling worker (50Hz, <0.1% CPU).
        #[cfg(windows)]
        spawn_windows_hotkey_thread(keybinds.clone(), events_tx.clone());

        // Initialize Windows System Tray icon & menu.
        let tray = create_system_tray(events_tx.clone());

        Self {
            keybinds,
            events_tx,
            _tray: tray,
        }
    }

    pub fn update_keybinds(&self, cfg: KeybindConfig) {
        if let Ok(mut g) = self.keybinds.write() {
            *g = cfg;
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DesktopEvent> {
        self.events_tx.subscribe()
    }

    /// Show a native Windows 10/11 toast notification without blocking the UI thread.
    pub fn notify_message(title: String, body: String) {
        std::thread::spawn(move || {
            #[cfg(windows)]
            {
                use winrt_toast_reborn::{Toast, ToastManager};
                let manager = ToastManager::new(ToastManager::POWERSHELL_AUM_ID);
                let mut toast = Toast::new();
                toast.text1(&title).text2(&body);
                let _ = manager.show(&toast);
            }
            #[cfg(not(windows))]
            {
                let _ = (title, body);
            }
        });
    }

    /// Toggle starting ChudCord automatically on Windows login via HKCU\...\Run.
    pub fn set_start_on_boot(enabled: bool) -> Result<(), String> {
        #[cfg(windows)]
        {
            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::System::Registry::{
                RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
                HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ,
            };

            let subkey: Vec<u16> =
                OsStr::new("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
            let val_name: Vec<u16> = OsStr::new("ChudCord")
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();

            unsafe {
                let mut hkey: HKEY = std::ptr::null_mut();
                let open_res = RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    subkey.as_ptr(),
                    0,
                    KEY_SET_VALUE,
                    &mut hkey,
                );
                if open_res != 0 {
                    return Err(format!("registry open failed: {open_res}"));
                }

                let res = if enabled {
                    let exe = std::env::current_exe()
                        .map_err(|e| e.to_string())?
                        .display()
                        .to_string();
                    let quoted = format!("\"{exe}\"");
                    let wide: Vec<u16> = OsStr::new(&quoted)
                        .encode_wide()
                        .chain(std::iter::once(0))
                        .collect();
                    RegSetValueExW(
                        hkey,
                        val_name.as_ptr(),
                        0,
                        REG_SZ,
                        wide.as_ptr() as *const u8,
                        (wide.len() * 2) as u32,
                    )
                } else {
                    RegDeleteValueW(hkey, val_name.as_ptr())
                };
                RegCloseKey(hkey);
                if res != 0 && enabled {
                    return Err(format!("registry write failed: {res}"));
                }
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = enabled;
            Ok(())
        }
    }
}

fn create_system_tray(tx: broadcast::Sender<DesktopEvent>) -> Option<TrayIcon> {
    let menu = Menu::new();
    let item_show = MenuItem::new("Open ChudCord", true, None);
    let item_mute = MenuItem::new("Toggle Mute", true, None);
    let item_deafen = MenuItem::new("Toggle Deafen", true, None);
    let item_quit = MenuItem::new("Quit ChudCord", true, None);

    let show_id = item_show.id().clone();
    let mute_id = item_mute.id().clone();
    let deafen_id = item_deafen.id().clone();
    let quit_id = item_quit.id().clone();

    let _ = menu.append(&item_show);
    let _ = menu.append(&item_mute);
    let _ = menu.append(&item_deafen);
    let _ = menu.append(&item_quit);

    let icon = build_chudcord_tray_icon()?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("ChudCord — Serverless P2P Voice & Chat")
        .with_icon(icon)
        .build()
        .ok()?;

    // Forward tray menu & click events into DesktopEvent channel.
    let tx_menu = tx.clone();
    std::thread::Builder::new()
        .name("chudcord-tray-listener".into())
        .spawn(move || {
            let menu_rx = MenuEvent::receiver();
            let tray_rx = TrayIconEvent::receiver();
            loop {
                if let Ok(ev) = menu_rx.try_recv() {
                    if ev.id == show_id {
                        let _ = tx_menu.send(DesktopEvent::TrayShowWindow);
                    } else if ev.id == mute_id {
                        let _ = tx_menu.send(DesktopEvent::ToggleMuteHotkey);
                    } else if ev.id == deafen_id {
                        let _ = tx_menu.send(DesktopEvent::ToggleDeafenHotkey);
                    } else if ev.id == quit_id {
                        let _ = tx_menu.send(DesktopEvent::TrayQuit);
                    }
                }
                if let Ok(TrayIconEvent::DoubleClick { .. }) = tray_rx.try_recv() {
                    let _ = tx_menu.send(DesktopEvent::TrayShowWindow);
                }
                std::thread::sleep(Duration::from_millis(60));
            }
        })
        .ok();

    Some(tray)
}

/// Procedurally render a crisp 32x32 indigo-obsidian rounded badge icon for the window & system tray.
pub fn build_app_icon_rgba() -> (Vec<u8>, u32, u32) {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let p = (y * size + x) * 4;
            if dist <= 14.5 {
                let is_c_arc = dist >= 5.5 && dist <= 9.5 && !(dx > 2.5 && dy.abs() < 4.5);
                if is_c_arc {
                    rgba[p] = 248;
                    rgba[p + 1] = 250;
                    rgba[p + 2] = 255;
                    rgba[p + 3] = 255;
                } else {
                    let t = (x + y) as f32 / 64.0;
                    rgba[p] = (88.0 + t * 28.0) as u8;
                    rgba[p + 1] = (96.0 + t * 20.0) as u8;
                    rgba[p + 2] = 241;
                    rgba[p + 3] = 255;
                }
            }
        }
    }
    (rgba, size as u32, size as u32)
}

fn build_chudcord_tray_icon() -> Option<TrayIconImg> {
    let (rgba, w, h) = build_app_icon_rgba();
    TrayIconImg::from_rgba(rgba, w, h).ok()
}

#[cfg(windows)]
fn spawn_windows_hotkey_thread(
    keybinds: Arc<RwLock<KeybindConfig>>,
    tx: broadcast::Sender<DesktopEvent>,
) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

    let _ = std::thread::Builder::new()
        .name("chudcord-global-hotkeys".into())
        .spawn(move || {
            let mut prev_mute = false;
            let mut prev_deafen = false;
            let mut prev_ptt = false;

            loop {
                let kb = keybinds.read().map(|g| g.clone()).unwrap_or_default();

                let mute_down = is_chord_pressed(&kb.toggle_mute, |vk| unsafe {
                    (GetAsyncKeyState(vk) as u16 & 0x8000) != 0
                });
                let deafen_down = is_chord_pressed(&kb.toggle_deafen, |vk| unsafe {
                    (GetAsyncKeyState(vk) as u16 & 0x8000) != 0
                });
                let ptt_down = is_chord_pressed(&kb.push_to_talk, |vk| unsafe {
                    (GetAsyncKeyState(vk) as u16 & 0x8000) != 0
                });

                if mute_down && !prev_mute {
                    let _ = tx.send(DesktopEvent::ToggleMuteHotkey);
                }
                if deafen_down && !prev_deafen {
                    let _ = tx.send(DesktopEvent::ToggleDeafenHotkey);
                }
                if ptt_down != prev_ptt {
                    let _ = tx.send(DesktopEvent::PttStateChanged(ptt_down));
                }

                prev_mute = mute_down;
                prev_deafen = deafen_down;
                prev_ptt = ptt_down;

                std::thread::sleep(Duration::from_millis(20));
            }
        });
}

#[cfg(windows)]
fn is_chord_pressed(chord: &str, check_vk: impl Fn(i32) -> bool) -> bool {
    let parts: Vec<&str> = chord
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return false;
    }
    for part in parts {
        let Some(vk) = parse_vk(part) else {
            return false;
        };
        if !check_vk(vk) {
            return false;
        }
    }
    true
}

#[cfg(windows)]
fn parse_vk(token: &str) -> Option<i32> {
    match token.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => Some(0x11),
        "shift" => Some(0x10),
        "alt" => Some(0x12),
        "mouse4" | "xbutton1" => Some(0x05),
        "mouse5" | "xbutton2" => Some(0x06),
        "capslock" | "caps" => Some(0x14),
        "space" => Some(0x20),
        "tab" => Some(0x09),
        "~" | "`" | "tilde" | "grave" => Some(0xC0),
        s if s.len() == 1 => {
            let b = s.as_bytes()[0].to_ascii_uppercase();
            if b.is_ascii_alphanumeric() {
                Some(b as i32)
            } else {
                None
            }
        }
        s if s.starts_with('f') => {
            let num: i32 = s[1..].parse().ok()?;
            if (1..=12).contains(&num) {
                Some(0x70 + (num - 1))
            } else {
                None
            }
        }
        _ => None,
    }
}
