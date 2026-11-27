//! System tray icon (freedesktop StatusNotifierItem over D-Bus).
//!
//! Supported natively by KDE, XFCE, Cinnamon, MATE, LXQt, Budgie, waybar, etc.
//! On GNOME it needs the "AppIndicator and KStatusNotifierItem Support" extension
//! (shipped and enabled by default on Ubuntu).
//!
//! Left click opens the settings window; the menu has quick toggles.

use crate::app::SharedApp;
use ksni::menu::{CheckmarkItem, RadioGroup, RadioItem, StandardItem, SubMenu};
use ksni::{MenuItem, Orientation, ToolTip};

const VOLUMES: &[u8] = &[10, 20, 30, 40, 50, 60, 70, 80, 90, 100];

/// Open (or bring forward) the settings window with the click's XDG activation
/// token, which Wayland needs to raise a window. Some hosts deliver the token a
/// moment after the click, so try twice.
fn open_settings() {
    let token = ksni::current_xdg_activation_token().or_else(|| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        ksni::current_xdg_activation_token()
    });
    crate::app::open_settings(token);
}

pub struct Tray {
    pub app: SharedApp,
    normal: Vec<ksni::Icon>,
    muted: Vec<ksni::Icon>,
}

fn pixmaps(muted: bool) -> Vec<ksni::Icon> {
    [16, 22, 24, 32, 48, 64]
        .into_iter()
        .map(|size| ksni::Icon { width: size as i32, height: size as i32, data: crate::icon::argb(size, muted) })
        .collect()
}

impl Tray {
    pub fn new(app: SharedApp) -> Self {
        Self { app, normal: pixmaps(false), muted: pixmaps(true) }
    }

    fn with<R>(&self, f: impl FnOnce(&mut crate::app::App) -> R) -> R {
        f(&mut self.app.lock().unwrap())
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "typeoxide".into()
    }

    fn title(&self) -> String {
        "TypeOxide".into()
    }

    /// No theme icon: the hosts use our own pixmaps below.
    fn icon_name(&self) -> String {
        String::new()
    }

    /// TypeOxide keycap; darker with a red speaker badge while muted or paused.
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        if self.with(|a| a.engine.is_audible()) { self.normal.clone() } else { self.muted.clone() }
    }

    fn tool_tip(&self) -> ToolTip {
        let description = self.with(|a| {
            let state = if !a.cfg.enabled {
                " (muted)"
            } else if !a.engine.is_audible() {
                " (muted: microphone in use)"
            } else {
                ""
            };
            format!("{} — {}%{state}", a.pack_name(), a.cfg.volume)
        });
        ToolTip { title: "TypeOxide".into(), description, ..Default::default() }
    }

    /// Left click opens the settings window.
    fn activate(&mut self, _x: i32, _y: i32) {
        open_settings();
    }

    /// Mouse wheel over the icon changes volume.
    fn scroll(&mut self, delta: i32, orientation: Orientation) {
        if orientation != Orientation::Vertical || delta == 0 {
            return;
        }
        let step: i32 = if delta < 0 { 5 } else { -5 };
        self.with(|a| a.update(|c| c.volume = (c.volume as i32 + step).clamp(0, 100) as u8));
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let (cfg, packs, mic_muted) = self.with(|a| {
            (a.cfg.clone(), a.packs.clone(), a.cfg.enabled && !a.engine.is_audible())
        });

        let current_pack = packs.iter().position(|p| p.id == cfg.soundpack);
        let ids: Vec<String> = packs.iter().map(|p| p.id.clone()).collect();
        let pack_menu = RadioGroup {
            // usize::MAX = nothing selected (e.g. absolute custom path)
            selected: current_pack.unwrap_or(usize::MAX),
            select: Box::new(move |t: &mut Self, i| {
                if let Some(id) = ids.get(i).cloned() {
                    t.with(|a| a.update(|c| c.soundpack = id));
                }
            }),
            options: packs
                .iter()
                .map(|p| RadioItem { label: p.name.clone(), ..Default::default() })
                .collect(),
        };

        let mut volumes: Vec<u8> = VOLUMES.to_vec();
        if !volumes.contains(&cfg.volume) {
            volumes.push(cfg.volume);
            volumes.sort();
        }
        let volume_selected = volumes.iter().position(|v| *v == cfg.volume).unwrap_or(0);
        let volume_options: Vec<RadioItem> = volumes
            .iter()
            .map(|v| RadioItem { label: format!("{v}%"), ..Default::default() })
            .collect();

        vec![
            StandardItem {
                label: "Settings…".into(),
                icon_name: "preferences-system".into(),
                activate: Box::new(|_: &mut Self| open_settings()),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            CheckmarkItem {
                label: if mic_muted {
                    "Sounds enabled (paused: mic in use)".into()
                } else {
                    format!("Sounds enabled  ({})", cfg.mute_shortcut)
                },
                checked: cfg.enabled,
                activate: Box::new(|t: &mut Self| t.with(|a| a.update(|c| c.enabled = !c.enabled))),
                ..Default::default()
            }
            .into(),
            SubMenu { label: "Sound pack".into(), submenu: vec![pack_menu.into()], ..Default::default() }
                .into(),
            SubMenu {
                label: format!("Volume ({}%)", cfg.volume),
                submenu: vec![
                    RadioGroup {
                        selected: volume_selected,
                        select: Box::new(move |t: &mut Self, i| {
                            let v = volumes[i];
                            t.with(|a| a.update(|c| c.volume = v));
                        }),
                        options: volume_options,
                    }
                    .into(),
                ],
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|_: &mut Self| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        ]
    }
}
